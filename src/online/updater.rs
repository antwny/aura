use sha2::{Digest, Sha256};
use std::ffi::CString;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use tokio::io::AsyncWriteExt;

const MAX_UPDATE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub body: String,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
}

pub fn is_flatpak() -> bool {
    Path::new("/.flatpak-info").exists() || std::env::var_os("FLATPAK_ID").is_some()
}

pub fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim_start_matches('v').trim();
    let parts: Vec<u32> = clean
        .split('.')
        .filter_map(|p| p.parse::<u32>().ok())
        .collect();
    (
        parts.first().copied().unwrap_or(0),
        parts.get(1).copied().unwrap_or(0),
        parts.get(2).copied().unwrap_or(0),
    )
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub async fn check_latest_release(client: &reqwest::Client) -> Result<ReleaseInfo, String> {
    let resp = client
        .get("https://api.github.com/repos/antwny/aura/releases/latest")
        .header("User-Agent", "Aura-Updater")
        .send()
        .await
        .map_err(|e| format!("Error connecting to GitHub: {}", e))?;

    if !resp.status().is_success() {
        if resp.status().as_u16() == 404 {
            return Err("No public releases found on GitHub.".into());
        }
        return Err(format!("GitHub API returned status code {}", resp.status()));
    }

    let json = resp
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("Failed to parse GitHub response: {}", e))?;

    let latest_tag = json["tag_name"]
        .as_str()
        .ok_or_else(|| "Missing tag_name in release".to_string())?
        .to_string();

    let body = json["body"].as_str().unwrap_or("").to_string();

    let package_name = if crate::appimage::is_running_from_appimage() {
        appimage_asset_name(&latest_tag)
    } else {
        format!("aura-{latest_tag}-x86_64-linux.tar.gz")
    };
    let checksum_name = format!("{package_name}.sha256");
    let mut package_asset: Option<String> = None;
    let mut checksum_assets: Vec<(String, String)> = Vec::new();

    if let Some(assets) = json["assets"].as_array() {
        for asset in assets {
            let Some(name) = asset["name"].as_str() else {
                continue;
            };
            let Some(url) = asset["browser_download_url"].as_str() else {
                continue;
            };
            if name == package_name {
                package_asset = Some(url.to_string());
            } else if name == checksum_name {
                checksum_assets.push((name.to_string(), url.to_string()));
            }
        }
    }

    let download_url = package_asset;
    let checksum_url = match checksum_assets
        .into_iter()
        .find(|(name, _)| name == &checksum_name)
    {
        Some((_, checksum_url)) => Some(checksum_url),
        None => None,
    };

    Ok(ReleaseInfo {
        tag: latest_tag,
        body,
        download_url,
        checksum_url,
    })
}

fn appimage_asset_name(tag: &str) -> String {
    format!("Aura-{tag}-x86_64.AppImage")
}

pub async fn perform_update(
    client: &reqwest::Client,
    download_url: &str,
    checksum_url: &str,
) -> Result<String, String> {
    perform_update_with_progress(client, download_url, checksum_url, |_, _| {}).await
}

pub async fn perform_update_with_progress<F>(
    client: &reqwest::Client,
    download_url: &str,
    checksum_url: &str,
    mut progress: F,
) -> Result<String, String>
where
    F: FnMut(u64, Option<u64>),
{
    if is_flatpak() {
        return Err(
            "Updates under Flatpak must be installed through your software center (COSMIC Store or Flathub)."
                .into(),
        );
    }

    validate_release_url(download_url)?;
    validate_release_url(checksum_url)?;

    let checksum_text = download_text(client, checksum_url, MAX_CHECKSUM_BYTES).await?;
    let expected_hash = parse_checksum(&checksum_text)
        .ok_or_else(|| "The release checksum file is empty or invalid.".to_string())?;

    if crate::appimage::is_running_from_appimage() {
        return perform_appimage_update(
            client,
            download_url,
            checksum_url,
            &expected_hash,
            &mut progress,
        )
        .await;
    }

    let temp_dir = tempfile::Builder::new()
        .prefix("aura-update-")
        .tempdir()
        .map_err(|e| format!("Failed to create a temporary update directory: {}", e))?;
    let archive_path = temp_dir.path().join("aura-update.tar.gz");

    let (archive_len, actual_hash) =
        download_file_with_sha256(client, download_url, &archive_path, &mut progress).await?;
    if archive_len == 0 {
        return Err("The downloaded update is empty.".into());
    }
    if actual_hash != expected_hash {
        return Err(format!(
            "Update checksum mismatch (expected {}, got {}).",
            expected_hash, actual_hash
        ));
    }

    validate_archive_entries(&archive_path)?;
    let extract_dir = temp_dir.path().join("extracted");
    std::fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Failed to create extraction directory: {}", e))?;
    extract_archive(&archive_path, &extract_dir)?;

    let new_bin = find_archive_member(&extract_dir, "aura")
        .ok_or_else(|| "Precompiled aura binary not found in extracted archive".to_string())?;
    validate_linux_binary(&new_bin)?;

    let target_dir = install_dir()?;
    let target_bin = target_dir.join("aura");
    let data_dir = target_dir
        .parent()
        .ok_or_else(|| "Aura installation has no data directory".to_string())?
        .join("share");
    let mut members = vec![(new_bin, target_bin.clone(), true)];
    for name in ["mpvpaper", "mpvpaper-holder", "aura-effects", "aura-depth"] {
        if let Some(source) = find_archive_member(&extract_dir, name) {
            validate_linux_binary(&source)?;
            members.push((source, target_dir.join(name), true));
        }
    }
    // Release archives also contain the desktop resources. Older updater
    // versions installed only binaries, leaving the previous logo in icon
    // themes and desktop launchers after an otherwise successful update.
    for (name, destination) in [
        (
            "io.github.antwny.aura.svg",
            "icons/hicolor/scalable/apps/io.github.antwny.aura.svg",
        ),
        (
            "navbar-open-symbolic.svg",
            "icons/hicolor/scalable/actions/navbar-open-symbolic.svg",
        ),
        (
            "navbar-closed-symbolic.svg",
            "icons/hicolor/scalable/actions/navbar-closed-symbolic.svg",
        ),
        (
            "fire-symbolic.svg",
            "icons/hicolor/scalable/actions/fire-symbolic.svg",
        ),
        (
            "io.github.antwny.aura.desktop",
            "applications/io.github.antwny.aura.desktop",
        ),
        (
            "io.github.antwny.aura.metainfo.xml",
            "metainfo/io.github.antwny.aura.metainfo.xml",
        ),
    ] {
        if let Some(source) = find_archive_member(&extract_dir, name) {
            members.push((source, data_dir.join(destination), false));
        }
    }
    // Validate and stage the whole release before replacing any installed file.
    let staging =
        tempfile::tempdir_in(&target_dir).map_err(|e| format!("Could not stage update: {e}"))?;
    for (source, target, executable) in &members {
        let staged = staging.path().join(target.file_name().unwrap());
        std::fs::copy(source, &staged)
            .map_err(|e| format!("Could not stage {}: {e}", target.display()))?;
        if target.file_name().and_then(|name| name.to_str())
            == Some("io.github.antwny.aura.desktop")
        {
            configure_desktop_entry(&staged, &target_bin)?;
        }
        if *executable {
            validate_linux_binary(&staged)?;
        }
    }
    let mut installed: Vec<PathBuf> = Vec::new();
    for (_, target, executable) in &members {
        let staged = staging.path().join(target.file_name().unwrap());
        if let Err(error) = install_file(&staged, target, if *executable { 0o755 } else { 0o644 }) {
            for previous in installed.into_iter().rev() {
                let backup = previous.with_extension("bak");
                if backup.exists() {
                    let _ = std::fs::copy(backup, &previous);
                } else {
                    let _ = std::fs::remove_file(previous);
                }
            }
            return Err(format!("Update rolled back: {error}"));
        }
        installed.push(target.clone());
    }

    refresh_desktop_resources(&data_dir);

    Ok(target_bin.to_string_lossy().to_string())
}

async fn perform_appimage_update<F>(
    client: &reqwest::Client,
    download_url: &str,
    checksum_url: &str,
    expected_hash: &str,
    progress: &mut F,
) -> Result<String, String>
where
    F: FnMut(u64, Option<u64>),
{
    if !cfg!(target_arch = "x86_64") {
        return Err("Aura AppImage updates are available only for x86_64.".into());
    }
    validate_appimage_asset_url(download_url)?;
    validate_appimage_checksum_url(download_url, checksum_url)?;
    if !crate::appimage::is_running_integrated_image() {
        return Err(
            "This AppImage is running portably from its download location. Download the matching Aura AppImage and checksum manually, or integrate it first with packaging/appimage/integrate.sh; no tarball or native installation was changed."
                .into(),
        );
    }

    let target = crate::appimage::integrated_image_path()
        .ok_or_else(|| "The managed Aura AppImage integration is missing.".to_string())?;
    let parent = target
        .parent()
        .ok_or_else(|| "The integrated AppImage has no parent directory.".to_string())?;
    let _update_lock = acquire_appimage_update_lock()?;
    if !can_write_dir(parent) {
        return Err(
            "The integrated AppImage directory is read-only. Download the update manually and integrate it again."
                .into(),
        );
    }
    let staging = tempfile::Builder::new()
        .prefix(".aura-update-")
        .suffix(".AppImage")
        .tempfile_in(parent)
        .map_err(|error| {
            format!("Could not stage AppImage update beside the installed image: {error}")
        })?;
    let staging_path = staging.path().to_path_buf();
    let (size, actual_hash) =
        download_file_with_sha256(client, download_url, &staging_path, progress).await?;
    if size == 0 {
        return Err("The downloaded AppImage is empty.".into());
    }
    if actual_hash != expected_hash {
        return Err(format!(
            "AppImage checksum mismatch (expected {expected_hash}, got {actual_hash})."
        ));
    }
    validate_appimage_file(&staging_path)?;

    let permissions = std::fs::metadata(&target)
        .map_err(|error| format!("Could not read installed AppImage permissions: {error}"))?
        .permissions();
    std::fs::set_permissions(&staging_path, permissions)
        .map_err(|error| format!("Could not preserve AppImage permissions: {error}"))?;
    let backup = appimage_rollback_path(&target);
    if backup.exists() {
        return Err(format!(
            "A previous AppImage rollback is still pending at {}; restart Aura before updating again.",
            backup.display()
        ));
    }
    std::fs::copy(&target, &backup)
        .map_err(|error| format!("Could not create AppImage rollback copy: {error}"))?;
    if let Err(error) = std::fs::File::open(&backup).and_then(|file| file.sync_all()) {
        let _ = std::fs::remove_file(&backup);
        return Err(format!("Could not sync AppImage rollback copy: {error}"));
    }
    if let Err(error) = staging.persist(&target) {
        let _ = std::fs::remove_file(&backup);
        return Err(format!(
            "Could not atomically replace the integrated AppImage: {error}"
        ));
    }
    Ok(target.to_string_lossy().to_string())
}

fn acquire_appimage_update_lock() -> Result<std::fs::File, String> {
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .ok_or_else(|| {
            "XDG_RUNTIME_DIR is not available; AppImage updates require an active user session."
                .to_string()
        })?;
    let lock_path = runtime_dir.join("aura-appimage-update.lock");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .open(&lock_path)
        .map_err(|error| format!("Could not open AppImage update lock: {error}"))?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("Another Aura AppImage update is already in progress.".into());
    }
    Ok(file)
}

pub(crate) fn appimage_rollback_path(target: &Path) -> PathBuf {
    target.with_file_name(".Aura.AppImage.rollback")
}

pub(crate) fn restore_appimage_rollback(target: &Path) -> Result<bool, String> {
    let backup = appimage_rollback_path(target);
    if !backup.is_file() {
        return Ok(false);
    }
    std::fs::rename(&backup, target)
        .map_err(|error| format!("Could not restore the previous AppImage: {error}"))?;
    Ok(true)
}

pub(crate) fn discard_appimage_rollback(target: &Path) -> Result<(), String> {
    let backup = appimage_rollback_path(target);
    if backup.is_file() {
        std::fs::remove_file(backup)
            .map_err(|error| format!("Could not remove the AppImage rollback copy: {error}"))?;
    }
    Ok(())
}

fn validate_appimage_asset_url(url: &str) -> Result<(), String> {
    let parsed =
        reqwest::Url::parse(url).map_err(|error| format!("Invalid AppImage URL: {error}"))?;
    let name = parsed
        .path_segments()
        .and_then(|segments| segments.last())
        .ok_or_else(|| "AppImage URL has no asset filename.".to_string())?;
    if !name.starts_with("Aura-v")
        || !name.ends_with("-x86_64.AppImage")
        || name.contains('/')
        || name.contains('\\')
    {
        return Err("Release asset is not an x86_64 Aura AppImage.".into());
    }
    Ok(())
}

fn validate_appimage_checksum_url(download_url: &str, checksum_url: &str) -> Result<(), String> {
    let asset = reqwest::Url::parse(download_url)
        .map_err(|error| format!("Invalid AppImage URL: {error}"))?;
    let checksum = reqwest::Url::parse(checksum_url)
        .map_err(|error| format!("Invalid AppImage checksum URL: {error}"))?;
    let asset_name = asset.path_segments().and_then(Iterator::last);
    let checksum_name = checksum.path_segments().and_then(Iterator::last);
    let expected = asset_name.map(|name| format!("{name}.sha256"));
    if checksum_name != expected.as_deref() {
        return Err("AppImage checksum URL does not match the selected release asset.".into());
    }
    Ok(())
}

fn validate_appimage_file(path: &Path) -> Result<(), String> {
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Could not open downloaded AppImage: {error}"))?;
    let mut header = [0u8; 20];
    file.read_exact(&mut header)
        .map_err(|_| "Downloaded AppImage is truncated.".to_string())?;
    if &header[..4] != b"\x7fELF" || header[4] != 2 || header[5] != 1 {
        return Err("Downloaded asset does not have a 64-bit little-endian ELF runtime.".into());
    }
    if u16::from_le_bytes([header[18], header[19]]) != 62 {
        return Err("Downloaded AppImage is not built for x86_64.".into());
    }
    if &header[8..11] != b"AI\x02" {
        return Err("Downloaded executable does not contain the AppImage type-2 magic.".into());
    }
    Ok(())
}

pub fn parse_checksum(text: &str) -> Option<String> {
    let hash = text.split_whitespace().next()?.trim();
    if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(hash.to_ascii_lowercase())
}

#[cfg(test)]
mod appimage_update_validation_tests {
    use super::*;

    #[test]
    fn appimage_asset_requires_the_expected_name_and_architecture() {
        assert!(validate_appimage_asset_url(
            "https://github.com/antwny/aura/releases/download/v1.2.3/Aura-v1.2.3-x86_64.AppImage"
        )
        .is_ok());
        assert!(validate_appimage_asset_url(
            "https://github.com/antwny/aura/releases/download/v1.2.3/aura-v1.2.3-x86_64.AppImage"
        )
        .is_err());
        assert!(validate_appimage_asset_url(
            "https://github.com/antwny/aura/releases/download/v1.2.3/Aura-v1.2.3-aarch64.AppImage"
        )
        .is_err());
    }

    #[test]
    fn appimage_checksum_must_name_the_selected_asset() {
        let asset =
            "https://github.com/antwny/aura/releases/download/v1.2.3/Aura-v1.2.3-x86_64.AppImage";
        assert!(validate_appimage_checksum_url(asset, &format!("{asset}.sha256")).is_ok());
        assert!(validate_appimage_checksum_url(
            asset,
            "https://github.com/antwny/aura/releases/download/v1.2.3/other.AppImage.sha256"
        )
        .is_err());
    }

    #[test]
    fn appimage_file_requires_a_type_two_x86_64_elf_header() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("Aura.AppImage");
        let mut header = [0u8; 20];
        header[..4].copy_from_slice(b"\x7fELF");
        header[4] = 2;
        header[5] = 1;
        header[8..11].copy_from_slice(b"AI\x02");
        header[18..20].copy_from_slice(&62u16.to_le_bytes());
        std::fs::write(&path, header).unwrap();
        assert!(validate_appimage_file(&path).is_ok());

        header[18..20].copy_from_slice(&183u16.to_le_bytes());
        std::fs::write(&path, header).unwrap();
        assert!(validate_appimage_file(&path).is_err());
    }
}

fn validate_release_url(url: &str) -> Result<(), String> {
    let parsed = reqwest::Url::parse(url).map_err(|e| format!("Invalid release URL: {}", e))?;
    let host = parsed.host_str().unwrap_or_default();
    let loopback = host == "127.0.0.1" || host == "localhost" || host == "::1";

    let scheme_ok =
        parsed.scheme() == "https" || (cfg!(test) && loopback && parsed.scheme() == "http");
    if !scheme_ok {
        return Err("Refusing to download an update over an insecure connection.".into());
    }

    let host_ok = host == "github.com"
        || host.ends_with(".githubusercontent.com")
        || (cfg!(test) && loopback);
    if !host_ok {
        return Err(format!(
            "Refusing to download an update from untrusted host '{}'.",
            host
        ));
    }

    Ok(())
}

async fn download_text(
    client: &reqwest::Client,
    url: &str,
    max_bytes: usize,
) -> Result<String, String> {
    let response = client
        .get(url)
        .header("User-Agent", "Aura-Updater")
        .send()
        .await
        .map_err(|e| format!("Failed to download checksum: {}", e))?;

    if !response.status().is_success() {
        return Err(format!(
            "Server returned HTTP {} when downloading checksum",
            response.status()
        ));
    }

    if let Some(length) = response.content_length() {
        if length > max_bytes as u64 {
            return Err("The release checksum file is unexpectedly large.".into());
        }
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read checksum: {}", e))?;
    if bytes.len() > max_bytes {
        return Err("The release checksum file is unexpectedly large.".into());
    }
    String::from_utf8(bytes.to_vec())
        .map_err(|_| "The release checksum file is not valid UTF-8.".to_string())
}

async fn download_file_with_sha256<F>(
    client: &reqwest::Client,
    url: &str,
    destination: &Path,
    progress: &mut F,
) -> Result<(u64, String), String>
where
    F: FnMut(u64, Option<u64>),
{
    let response = client
        .get(url)
        .header("User-Agent", "Aura-Updater")
        .send()
        .await
        .map_err(|e| format!("Failed to download update: {}", e))?;

    if !response.status().is_success() {
        return Err(format!(
            "Server returned HTTP {} when downloading package",
            response.status()
        ));
    }

    let expected_len = response.content_length();
    if let Some(length) = expected_len {
        if length > MAX_UPDATE_BYTES {
            return Err(format!(
                "The update package is too large ({} bytes, limit {} bytes).",
                length, MAX_UPDATE_BYTES
            ));
        }
    }

    let mut response = response;
    let mut file = tokio::fs::File::create(destination)
        .await
        .map_err(|e| format!("Failed to create temporary package: {}", e))?;
    let mut hasher = Sha256::new();
    let mut total_bytes = 0u64;
    progress(0, expected_len);
    let mut last_report = std::time::Instant::now();

    loop {
        let chunk = tokio::time::timeout(std::time::Duration::from_secs(45), response.chunk())
            .await
            .map_err(|_| "Download connection timed out (no data for 45s).".to_string())?
            .map_err(|e| format!("Error while downloading update: {}", e))?;

        let Some(chunk) = chunk else {
            break;
        };

        total_bytes = total_bytes
            .checked_add(chunk.len() as u64)
            .ok_or_else(|| "The downloaded update size overflowed.".to_string())?;
        if total_bytes > MAX_UPDATE_BYTES {
            return Err(format!(
                "The update package is too large (limit {} bytes).",
                MAX_UPDATE_BYTES
            ));
        }

        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to write update package: {}", e))?;
        if last_report.elapsed() >= std::time::Duration::from_millis(120) {
            progress(total_bytes, expected_len);
            last_report = std::time::Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush update package: {}", e))?;
    file.sync_all()
        .await
        .map_err(|e| format!("Failed to sync update package: {}", e))?;
    progress(total_bytes, expected_len);

    if let Some(expected) = expected_len {
        if total_bytes != expected {
            return Err(format!(
                "Downloaded update is incomplete (expected {} bytes, got {}).",
                expected, total_bytes
            ));
        }
    }

    Ok((total_bytes, format!("{:x}", hasher.finalize())))
}

fn validate_archive_entries(archive_path: &Path) -> Result<(), String> {
    let output = Command::new("tar")
        .args(["-tzf"])
        .arg(archive_path)
        .output()
        .map_err(|e| format!("Failed to inspect update archive: {}", e))?;

    if !output.status.success() {
        return Err("The downloaded update archive could not be read.".into());
    }

    let listing = String::from_utf8_lossy(&output.stdout);
    for line in listing.lines() {
        let entry = line.trim();
        if entry.is_empty() {
            continue;
        }
        let path = Path::new(entry);
        if path.is_absolute() {
            return Err(format!(
                "Update archive contains an absolute path: {}",
                entry
            ));
        }
        if path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return Err(format!("Update archive contains an unsafe path: {}", entry));
        }
    }

    let verbose = Command::new("tar")
        .args(["-tvzf"])
        .arg(archive_path)
        .output()
        .map_err(|e| format!("Failed to inspect update archive links: {}", e))?;
    if !verbose.status.success() {
        return Err("The downloaded update archive could not be inspected.".into());
    }
    for line in String::from_utf8_lossy(&verbose.stdout).lines() {
        let entry_type = line.chars().next();
        if matches!(entry_type, Some('l') | Some('h')) {
            return Err(
                "Update archive contains symbolic or hard links, which are not allowed.".into(),
            );
        }
    }

    Ok(())
}

fn extract_archive(archive_path: &Path, destination: &Path) -> Result<(), String> {
    let status = Command::new("tar")
        .args(["-xzf"])
        .arg(archive_path)
        .arg("-C")
        .arg(destination)
        .args([
            "--no-same-owner",
            "--no-same-permissions",
            "--no-overwrite-dir",
        ])
        .status()
        .map_err(|e| format!("Failed to execute tar: {}", e))?;

    if !status.success() {
        return Err("Extraction failed".into());
    }
    Ok(())
}

fn find_archive_member(root: &Path, file_name: &str) -> Option<PathBuf> {
    walkdir::WalkDir::new(root)
        .max_depth(3)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .find(|entry| {
            entry.file_type().is_file() && entry.file_name().to_string_lossy() == file_name
        })
        .map(|entry| entry.into_path())
}

fn validate_linux_binary(path: &Path) -> Result<(), String> {
    let mut file =
        std::fs::File::open(path).map_err(|e| format!("Failed to open extracted binary: {}", e))?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|_| "The extracted binary is empty or unreadable.".to_string())?;
    if &magic != b"\x7fELF" {
        return Err("The extracted file is not a valid Linux executable.".into());
    }
    Ok(())
}

fn install_dir() -> Result<PathBuf, String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if can_write_dir(parent) {
                return Ok(parent.to_path_buf());
            }
        }
    }

    let home = std::env::var("HOME").map_err(|_| "HOME directory not set".to_string())?;
    let local_bin = PathBuf::from(home).join(".local/bin");
    std::fs::create_dir_all(&local_bin)
        .map_err(|e| format!("Cannot create ~/.local/bin: {}", e))?;
    if can_write_dir(&local_bin) {
        Ok(local_bin)
    } else {
        Err("Aura is installed in a read-only location. Reinstall it from the release archive or installer.".into())
    }
}

fn can_write_dir(path: &Path) -> bool {
    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    unsafe { libc::access(path.as_ptr(), libc::W_OK) == 0 }
}

fn install_file(source: &Path, target: &Path, mode: u32) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Update target has no parent directory".to_string())?;
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create update directory: {}", e))?;

    if target.exists() {
        let backup = target.with_extension("bak");
        std::fs::copy(target, &backup)
            .map_err(|e| format!("Failed to back up {}: {}", target.display(), e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&backup, std::fs::Permissions::from_mode(mode))
                .map_err(|e| format!("Failed to set backup permissions: {}", e))?;
        }
    }

    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Invalid update target filename".to_string())?;
    let temporary = parent.join(format!(".{}.new.{}", file_name, std::process::id()));

    std::fs::copy(source, &temporary).map_err(|e| format!("Failed to copy binary: {}", e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(mode))
            .map_err(|e| format!("Failed to set binary permissions: {}", e))?;
    }

    if let Ok(file) = std::fs::File::open(&temporary) {
        let _ = file.sync_all();
    }

    if let Err(e) = std::fs::rename(&temporary, target) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("Failed to replace {}: {}", target.display(), e));
    }

    Ok(())
}

fn configure_desktop_entry(path: &Path, target_bin: &Path) -> Result<(), String> {
    let content =
        std::fs::read_to_string(path).map_err(|e| format!("Could not read desktop entry: {e}"))?;
    let binary = target_bin.to_string_lossy();
    let content = content
        .replace("Exec=aura switcher", &format!("Exec={binary} switcher"))
        .replace("TryExec=aura", &format!("TryExec={binary}"))
        .replace("Exec=aura\n", &format!("Exec={binary}\n"));
    std::fs::write(path, content).map_err(|e| format!("Could not configure desktop entry: {e}"))
}

fn refresh_desktop_resources(data_dir: &Path) {
    let hicolor = data_dir.join("icons/hicolor");
    if let Ok(sizes) = std::fs::read_dir(&hicolor) {
        for size in sizes.filter_map(Result::ok) {
            let old_png = size.path().join("apps/io.github.antwny.aura.png");
            let _ = std::fs::remove_file(old_png);
        }
    }
    let _ = Command::new("gtk-update-icon-cache")
        .args(["-f", "-t"])
        .arg(&hicolor)
        .output();
    let _ = Command::new("update-desktop-database")
        .arg(data_dir.join("applications"))
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_semver() {
        assert_eq!(parse_semver("1.1.0"), (1, 1, 0));
        assert_eq!(parse_semver("v1.1.2"), (1, 1, 2));
        assert_eq!(parse_semver("2.0.0-beta"), (2, 0, 0));
    }

    #[test]
    fn test_is_newer_version() {
        assert!(is_newer_version("1.1.2", "1.1.1"));
        assert!(is_newer_version("v1.2.0", "v1.1.9"));
        assert!(!is_newer_version("1.1.0", "1.1.1"));
        assert!(!is_newer_version("1.1.1", "1.1.1"));
    }

    #[test]
    fn test_parse_checksum() {
        let hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert_eq!(parse_checksum(hash), Some(hash.to_string()));
        assert_eq!(
            parse_checksum(&format!("{}  aura.tar.gz\n", hash)),
            Some(hash.to_string())
        );
        assert_eq!(parse_checksum("not-a-checksum"), None);
        assert_eq!(parse_checksum(""), None);
    }

    #[test]
    fn test_archive_path_validation() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("unsafe.tar.gz");
        let payload = temp.path().join("payload");
        std::fs::create_dir_all(&payload).unwrap();
        std::fs::write(payload.join("file"), b"data").unwrap();

        let status = Command::new("tar")
            .args(["-czf"])
            .arg(&archive)
            .args(["-C"])
            .arg(&payload)
            .args(["--transform", "s|file|../escape|"])
            .arg("file")
            .status()
            .unwrap();
        assert!(status.success());

        assert!(validate_archive_entries(&archive).is_err());
    }

    #[test]
    fn test_archive_link_validation() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("links.tar.gz");
        let payload = temp.path().join("payload");
        std::fs::create_dir_all(&payload).unwrap();
        std::fs::write(payload.join("file"), b"data").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("file", payload.join("link")).unwrap();

        let status = Command::new("tar")
            .args(["-czf"])
            .arg(&archive)
            .args(["-C"])
            .arg(&payload)
            .args(["file", "link"])
            .status()
            .unwrap();
        assert!(status.success());

        assert!(validate_archive_entries(&archive).is_err());
    }

    #[test]
    fn test_valid_binary_and_backup() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let target = temp.path().join("aura");
        std::fs::write(&source, b"\x7fELFnew-binary").unwrap();
        std::fs::write(&target, b"old-binary").unwrap();

        install_file(&source, &target, 0o755).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"\x7fELFnew-binary");
        assert_eq!(
            std::fs::read(target.with_extension("bak")).unwrap(),
            b"old-binary"
        );
    }

    #[test]
    fn update_installs_desktop_resources_with_absolute_launcher_paths() {
        let temp = tempfile::tempdir().unwrap();
        let prefix = temp.path().join("aura-install");
        let binary = prefix.join("bin/aura");
        let source = temp.path().join("io.github.antwny.aura.desktop");
        let target = prefix.join("share/applications/io.github.antwny.aura.desktop");
        std::fs::write(&source, "TryExec=aura\nExec=aura\nExec=aura switcher\n").unwrap();
        configure_desktop_entry(&source, &binary).unwrap();
        install_file(&source, &target, 0o644).unwrap();
        let installed = std::fs::read_to_string(&target).unwrap();
        assert!(installed.contains(&format!("TryExec={}", binary.display())));
        assert!(installed.contains(&format!("Exec={}", binary.display())));
        assert!(installed.contains(&format!("Exec={} switcher", binary.display())));
        assert!(!installed.contains("Exec=aura"));
    }
}
