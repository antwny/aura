use std::ffi::OsString;
use std::path::{Path, PathBuf};

const INTEGRATION_MARKER: &str = "Aura AppImage integration v1";

fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
}

fn integration_manifest() -> Option<PathBuf> {
    Some(data_home()?.join("aura/appimage-integration"))
}

fn expected_image_path() -> Option<PathBuf> {
    Some(
        std::env::var_os("HOME")
            .map(PathBuf::from)?
            .join(".local/opt/aura/Aura.AppImage"),
    )
}

fn expected_launcher_path() -> Option<PathBuf> {
    Some(
        std::env::var_os("HOME")
            .map(PathBuf::from)?
            .join(".local/bin/aura-appimage"),
    )
}

/// Returns the AppDir only when the runtime provided an existing directory.
pub fn appdir() -> Option<PathBuf> {
    std::env::var_os("APPDIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
}

/// Returns the persistent image file supplied by the AppImage runtime.
pub fn image_file() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_file())
}

pub fn is_running_from_appimage() -> bool {
    appdir().is_some() && image_file().is_some()
}

/// Returns the command users can bind to a desktop shortcut for the HUD.
/// AppImage paths are quoted as shell words so portable images work even when
/// they live in a directory containing spaces.
pub fn switcher_command() -> String {
    if let Some(image) = image_file() {
        let path = image.to_string_lossy();
        let quoted = format!("'{}'", path.replace('\'', "'\\''"));
        format!("{quoted} switcher")
    } else {
        "aura switcher".to_string()
    }
}

pub fn is_appdir_active() -> bool {
    appdir().is_some()
}

/// Finds an executable bundled beside Aura in the AppDir, before host tools.
pub fn bundled_helper(name: &str) -> Option<PathBuf> {
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return None;
    }

    bundled_helper_in(&appdir()?, name)
}

fn bundled_helper_in(appdir: &Path, name: &str) -> Option<PathBuf> {
    let path = appdir.join("bin").join(name);
    path.is_file().then_some(path)
}

/// Adds the AppDir tool and data paths without discarding the host session.
pub fn extend_environment() {
    let Some(appdir) = appdir() else {
        return;
    };

    let share = appdir.join("usr/share");
    if share.is_dir() {
        let current = std::env::var_os("XDG_DATA_DIRS")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| OsString::from("/usr/local/share:/usr/share"));
        let mut paths = vec![share];
        paths.extend(std::env::split_paths(&current));
        if let Ok(data_dirs) = std::env::join_paths(paths) {
            std::env::set_var("XDG_DATA_DIRS", data_dirs);
        }
    }
}

fn manifest_paths() -> Option<(PathBuf, PathBuf)> {
    let text = std::fs::read_to_string(integration_manifest()?).ok()?;
    let mut lines = text.lines();
    if lines.next()? != INTEGRATION_MARKER {
        return None;
    }
    let image = PathBuf::from(lines.next()?);
    let launcher = PathBuf::from(lines.next()?);
    if lines.next().is_some()
        || Some(&image) != expected_image_path().as_ref()
        || Some(&launcher) != expected_launcher_path().as_ref()
        || !image.is_absolute()
        || !launcher.is_absolute()
    {
        return None;
    }
    Some((image, launcher))
}

pub fn integrated_image_path() -> Option<PathBuf> {
    let (image, _) = manifest_paths()?;
    image.is_file().then_some(image)
}

pub fn integrated_launcher_path() -> Option<PathBuf> {
    let (image, launcher) = manifest_paths()?;
    (image.is_file() && launcher.is_file()).then_some(launcher)
}

pub fn is_running_integrated_image() -> bool {
    let running = image_file();
    let integrated = integrated_image_path();
    match (running, integrated) {
        (Some(running), Some(integrated)) => {
            canonical_or_original(&running) == canonical_or_original(&integrated)
        }
        _ => false,
    }
}

fn canonical_or_original(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_helper_rejects_path_traversal_and_separators() {
        assert!(bundled_helper("../aura").is_none());
        assert!(bundled_helper("aura/effects").is_none());
        assert!(bundled_helper("aura effects").is_none());
        assert!(bundled_helper_in(Path::new("/app"), "../aura").is_none());
    }

    #[test]
    fn bundled_helpers_resolve_only_within_the_appdir_bin_directory() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        std::fs::create_dir(root.join("bin")).unwrap();
        std::fs::write(root.join("bin/aura-effects"), b"helper").unwrap();
        assert_eq!(
            bundled_helper_in(root, "aura-effects"),
            Some(root.join("bin/aura-effects"))
        );
        assert!(bundled_helper_in(root, "../aura").is_none());
    }
}
