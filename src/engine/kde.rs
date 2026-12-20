//! KDE Plasma backend.
//!
//! KWin deliberately keeps Plasma's desktop containment above wlr-layer-shell
//! surfaces, so mpvpaper cannot be used as a video wallpaper on Plasma. Aura
//! therefore talks to Plasma's wallpaper API over D-Bus. Aura owns a small
//! Plasma wallpaper package backed by the system Qt Multimedia decoder.
//! Static images continue to use Plasma's stock image plugin.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::config::AutoPauseMode;

pub const PLUGIN_ID: &str = "io.github.antwny.aura.wallpaper";
const PLUGIN_VERSION: &str = "1.0.0";
const PLASMA_SERVICE: &str = "org.kde.plasmashell";
const PLASMA_PATH: &str = "/PlasmaShell";
const PLASMA_INTERFACE: &str = "org.kde.PlasmaShell";
const IMAGE_PLUGIN_ID: &str = "org.kde.image";

fn data_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::iter::once(data_home)
        .chain(system.split(':').filter(|d| !d.is_empty()).map(PathBuf::from))
        .collect()
}

fn plugin_dirs() -> Vec<PathBuf> {
    data_dirs()
        .into_iter()
        .map(|dir| dir.join("plasma/wallpapers").join(PLUGIN_ID))
        .collect()
}

pub fn plugin_installed() -> bool {
    plugin_dirs().iter().any(|dir| {
        dir.join("metadata.json").is_file() && dir.join("contents/ui/main.qml").is_file()
    })
}

pub fn plugin_install_hint() -> String {
    "Aura's Plasma wallpaper component is unavailable. Install it from Aura settings.".into()
}

/// Install Aura's bundled Plasma package for this user. This never downloads
/// code at runtime or touches a third-party/distro-managed wallpaper package.
pub async fn install_plugin() -> Result<(), String> {
    tokio::task::spawn_blocking(install_plugin_sync)
        .await.map_err(|error| error.to_string())?
}

fn installed_version() -> Option<String> {
    plugin_dirs().iter().find_map(|dir| {
        let metadata = std::fs::read(dir.join("metadata.json")).ok()?;
        let value: serde_json::Value = serde_json::from_slice(&metadata).ok()?;
        value["KPlugin"]["Version"].as_str().map(str::to_owned)
    })
}

fn bundled_plugin_is_current() -> bool {
    plugin_dirs().iter().find(|dir| dir.join("metadata.json").is_file()).is_some_and(|dir| {
        [
            ("metadata.json", include_bytes!("../../resources/plasma-wallpaper/metadata.json").as_slice()),
            ("contents/config/main.xml", include_bytes!("../../resources/plasma-wallpaper/contents/config/main.xml").as_slice()),
            ("contents/ui/main.qml", include_bytes!("../../resources/plasma-wallpaper/contents/ui/main.qml").as_slice()),
        ].iter().all(|(name, expected)|
            std::fs::read(dir.join(name)).is_ok_and(|found| found == *expected))
    })
}

pub fn plugin_current() -> bool {
    installed_version().as_deref() == Some(PLUGIN_VERSION) && bundled_plugin_is_current()
}

fn install_plugin_sync() -> Result<(), String> {
    // Several screens may apply at once; only one may run kpackagetool.
    static INSTALL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = INSTALL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if plugin_current() {
        return Ok(());
    }
    let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let root = dir.path();
    let files = [
        ("metadata.json", include_bytes!("../../resources/plasma-wallpaper/metadata.json").as_slice()),
        ("contents/config/main.xml", include_bytes!("../../resources/plasma-wallpaper/contents/config/main.xml").as_slice()),
        ("contents/ui/main.qml", include_bytes!("../../resources/plasma-wallpaper/contents/ui/main.qml").as_slice()),
    ];
    for (name, bytes) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().ok_or("Invalid Plasma package path")?)
            .map_err(|error| error.to_string())?;
        std::fs::write(path, bytes).map_err(|error| error.to_string())?;
    }
    let output = std::process::Command::new("kpackagetool6")
        .args(["--type", "Plasma/Wallpaper", if installed_version().is_some() { "--upgrade" } else { "--install" }])
        .arg(root).output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    if !plugin_installed() {
        return Err("KPackage finished, but the Plasma plugin was not found".into());
    }
    Ok(())
}

fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(byte as char)
            }
            _ => uri.push_str(&format!("%{:02X}", byte)),
        }
    }
    uri
}

fn js_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into())
}

fn plasma_command() -> Option<&'static str> {
    ["qdbus6", "qdbus-qt6", "qdbus"]
        .into_iter()
        .find(|candidate| {
            Command::new(candidate)
                .arg("--version")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|status| status.success())
                .unwrap_or(false)
        })
}

/// True when a Qt D-Bus CLI, gdbus, or busctl is available.
pub fn dbus_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        plasma_command().is_some()
            || Command::new("gdbus")
                .arg("--version")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            || Command::new("busctl")
                .arg("--version")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
    })
}

/// Runs a Plasma scripting snippet. Plasma's evaluateScript is synchronous and
/// returns before the desktop has finished repainting, which is enough for us:
/// the containment owns the actual video lifecycle after that point.
pub fn evaluate_script(script: &str) -> Result<(), String> {
    // 1. Try qdbus / qdbus6 with full interface method name
    if let Some(command) = plasma_command() {
        let output = Command::new(command)
            .args([
                PLASMA_SERVICE,
                PLASMA_PATH,
                &format!("{}.evaluateScript", PLASMA_INTERFACE),
                script,
            ])
            .stdin(Stdio::null())
            .output();

        if let Ok(ref out) = output {
            if out.status.success() {
                return Ok(());
            }
        }

        // 2. Try qdbus without interface prefix (some Qt6/Plasma6 builds match bare method name)
        let output2 = Command::new(command)
            .args([PLASMA_SERVICE, PLASMA_PATH, "evaluateScript", script])
            .stdin(Stdio::null())
            .output();

        if let Ok(ref out) = output2 {
            if out.status.success() {
                return Ok(());
            }
        }
    }

    // 3. Fallback: try gdbus (direct D-Bus method call without Qt introspection)
    let gdbus_output = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            PLASMA_SERVICE,
            "--object-path",
            PLASMA_PATH,
            "--method",
            &format!("{}.evaluateScript", PLASMA_INTERFACE),
            script,
        ])
        .stdin(Stdio::null())
        .output();

    if let Ok(ref out) = gdbus_output {
        if out.status.success() {
            return Ok(());
        }
    }

    // 4. Fallback: try busctl (systemd D-Bus CLI, universally installed on Arch/CachyOS/systemd)
    let busctl_output = Command::new("busctl")
        .args([
            "--user",
            "call",
            PLASMA_SERVICE,
            PLASMA_PATH,
            PLASMA_INTERFACE,
            "evaluateScript",
            "s",
            script,
        ])
        .stdin(Stdio::null())
        .output();

    if let Ok(ref out) = busctl_output {
        if out.status.success() {
            return Ok(());
        }
    }

    // If all failed, gather error output from qdbus or available tool
    if let Some(command) = plasma_command() {
        let output = Command::new(command)
            .args([
                PLASMA_SERVICE,
                PLASMA_PATH,
                &format!("{}.evaluateScript", PLASMA_INTERFACE),
                script,
            ])
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("Could not run {}: {}", command, error))?;

        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let err = if stderr.is_empty() { stdout } else { stderr };
        return Err(if err.is_empty() {
            "Plasma scripting failed (unknown error)".into()
        } else {
            err
        });
    }

    Err("Neither qdbus6, qdbus, gdbus, nor busctl is available to communicate with KDE Plasma.".into())
}

/// Check if /PlasmaShell object is responsive without crawling the whole hierarchy.
fn is_plasmashell_responsive() -> bool {
    if let Some(command) = plasma_command() {
        if Command::new(command)
            .args([PLASMA_SERVICE, PLASMA_PATH])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return true;
        }
    }
    // Fallback: check via busctl
    if Command::new("busctl")
        .args(["--user", "introspect", PLASMA_SERVICE, PLASMA_PATH])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return true;
    }
    // Fallback: check via gdbus
    if Command::new("gdbus")
        .args(["introspect", "--session", "--dest", PLASMA_SERVICE, "--object-path", PLASMA_PATH])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return true;
    }
    false
}

/// Polls `probe` after each backoff until the deadline. Returns whether the
/// service became ready in time. Split from `wait_for_plasmashell` so tests
/// can verify the bounded-wait contract without spawning D-Bus clients.
fn poll_plasmashell_ready(
    deadline: Instant,
    mut probe: impl FnMut() -> bool,
    mut wait: impl FnMut(Duration),
) -> bool {
    while Instant::now() < deadline {
        wait(Duration::from_millis(250));
        if probe() {
            return true;
        }
    }
    false
}

/// Autostart can launch Aura before plasmashell has finished creating its
/// desktop containments. Wait briefly (once) for /PlasmaShell to be responsive.
fn wait_for_plasmashell() {
    static READY: AtomicBool = AtomicBool::new(false);
    if READY.load(Ordering::Relaxed) {
        return;
    }

    // Fast path: if plasmashell is already responsive, avoid any sleep or looping
    if is_plasmashell_responsive() {
        READY.store(true, Ordering::Relaxed);
        return;
    }

    // Slow path (only during early session autostart before plasmashell starts):
    let deadline = Instant::now() + Duration::from_secs(3);
    if poll_plasmashell_ready(deadline, is_plasmashell_responsive, std::thread::sleep) {
        // Desktops are created shortly after the service appears.
        std::thread::sleep(Duration::from_millis(300));
    }

    // Mark ready so subsequent manual user clicks do not block repeatedly
    READY.store(true, Ordering::Relaxed);
}

/// Plasma numbers its screens in its own (Qt) order, which is not the order the
/// compositor lists outputs in, so a screen is matched by where it sits on the
/// desktop instead of by position in a list.
fn screen_position_for_output(output: &str) -> Option<(i32, i32)> {
    if output == "*" || output.is_empty() {
        return None;
    }
    kscreen_position(output)
}

/// Last resort when KScreen cannot be asked: the output's index in the detected
/// list. Plasma's own order can differ, so this is only a best guess.
fn screen_index_for_output(output: &str) -> Option<usize> {
    if output == "*" || output.is_empty() {
        return None;
    }
    crate::engine::detect_outputs()
        .iter()
        .position(|monitor| monitor.name == output)
}

/// Desktop position of an output as KScreen reports it (the same coordinates
/// Plasma's `screenGeometry` uses).
fn kscreen_position(output: &str) -> Option<(i32, i32)> {
    let result = super::outputs::bounded_output(
        std::process::Command::new("kscreen-doctor").arg("-j"),
        Duration::from_secs(2),
    )?;
    if !result.status.success() {
        return None;
    }
    position_from_kscreen_json(&result.stdout, output)
}

fn position_from_kscreen_json(json: &[u8], output: &str) -> Option<(i32, i32)> {
    let value: serde_json::Value = serde_json::from_slice(json).ok()?;
    value.get("outputs")?.as_array()?.iter().find_map(|entry| {
        if entry.get("name")?.as_str()? != output {
            return None;
        }
        // A disabled output keeps its old position; it is not a screen.
        if entry.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
            return None;
        }
        let pos = entry.get("pos")?;
        Some((pos.get("x")?.as_i64()? as i32, pos.get("y")?.as_i64()? as i32))
    })
}

fn target_guard(output: &str) -> String {
    match screen_position_for_output(output) {
        Some((x, y)) => format!(
            "{{ if (all[i].screen < 0) continue; var g = screenGeometry(all[i].screen); if (g.left !== {x} || g.top !== {y}) continue; }}"
        ),
        None => match screen_index_for_output(output) {
            Some(index) => format!("if (all[i].screen !== {}) continue;", index),
            None => String::new(),
        },
    }
}

fn desktop_loop(output: &str, body: &str) -> String {
    format!(
        "var all = desktops();\nfor (var i = 0; i < all.length; i++) {{\n  {} \n  var d = all[i];\n{}\n}}\n",
        target_guard(output),
        body
    )
}

fn image_fill_mode(scaling: &str) -> u32 {
    // Plasma image wallpaper FillMode: 0 stretch, 1 preserve fit, 2 preserve crop.
    match scaling {
        "stretch" => 0,
        "fill" => 2,
        _ => 1,
    }
}

fn video_fill_mode(scaling: &str) -> u32 {
    match scaling {
        "stretch" => 0,
        "fill" => 2,
        _ => 1,
    }
}

fn plugin_config_group() -> String {
    format!(
        "d.currentConfigGroup = new Array(\"Wallpaper\", \"{}\", \"General\");",
        PLUGIN_ID
    )
}

/// Applies a still image to a single output when possible. If Plasma's screen
/// numbering cannot be matched, all desktops are updated as a safe fallback.
pub fn set_image_on_output(output: &str, path: &Path, scaling: &str) -> Result<(), String> {
    wait_for_plasmashell();
    let uri = js_string(&file_uri(path));
    let fill_mode = image_fill_mode(scaling);
    let body = format!(
        "  d.wallpaperPlugin = \"{}\";\n  d.currentConfigGroup = new Array(\"Wallpaper\", \"{}\", \"General\");\n  d.writeConfig(\"Image\", {});\n  d.writeConfig(\"FillMode\", {});",
        IMAGE_PLUGIN_ID, IMAGE_PLUGIN_ID, uri, fill_mode
    );
    evaluate_script(&desktop_loop(output, &body))
}

pub fn set_video_on_output(
    output: &str,
    path: &Path,
    scaling: &str,
    mute: bool,
    volume: u8,
    auto_pause: bool,
    auto_pause_mode: AutoPauseMode,
) -> Result<(), String> {
    install_plugin_sync()?;
    wait_for_plasmashell();
    let video = js_string(&file_uri(path));
    // Applying a video must not wait for an FFmpeg poster extraction. The
    // library normally has one cached already; the player can start directly
    // when it does not.
    let poster = [
        crate::scanner::thumbs::master_poster_path(path),
        crate::scanner::thumbs::thumb_path_for_video(path),
    ]
    .into_iter()
    .find(|candidate| candidate.is_file())
    .map(|path| file_uri(&path))
    .unwrap_or_default();
    let poster = js_string(&poster);
    let fill_mode = video_fill_mode(scaling);
    let volume = (volume as f32 / 100.0).clamp(0.0, 1.0);
    let paused = auto_pause && crate::toplevels::snapshot()
        .filter(|snapshot| snapshot.available && crate::toplevels::watcher_alive())
        .is_some_and(|snapshot| snapshot.should_pause(auto_pause_mode, output));
    let body = format!(
        "  d.wallpaperPlugin = \"{}\";\n  {}\n  d.writeConfig(\"VideoSource\", {});\n  d.writeConfig(\"PosterSource\", {});\n  d.writeConfig(\"FillMode\", {});\n  d.writeConfig(\"Muted\", {});\n  d.writeConfig(\"Volume\", {});\n  d.writeConfig(\"Paused\", {});\n  d.reloadConfig();",
        PLUGIN_ID,
        plugin_config_group(),
        video,
        poster,
        fill_mode,
        mute,
        volume,
        paused
    );
    evaluate_script(&desktop_loop(output, &body))
}

/// Change only the plugin's audio setting, leaving the selected video intact.
pub fn set_mute(mute: bool) -> bool {
    let body = format!(
        "  if (d.wallpaperPlugin !== \"{}\") continue;\n  {}\n  d.writeConfig(\"Muted\", {});\n  d.reloadConfig();",
        PLUGIN_ID, plugin_config_group(), mute
    );
    evaluate_script(&desktop_loop("*", &body)).is_ok()
}

pub fn set_volume(volume: u8) -> bool {
    let body = format!(
        "  if (d.wallpaperPlugin !== \"{}\") continue;\n  {}\n  d.writeConfig(\"Volume\", {});\n  d.reloadConfig();",
        PLUGIN_ID, plugin_config_group(), (volume as f32 / 100.0).clamp(0.0, 1.0)
    );
    evaluate_script(&desktop_loop("*", &body)).is_ok()
}

/// Synchronize the pause flag without changing the source or rebuilding the
/// Plasma containment. The QML player reacts to this property in place.
pub fn set_paused(output: &str, paused: bool) -> bool {
    let body = format!(
        "  if (d.wallpaperPlugin !== \"{}\") continue;\n  {}\n  d.writeConfig(\"Paused\", {});\n  d.reloadConfig();",
        PLUGIN_ID, plugin_config_group(), paused
    );
    evaluate_script(&desktop_loop(output, &body)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_string_escapes_quotes_and_slashes() {
        assert_eq!(js_string("a/b"), "\"a/b\"");
        assert_eq!(js_string("a\"b"), "\"a\\\"b\"");
    }

    #[test]
    fn file_uri_encodes_spaces() {
        assert_eq!(file_uri(Path::new("/a/b c.mkv")), "file:///a/b%20c.mkv");
    }

    #[test]
    fn fill_modes_match_plasma_contract() {
        assert_eq!(image_fill_mode("fill"), 2);
        assert_eq!(image_fill_mode("fit"), 1);
        assert_eq!(image_fill_mode("stretch"), 0);
        assert_eq!(video_fill_mode("fill"), 2);
        assert_eq!(video_fill_mode("fit"), 1);
        assert_eq!(video_fill_mode("stretch"), 0);
    }

    #[test]
    fn kscreen_json_gives_each_output_its_own_position() {
        let json = br#"{"outputs":[{"name":"DP-3","enabled":true,"pos":{"x":0,"y":0}},{"name":"DP-1","pos":{"x":2560,"y":0}},{"name":"eDP-1","enabled":false,"pos":{"x":0,"y":0}}]}"#;
        assert_eq!(position_from_kscreen_json(json, "eDP-1"), None);
        assert_eq!(position_from_kscreen_json(json, "DP-1"), Some((2560, 0)));
        assert_eq!(position_from_kscreen_json(json, "DP-3"), Some((0, 0)));
        assert_eq!(position_from_kscreen_json(json, "HDMI-1"), None);
    }

    #[test]
    fn desktop_loop_generates_valid_javascript_structure() {
        let script = desktop_loop("*", "d.wallpaperPlugin = \"test\";");
        assert!(script.contains("var all = desktops();"));
        assert!(script.contains("for (var i = 0; i < all.length; i++)"));
        assert!(script.contains("d.wallpaperPlugin = \"test\";"));
    }

    #[test]
    fn wait_for_plasmashell_stops_at_deadline() {
        let start = Instant::now();
        let mut probes = 0;
        let ready = poll_plasmashell_ready(
            start + Duration::from_millis(5),
            || {
                probes += 1;
                false
            },
            |_| {},
        );

        assert!(!ready);
        assert!(probes >= 1, "must probe before giving up");
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "must stop polling at the deadline"
        );
    }

    #[test]
    fn wait_for_plasmashell_returns_as_soon_as_ready() {
        let mut probes = 0;
        let ready = poll_plasmashell_ready(
            Instant::now() + Duration::from_secs(1),
            || {
                probes += 1;
                probes == 3
            },
            |_| {},
        );

        assert!(ready);
        assert_eq!(probes, 3, "must stop probing once the service responds");
    }
}
