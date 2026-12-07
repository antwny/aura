//! `aura uninstall` — removes an installed Aura copy and its session hooks.
//!
//! The command is intentionally conservative: it removes only files that the
//! Aura installer creates. Wallpapers, downloaded media and any other personal
//! files are left untouched. Settings and cache are kept unless `--purge` is
//! passed explicitly.

use crate::i18n::Language;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const APP_ID: &str = "io.github.antwny.aura";
const BINARIES: &[&str] = &["aura", "aura-effects", "aura-depth", "mpvpaper"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    User,
    System,
}

#[derive(Debug, Default)]
struct Options {
    scope: Option<Scope>,
    purge: bool,
    yes: bool,
}

pub fn run(args: &[String], lang: Language) -> i32 {
    let options = match parse_options(args, lang) {
        Ok(Some(options)) => options,
        Ok(None) => return 0,
        Err(code) => return code,
    };

    if options.scope.is_none() && running_from_package_manager() {
        eprintln!("{}", lang.cli_uninstall_package_managed());
        return 1;
    }

    let scope = match options.scope.or_else(default_scope) {
        Some(scope) => scope,
        None => {
            eprintln!("{}", lang.cli_uninstall_not_found());
            return 1;
        }
    };

    let Some(prefix) = prefix_for(scope) else {
        eprintln!("{}", lang.cli_uninstall_not_found());
        return 1;
    };

    if !has_installation(&prefix) {
        eprintln!("{}", lang.cli_uninstall_not_found());
        return 1;
    }

    if scope == Scope::System && !is_root() {
        eprintln!(
            "{}",
            lang.cli_uninstall_requires_root(&display_prefix(scope))
        );
        return 1;
    }

    if !options.yes {
        print!("{}", lang.cli_uninstall_confirm(&display_prefix(scope)));
        let _ = io::stdout().flush();
        let mut answer = String::new();
        if io::stdin().read_line(&mut answer).is_err() {
            println!("{}", lang.cli_uninstall_cancelled());
            return 1;
        }
        let answer = answer.trim().to_lowercase();
        if !matches!(answer.as_str(), "y" | "yes" | "s" | "si" | "sí") {
            println!("{}", lang.cli_uninstall_cancelled());
            return 1;
        }
    }

    println!("{}", lang.cli_uninstall_starting(&display_prefix(scope)));
    println!("{}", lang.cli_uninstall_stopping());

    terminate_other_aura_processes();
    let mut engine = crate::engine::WallpaperEngine::new();
    engine.stop_all();
    if scope == Scope::User {
        let _ = crate::autostart::disable();
    }

    let mut failures = Vec::new();
    remove_prefix(&prefix, &mut failures);
    remove_user_hooks(&mut failures);

    let mut purged = Vec::new();
    if options.purge {
        purge_data(&mut purged, &mut failures);
    }

    refresh_caches(&prefix);

    if !failures.is_empty() {
        eprintln!("{}", lang.cli_uninstall_failed(&failures.join("\n")));
        return 1;
    }

    println!("{}", lang.cli_uninstall_removed(&display_prefix(scope)));
    for path in purged {
        println!("{}", lang.cli_uninstall_purged(&path));
    }
    println!("{}", lang.cli_uninstall_complete());
    println!("{}", lang.cli_uninstall_kept());
    if !options.purge {
        println!("{}", lang.cli_uninstall_purge_hint());
    }
    0
}

fn parse_options(args: &[String], lang: Language) -> Result<Option<Options>, i32> {
    let mut options = Options::default();
    let mut user = false;
    let mut system = false;

    for arg in args {
        match arg.as_str() {
            "--user" => user = true,
            "--system" => system = true,
            "--purge" => options.purge = true,
            "--yes" | "-y" => options.yes = true,
            "-h" | "--help" => {
                println!("{}", lang.cli_uninstall_usage());
                return Ok(None);
            }
            other => {
                eprintln!("{}", lang.cli_uninstall_unknown_option(other));
                eprintln!("{}", lang.cli_uninstall_usage());
                return Err(2);
            }
        }
    }

    if user && system {
        eprintln!("{}", lang.cli_uninstall_conflicting_scopes());
        eprintln!("{}", lang.cli_uninstall_usage());
        return Err(2);
    }
    if user {
        options.scope = Some(Scope::User);
    } else if system {
        options.scope = Some(Scope::System);
    }

    Ok(Some(options))
}

fn default_scope() -> Option<Scope> {
    if let Ok(exe) = std::env::current_exe() {
        let exe = exe.canonicalize().unwrap_or(exe);
        if let Some(home) = effective_home() {
            if exe.starts_with(home.join(".local")) {
                return Some(Scope::User);
            }
        }
        if exe.starts_with("/usr/local") {
            return Some(Scope::System);
        }
    }

    if prefix_for(Scope::User).is_some_and(|prefix| has_installation(&prefix)) {
        return Some(Scope::User);
    }
    if prefix_for(Scope::System).is_some_and(|prefix| has_installation(&prefix)) {
        return Some(Scope::System);
    }
    None
}

fn prefix_for(scope: Scope) -> Option<PathBuf> {
    match scope {
        Scope::User => effective_home().map(|home| home.join(".local")),
        Scope::System => Some(PathBuf::from("/usr/local")),
    }
}

fn display_prefix(scope: Scope) -> String {
    match scope {
        Scope::User => "~/.local".to_string(),
        Scope::System => "/usr/local".to_string(),
    }
}

fn has_installation(prefix: &Path) -> bool {
    BINARIES
        .iter()
        .any(|name| prefix.join("bin").join(name).is_file())
        || prefix
            .join("share/applications")
            .join(format!("{APP_ID}.desktop"))
            .is_file()
        || prefix
            .join("share/metainfo")
            .join(format!("{APP_ID}.metainfo.xml"))
            .is_file()
        || prefix
            .join("share/icons/hicolor/scalable/apps")
            .join(format!("{APP_ID}.svg"))
            .is_file()
}

fn running_from_package_manager() -> bool {
    if Path::new("/.flatpak-info").exists()
        || std::env::var_os("FLATPAK_ID").is_some()
        || std::env::var_os("SNAP").is_some()
    {
        return true;
    }

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let exe = exe.canonicalize().unwrap_or(exe);
    exe.starts_with("/usr/bin")
        || exe.starts_with("/bin")
        || exe.starts_with("/nix/store")
        || exe.starts_with("/snap")
        || exe.starts_with("/var/lib/flatpak")
}

fn remove_prefix(prefix: &Path, failures: &mut Vec<String>) {
    let bin = prefix.join("bin");
    for name in BINARIES {
        remove_path(&bin.join(name), failures);
    }

    remove_path(
        &prefix
            .join("share/applications")
            .join(format!("{APP_ID}.desktop")),
        failures,
    );
    remove_path(
        &prefix
            .join("share/metainfo")
            .join(format!("{APP_ID}.metainfo.xml")),
        failures,
    );

    let icons = prefix.join("share/icons/hicolor");
    remove_path(
        &icons.join("scalable/apps").join(format!("{APP_ID}.svg")),
        failures,
    );
    for name in [
        "navbar-open-symbolic.svg",
        "navbar-closed-symbolic.svg",
        "fire-symbolic.svg",
    ] {
        remove_path(&icons.join("scalable/actions").join(name), failures);
    }

    // Installers may also leave raster icon overrides in size-specific folders.
    if let Ok(entries) = std::fs::read_dir(&icons) {
        for entry in entries.filter_map(Result::ok) {
            remove_path(
                &entry.path().join("apps").join(format!("{APP_ID}.png")),
                failures,
            );
        }
    }
}

fn remove_user_hooks(failures: &mut Vec<String>) {
    if let Some(config) = config_home() {
        remove_path(&config.join("environment.d/50-aura.conf"), failures);
        remove_path(
            &config.join("autostart").join(format!("{APP_ID}.desktop")),
            failures,
        );
        remove_path(&config.join("systemd/user/aura.service"), failures);
        remove_path(
            &config.join("systemd/user/default.target.wants/aura.service"),
            failures,
        );
    }

    if let Some(data) = data_home() {
        let aura_dir = data.join("aura");
        remove_path(&aura_dir.join("autostart.sh"), failures);
        let _ = std::fs::remove_dir(&aura_dir);

        let wallpaper = data.join("plasma/wallpapers/io.github.antwny.aura.wallpaper");
        let belongs_to_aura = std::fs::read(wallpaper.join("metadata.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .is_some_and(|metadata| metadata["KPlugin"]["Id"] == "io.github.antwny.aura.wallpaper");
        if belongs_to_aura {
            if let Err(error) = std::fs::remove_dir_all(&wallpaper) {
                failures.push(format!("{}: {}", wallpaper.display(), error));
            }
        }

        let gnome = data.join("gnome-shell/extensions/aura-wallpaper@antwny.github.io");
        let aura_gnome = std::fs::read(gnome.join("metadata.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .is_some_and(|metadata| metadata["uuid"] == "aura-wallpaper@antwny.github.io");
        if aura_gnome {
            let _ = Command::new("gnome-extensions")
                .args(["disable", "aura-wallpaper@antwny.github.io"])
                .stdout(Stdio::null()).stderr(Stdio::null()).status();
            if let Err(error) = std::fs::remove_dir_all(&gnome) {
                failures.push(format!("{}: {}", gnome.display(), error));
            }
        }
    }
}

fn purge_data(purged: &mut Vec<String>, failures: &mut Vec<String>) {
    let mut dirs = Vec::new();
    if let Some(config) = config_home() {
        dirs.push(config.join("aura"));
    }
    if let Some(cache) = cache_home() {
        dirs.push(cache.join("aura"));
    }

    for dir in dirs {
        if !dir.exists() {
            continue;
        }
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => purged.push(dir.display().to_string()),
            Err(error) => failures.push(format!("{}: {}", dir.display(), error)),
        }
    }
}

fn remove_path(path: &Path, failures: &mut Vec<String>) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => failures.push(format!("{}: {}", path.display(), error)),
    }
}

fn refresh_caches(prefix: &Path) {
    let applications = prefix.join("share/applications");
    if applications.is_dir() {
        let _ = Command::new("update-desktop-database")
            .arg(&applications)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    let icons = prefix.join("share/icons/hicolor");
    if icons.is_dir() {
        let _ = Command::new("gtk-update-icon-cache")
            .args(["-f", "-t"])
            .arg(&icons)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Stops other Aura processes owned by the same user before their files are
/// removed. The current `aura uninstall` process is skipped.
#[cfg(unix)]
fn terminate_other_aura_processes() {
    use std::os::unix::fs::MetadataExt;

    let current = std::process::id() as i32;
    let uid = unsafe { libc::geteuid() };
    let mut pids = Vec::new();

    let Ok(entries) = std::fs::read_dir("/proc") else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<i32>().ok())
        else {
            continue;
        };
        if pid == current {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.uid() != uid {
            continue;
        }
        let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) else {
            continue;
        };
        if matches!(comm.trim(), "aura" | "aura-effects" | "aura-depth") {
            pids.push(pid);
        }
    }

    if pids.is_empty() {
        return;
    }
    for pid in &pids {
        unsafe {
            libc::kill(*pid, libc::SIGTERM);
        }
    }

    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if pids
            .iter()
            .all(|pid| !Path::new(&format!("/proc/{pid}")).exists())
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(not(unix))]
fn terminate_other_aura_processes() {}

fn is_root() -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

/// When the command is run through `sudo`, clean the invoking user's session
/// hooks instead of root's. A system-wide install may still have an autostart
/// entry in the real user's home.
fn effective_home() -> Option<PathBuf> {
    if is_root() {
        if let Some(user) = std::env::var_os("SUDO_USER") {
            if let Some(home) = passwd_home(&user.to_string_lossy()) {
                return Some(home);
            }
        }
    }
    home_dir()
}

fn passwd_home(user: &str) -> Option<PathBuf> {
    let content = std::fs::read_to_string("/etc/passwd").ok()?;
    content.lines().find_map(|line| {
        let mut fields = line.split(':');
        if fields.next()? != user {
            return None;
        }
        let _password = fields.next()?;
        let _uid = fields.next()?;
        let _gid = fields.next()?;
        let _gecos = fields.next()?;
        let home = fields.next()?;
        (!home.is_empty()).then(|| PathBuf::from(home))
    })
}

fn xdg_dir(variable: &str, fallback: &str) -> Option<PathBuf> {
    if let Some(value) = std::env::var_os(variable) {
        if !value.is_empty() {
            return Some(PathBuf::from(value));
        }
    }
    effective_home().map(|home| home.join(fallback))
}

fn config_home() -> Option<PathBuf> {
    xdg_dir("XDG_CONFIG_HOME", ".config")
}

fn cache_home() -> Option<PathBuf> {
    xdg_dir("XDG_CACHE_HOME", ".cache")
}

fn data_home() -> Option<PathBuf> {
    xdg_dir("XDG_DATA_HOME", ".local/share")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_explicit_scope_and_flags() {
        let options = parse_options(
            &["--user".into(), "--purge".into(), "--yes".into()],
            Language::En,
        )
        .expect("valid options")
        .expect("help not requested");

        assert_eq!(options.scope, Some(Scope::User));
        assert!(options.purge);
        assert!(options.yes);
    }

    #[test]
    fn rejects_conflicting_scopes() {
        let result = parse_options(&["--user".into(), "--system".into()], Language::En);
        assert_eq!(result.expect_err("conflict"), 2);
    }

    #[test]
    fn help_does_not_uninstall() {
        let result = parse_options(&["--help".into()], Language::En);
        assert!(matches!(result, Ok(None)));
    }

    #[test]
    fn detects_and_removes_installed_files() {
        let dir = tempfile::tempdir().unwrap();
        let prefix = dir.path();

        for path in [
            prefix.join("bin/aura"),
            prefix.join("bin/aura-effects"),
            prefix.join("bin/aura-depth"),
            prefix.join("bin/mpvpaper"),
            prefix.join("share/applications/io.github.antwny.aura.desktop"),
            prefix.join("share/icons/hicolor/scalable/apps/io.github.antwny.aura.svg"),
            prefix.join("share/icons/hicolor/scalable/actions/navbar-open-symbolic.svg"),
            prefix.join("share/icons/hicolor/scalable/actions/navbar-closed-symbolic.svg"),
            prefix.join("share/icons/hicolor/scalable/actions/fire-symbolic.svg"),
            prefix.join("share/icons/hicolor/48x48/apps/io.github.antwny.aura.png"),
            prefix.join("share/metainfo/io.github.antwny.aura.metainfo.xml"),
        ] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"x").unwrap();
        }

        let keep = prefix.join("bin/unrelated");
        std::fs::write(&keep, b"x").unwrap();

        assert!(has_installation(prefix));

        let mut failures = Vec::new();
        remove_prefix(prefix, &mut failures);

        assert!(failures.is_empty(), "{failures:?}");
        assert!(!prefix.join("bin/aura").exists());
        assert!(!prefix
            .join("share/applications/io.github.antwny.aura.desktop")
            .exists());
        assert!(!prefix
            .join("share/icons/hicolor/48x48/apps/io.github.antwny.aura.png")
            .exists());
        assert!(keep.exists());
        assert!(!has_installation(prefix));
    }
}
