use std::ffi::OsStr;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Desktop integration facts collected once when Aura starts. Detecting these
/// per frame would be expensive and could block rendering.
#[derive(Debug, Clone, Default)]
pub struct IntegrationInfo {
    pub niri: bool,
    pub niri_socket: bool,
    pub dms: bool,
    pub quickshell: bool,
    pub niri_version: Option<String>,
    pub dms_version: Option<String>,
}

pub fn detect() -> IntegrationInfo {
    let niri_socket = std::env::var_os("NIRI_SOCKET").is_some();
    let (niri, niri_version) = command_version("niri", &["--version"]);
    let (dms_installed, dms_version) = command_version("dms", &["version"]);
    let dms = dms_installed && process_running("dms");
    let quickshell =
        command_exists("quickshell") || process_running("quickshell") || process_running("dms");

    IntegrationInfo {
        niri: niri || niri_socket,
        niri_socket,
        dms,
        quickshell,
        niri_version,
        dms_version,
    }
}

fn command_exists(name: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {} >/dev/null 2>&1", name))
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// True when a DMS/dux shell that paints its own wallpaper is running.
/// The active shell determines Aura's layer selection.
pub fn shell_paints_own_wallpaper() -> bool {
    process_running("dms") || process_running("dux")
}

/// True when the shell has desktop widgets configured. DMS/dux place those on
/// the bottom layer, so Aura's wallpaper must stay on the background layer in
/// that case.
pub fn shell_desktop_widgets_configured() -> bool {
    static CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHE.get_or_init(|| {
        let Ok(output) = Command::new("dms")
            .args(["ipc", "call", "desktopWidget", "list"])
            .stderr(Stdio::null())
            .output()
        else {
            return false;
        };
        if !output.status.success() {
            return false;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let text = text.trim();
        !text.is_empty() && !text.to_lowercase().contains("no desktop widgets")
    })
}

fn command_version(name: &str, args: &[&str]) -> (bool, Option<String>) {
    let output = match Command::new(name).args(args).output() {
        Ok(output) => output,
        Err(_) => return (false, None),
    };
    if !output.status.success() {
        return (false, None);
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (true, (!text.is_empty()).then_some(text))
}

fn process_running(name: &str) -> bool {
    let output = Command::new("pgrep")
        .arg("-x")
        .arg(name)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    output.map(|s| s.success()).unwrap_or(false)
}

/// DMS uses its own wallpaper image for some translucent surfaces on Niri.
pub fn sync_dms_underlay(output: &str, media_path: &Path) {
    if crate::engine::DesktopEnvironment::detect() != crate::engine::DesktopEnvironment::Niri
        || !command_exists("dms")
        || !crate::config::Config::load().dms_underlay_sync
    {
        return;
    }

    // Probe the running shell before extracting a video frame. The shell may
    // still be starting when Aura restores its wallpapers at login.
    let global = dms_wallpaper_call("get", &[]);
    let outputs = super::outputs::detect_niri_outputs().unwrap_or_default();
    if global.is_none()
        && !outputs
            .iter()
            .any(|monitor| dms_wallpaper_call("getFor", &[OsStr::new(&monitor.name)]).is_some())
    {
        return;
    }
    let Some(poster) = crate::scanner::thumbs::poster_for_media(media_path)
        .and_then(|path| path.canonicalize().ok())
    else {
        return;
    };
    let image = poster.as_os_str();
    if output == "*" {
        if global
            .as_deref()
            .is_some_and(|path| OsStr::new(path) != image)
        {
            dms_wallpaper_call("set", &[image]);
        }
        for monitor in outputs {
            sync_dms_monitor(&monitor.name, image);
        }
    } else if !sync_dms_monitor(output, image)
        && global
            .as_deref()
            .is_some_and(|path| OsStr::new(path) != image)
        && matches!(outputs.as_slice(), [monitor] if monitor.name == output)
    {
        // In single-wallpaper mode, DMS may keep showing the global image
        // after setFor. Updating it is safe when this is the only output.
        dms_wallpaper_call("set", &[image]);
    }
}

/// Apply Aura's appearance preferences to the running Dux shell.
pub fn sync_dms_appearance(image: &Path, auto_accent: bool, mode: crate::config::ThemeMode) {
    if crate::engine::DesktopEnvironment::detect() != crate::engine::DesktopEnvironment::Niri {
        return;
    }
    if dms_ipc_call("theme", "getMode", &[]).is_none() {
        return;
    }

    if auto_accent {
        // Dux generates its own complete palette from the image synced above.
        // Its dynamic theme also updates shell surfaces and generated app themes.
        if dms_ipc_call("settings", "get", &[OsStr::new("currentThemeName")])
            .is_some_and(|name| name != "\"dynamic\"")
        {
            dms_ipc_call(
                "settings",
                "set",
                &[OsStr::new("currentThemeName"), OsStr::new("dynamic")],
            );
        }
    }

    let dark = match mode {
        crate::config::ThemeMode::Dark => Some(true),
        crate::config::ThemeMode::Light => Some(false),
        crate::config::ThemeMode::Auto => {
            crate::theme::palette::extract_palette(image).map(|palette| palette.is_dark)
        }
        crate::config::ThemeMode::Manual => None,
    };
    if let Some(dark) = dark {
        let target = if dark { "dark" } else { "light" };
        if dms_ipc_call("theme", "getMode", &[]).as_deref() != Some(target) {
            dms_ipc_call("theme", target, &[]);
        }
    }
}

fn sync_dms_monitor(output: &str, image: &OsStr) -> bool {
    let output = OsStr::new(output);
    let is_current =
        || dms_wallpaper_call("getFor", &[output]).is_some_and(|path| OsStr::new(&path) == image);
    is_current() || (dms_wallpaper_call("setFor", &[output, image]).is_some() && is_current())
}

fn dms_wallpaper_call(method: &str, args: &[&OsStr]) -> Option<String> {
    dms_ipc_call("wallpaper", method, args)
}

fn dms_ipc_call(target: &str, method: &str, args: &[&OsStr]) -> Option<String> {
    let mut child = Command::new("dms")
        .args(["ipc", "call", target, method])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let deadline = Instant::now() + Duration::from_millis(900);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                let mut reply = String::new();
                child.stdout.take()?.read_to_string(&mut reply).ok()?;
                reply.truncate(reply.trim_end_matches(['\r', '\n']).len());
                return (!reply.starts_with("ERROR")).then_some(reply);
            }
            Ok(Some(_)) => return None,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

pub fn niri_layer_rule() -> &'static str {
    "layer-rule {\n    match namespace=\"^mpvpaper$\"\n    place-within-backdrop true\n}\n"
}

pub fn niri_window_rule() -> &'static str {
    "// Optional: remember Aura's preferred size on Niri. Position is compositor-owned.\nwindow-rule {\n    match app-id=\"io.github.antwny.aura\"\n    default-column-width { proportion 0.55; }\n    default-window-height { proportion 0.75; }\n}\n"
}

pub fn niri_shortcuts() -> &'static str {
    "binds {\n    Mod+Shift+W { spawn \"aura\" \"switcher\"; }\n    Mod+Shift+P { spawn \"aura\" \"toggle-pause\"; }\n    Mod+Shift+S { spawn \"aura\" \"stop\"; }\n}\n"
}

pub fn niri_autostart() -> &'static str {
    "# Aura must start after NIRI_SOCKET exists and, if used, after DMS/Quickshell.\n# In ~/.config/niri/config.kdl:\nspawn-at-startup \"sh\" \"-lc\" \"sleep 2; exec aura --hidden\"\n\n# More reliable user service:\n# ~/.config/systemd/user/aura.service\n# [Unit]\n# Description=Aura live wallpaper daemon\n# After=graphical-session.target niri.service\n# PartOf=graphical-session.target\n# [Service]\n# ExecStart=%h/.local/bin/aura --hidden\n# Restart=on-failure\n# [Install]\n# WantedBy=graphical-session.target\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_rule_contains_namespace() {
        assert!(niri_layer_rule().contains("mpvpaper"));
        assert!(niri_layer_rule().contains("place-within-backdrop"));
    }
}
