//! GNOME Shell wallpaper backend owned by Aura.
//! The Shell extension places a separate GTK renderer behind each monitor.
//! Video decoding never runs inside gnome-shell.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const PROTOCOL: u64 = 2;
/// Version of the embedded GNOME Shell component (keep in sync with metadata.json).
pub const PLUGIN_VERSION: u64 = 4;
pub const SESSION_RESTART_REQUIRED: &str = "GNOME_SESSION_RESTART_REQUIRED";
static INSTALLED: AtomicBool = AtomicBool::new(false);
static RUNTIME: OnceLock<Mutex<(Value, Option<Instant>)>> = OnceLock::new();
static BRIDGE_ERROR: OnceLock<Mutex<Option<String>>> = OnceLock::new();

pub fn runtime() -> Value {
    let cache = RUNTIME.get_or_init(|| Mutex::new((json!({}), None))).lock().unwrap_or_else(|e| e.into_inner());
    if cache.1.is_some_and(|time| time.elapsed() < Duration::from_secs(12)) { cache.0.clone() }
    else { json!({"active": false}) }
}

pub fn bridge_error() -> Option<String> {
    BRIDGE_ERROR.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn record_error(error: Option<String>) {
    *BRIDGE_ERROR.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|e| e.into_inner()) = error;
}

fn variant_string(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn parse_variant_string(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.len() < 2 || !matches!(value.as_bytes()[0], b'\'' | b'"') {
        return Err("Invalid GNOME string response".into());
    }
    let mut chars = value[1..value.len()-1].chars();
    let mut result = String::new();
    while let Some(ch) = chars.next() {
        if ch != '\\' { result.push(ch); continue; }
        result.push(match chars.next().ok_or("Incomplete GNOME string escape")? {
            'n' => '\n', 'r' => '\r', 't' => '\t', other => other,
        });
    }
    Ok(result)
}

fn setting(key: &str, value: &str) -> Result<(), String> {
    run(Command::new("gsettings").arg("--schemadir").arg(schema_dir())
        .args(["set", SCHEMA, key, value])).map(|_| ())
}

pub fn refresh_runtime() -> Result<(), String> {
    let text = run(Command::new("gsettings").arg("--schemadir").arg(schema_dir())
        .args(["get", SCHEMA, "runtime"]))?;
    let value: Value = serde_json::from_str(&parse_variant_string(&text)?).map_err(|e| e.to_string())?;
    *RUNTIME.get_or_init(|| Mutex::new((json!({}), None))).lock().unwrap_or_else(|e| e.into_inner()) = (value, Some(Instant::now()));
    Ok(())
}

// One worker serializes policy/effects updates and coalesces repeated values.
// UI rendering never launches a command or waits for GNOME Shell.
fn enqueue(key: &'static str, value: String) -> Result<(), String> {
    static WORKER: OnceLock<std::sync::mpsc::Sender<(&'static str, String)>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (send, receive) = std::sync::mpsc::channel::<(&'static str, String)>();
        std::thread::spawn(move || {
            let mut applied = std::collections::HashMap::new();
            while let Ok(first) = receive.recv() {
                let mut pending = std::collections::HashMap::from([first]);
                pending.extend(receive.try_iter());
                for (key, value) in pending {
                    if applied.get(key) == Some(&value) { continue; }
                    match install_plugin().and_then(|_| setting(key, &value)) {
                        Ok(()) => { applied.insert(key, value); record_error(None); }
                        Err(error) => { eprintln!("[Aura GNOME] {error}"); record_error(Some(error)); }
                    }
                }
            }
        });
        send
    }).send((key, value)).map_err(|e| e.to_string())
}

pub(crate) fn lyrics_payload(config: &crate::config::Config) -> Value {
    json!({
        "enabled": config.lyrics_enabled,
        "size": crate::config::clamp_lyrics_size(config.lyrics_size),
        "width_pct": crate::config::clamp_lyrics_width(config.lyrics_width_pct),
        "position": crate::config::clamp_lyrics_position(config.lyrics_position),
        "position_x": crate::config::clamp_lyrics_position_x(config.lyrics_position_x),
        "offset_ms": crate::config::clamp_lyrics_offset(config.lyrics_offset_ms),
        "auto_pause": config.lyrics_auto_pause,
    })
}

/// True when the installed and running GNOME component understands the lyrics payload
/// (same protocol and component version as the files embedded in this build).
pub fn lyrics_component_ready() -> bool {
    plugin_installed()
        && plugin_enabled()
        && runtime()["version"].as_u64() == Some(PLUGIN_VERSION)
}

pub fn sync_policy(config: &crate::config::Config) {
    let appimage = crate::appimage::is_running_from_appimage();
    let launcher = if appimage {
        crate::appimage::image_file()
    } else {
        std::env::current_exe().ok()
    };
    let binary = if appimage {
        launcher.clone()
    } else {
        std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("aura-effects")))
    };
    let policy = json!({"protocol": PROTOCOL, "auto_pause": config.auto_pause,
        "auto_pause_mode": config.auto_pause_mode, "smart_pause": config.smart_pause,
        "pause_on_battery": config.pause_on_battery, "language": config.language,
        "hwdec": config.hwdec, "gpu_preference": config.gpu_preference,
        "effects_binary": binary.filter(|p| p.is_file()), "effects_appimage": appimage,
        "launcher": launcher.filter(|p| p.is_file()), "aura_pid": std::process::id()});
    let _ = enqueue("policy", variant_string(&policy.to_string()));
    let _ = enqueue("lyrics", variant_string(&lyrics_payload(config).to_string()));
}

pub fn set_game_pids(pids: Vec<u32>) { let _ = enqueue("game-pids", variant_string(&json!(pids).to_string())); }
pub fn set_on_battery(value: bool) { let _ = enqueue("on-battery", value.to_string()); }

#[derive(Clone, Copy, Debug)]
pub struct ApplyTicket { epoch: u64, serial: u64 }
#[derive(Default)]
struct Requests { epoch: u64, serial: u64, outputs: std::collections::HashMap<String, u64> }
fn requests() -> &'static Mutex<Requests> { static VALUE: OnceLock<Mutex<Requests>> = OnceLock::new(); VALUE.get_or_init(Default::default) }
pub fn begin_request(output: &str) -> ApplyTicket {
    let mut state = requests().lock().unwrap_or_else(|e| e.into_inner());
    state.serial += 1;
    if output == "*" { state.epoch += 1; state.outputs.clear(); }
    else { state.outputs.remove("*"); }
    let serial = state.serial;
    state.outputs.insert(output.into(), serial);
    ApplyTicket { epoch: state.epoch, serial }
}
fn current_request(output: &str, ticket: ApplyTicket) -> bool {
    let state = requests().lock().unwrap_or_else(|e| e.into_inner());
    state.epoch == ticket.epoch && state.outputs.get(output) == Some(&ticket.serial)
}


pub const PLUGIN_UUID: &str = "aura-wallpaper@antwny.github.io";
const SCHEMA: &str = "io.github.antwny.aura.wallpaper";
const BACKGROUND_SCHEMA: &str = "org.gnome.desktop.background";

pub fn is_active() -> bool {
    if cfg!(test) { return false; }
    crate::engine::DesktopEnvironment::detect() == crate::engine::DesktopEnvironment::Gnome
}

fn extension_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty()).map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    data.join("gnome-shell/extensions").join(PLUGIN_UUID)
}

fn schema_dir() -> PathBuf { extension_dir().join("schemas") }

pub fn plugin_installed() -> bool {
    extension_dir().join("metadata.json").is_file()
        && extension_dir().join("extension.js").is_file()
        && schema_dir().join("gschemas.compiled").is_file()
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|error| format!("{}: {error}", cmd.get_program().to_string_lossy()))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() { break; }
        if Instant::now() >= deadline {
            let _ = child.kill(); let _ = child.wait();
            return Err(format!("{} timed out", cmd.get_program().to_string_lossy()));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).trim().into()) }
    else { Err(String::from_utf8_lossy(&out.stderr).trim().into()) }
}

pub fn plugin_state() -> Option<String> {
    run(Command::new("gnome-extensions").args(["info", PLUGIN_UUID]))
        .ok()?.lines().find_map(|line| line.trim().strip_prefix("State: ").map(str::to_string))
}

pub fn plugin_enabled() -> bool { let state = runtime(); state["active"] == true && state["protocol"] == PROTOCOL }

pub fn install_plugin() -> Result<(), String> {
    if INSTALLED.load(Ordering::Acquire) { return Ok(()); }
    static INSTALL_LOCK: Mutex<()> = Mutex::new(());
    let _install = INSTALL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if INSTALLED.load(Ordering::Acquire) { return Ok(()); }
    let version = run(Command::new("gnome-shell").arg("--version"))?;
    if !version.split_whitespace().any(|part| part.starts_with("51.")) {
        return Err(format!("Aura's GNOME component currently supports Shell 51; found {version}"));
    }
    let root = extension_dir();
    let files: &[(&str, &[u8])] = &[
        ("metadata.json", include_bytes!("../../resources/gnome-wallpaper/metadata.json")),
        ("extension.js", include_bytes!("../../resources/gnome-wallpaper/extension.js")),
        ("aura.svg", include_bytes!("../../resources/icons/hicolor/scalable/apps/io.github.antwny.aura.svg")),
        ("policy.js", include_bytes!("../../resources/gnome-wallpaper/policy.js")),
        ("renderer.js", include_bytes!("../../resources/gnome-wallpaper/renderer.js")),
        ("spectrum.js", include_bytes!("../../resources/gnome-wallpaper/spectrum.js")),
        ("lyrics.js", include_bytes!("../../resources/gnome-wallpaper/lyrics.js")),
        ("schemas/io.github.antwny.aura.wallpaper.gschema.xml", include_bytes!("../../resources/gnome-wallpaper/schemas/io.github.antwny.aura.wallpaper.gschema.xml")),
    ];
    let mut schema_changed = !schema_dir().join("gschemas.compiled").is_file();
    for (name, bytes) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().ok_or("Invalid GNOME extension path")?)
            .map_err(|error| error.to_string())?;
        if std::fs::read(&path).ok().as_deref() != Some(*bytes) {
            atomic_write(&path, bytes)?;
            schema_changed |= name.ends_with(".xml");
        }
    }
    if schema_changed { run(Command::new("glib-compile-schemas").arg(schema_dir()))?; }
    if !plugin_enabled() {
        // Shell only discovers newly copied user extensions when a Wayland
        // session starts. Mark it enabled now so the next login loads it.
        let enabled = run(Command::new("gsettings").args(["get", "org.gnome.shell", "enabled-extensions"]))?;
        if !enabled.contains(PLUGIN_UUID) {
            let mut entries: Vec<String> = enabled.split('\'')
                .enumerate().filter_map(|(index, value)| (index % 2 == 1).then_some(value.to_string()))
                .collect();
            entries.push(PLUGIN_UUID.to_string());
            let value = format!("[{}]", entries.iter().map(|entry| format!("'{}'", entry.replace('\\', "\\\\").replace('\'', "\\'"))).collect::<Vec<_>>().join(", "));
            run(Command::new("gsettings").args(["set", "org.gnome.shell", "enabled-extensions", &value]))?;
        }
        // This succeeds immediately on an existing installation. A fresh
        // extension becomes available when the user next logs into GNOME.
        let _ = run(Command::new("gnome-extensions").args(["enable", PLUGIN_UUID]));
    }
    INSTALLED.store(true, Ordering::Release);
    Ok(())
}

fn state_path() -> PathBuf { crate::config::Config::config_dir().join("gnome-wallpaper.json") }

fn state_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|error| error.into_inner())
}

fn load_state() -> Value {
    std::fs::read(state_path()).ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_else(|| json!({"outputs": {}}))
}

fn save_state(state: &Value) -> Result<(), String> {
    let serialized = serde_json::to_string(state).map_err(|error| error.to_string())?;
    let path = state_path();
    std::fs::create_dir_all(path.parent().ok_or("Invalid Aura config path")?)
        .map_err(|error| error.to_string())?;
    atomic_write(&path, serialized.as_bytes())?;
    // gsettings is the bridge to the Shell extension and renderer processes.
    let variant = format!("'{}'", serialized.replace('\\', "\\\\").replace('\'', "\\'"));
    run(Command::new("gsettings").arg("--schemadir").arg(schema_dir())
        .args(["set", SCHEMA, "state", &variant]))?;
    Ok(())
}

fn set_entry(output: &str, path: &Path, scaling: &str, video: bool, mute: bool, volume: u8, paused: bool, ticket: Option<ApplyTicket>) -> Result<(), String> {
    let _guard = state_lock();
    if ticket.is_some_and(|ticket| !current_request(output, ticket)) { return Ok(()); }
    install_plugin()?;
    let mut state = load_state();
    if !state["outputs"].is_object() { state["outputs"] = json!({}); }
    if output == "*" { state["outputs"] = json!({}); }
    state["outputs"][output] = json!({
        "path": path.to_string_lossy(), "scaling": scaling,
        "video": video, "mute": mute, "volume": volume.min(100), "paused": paused,
    });
    save_state(&state)
}

pub fn set_image(output: &str, path: &Path, scaling: &str) -> Result<(), String> {
    // The native image stays visible until the Aura extension presents its actor.
    if output == "*" || !plugin_enabled() || is_primary_output(output) {
        set_native_image(path, scaling)?;
    }
    set_entry(output, path, scaling, false, true, 0, false, None)
}

pub fn set_video(output: &str, path: &Path, scaling: &str, mute: bool, volume: u8) -> Result<(), String> {
    if output == "*" || !plugin_enabled() || is_primary_output(output) {
        if let Some(poster) = crate::scanner::thumbs::poster_for_media(path) {
            set_native_image(&poster, scaling)?;
        }
    }
    set_entry(output, path, scaling, true, mute, volume, false, None)
}

pub fn apply(output: &str, path: &Path, scaling: &str, video: bool, mute: bool, volume: u8, ticket: ApplyTicket) -> Result<(), String> {
    if !current_request(output, ticket) { return Ok(()); }
    if output == "*" || !plugin_enabled() || is_primary_output(output) {
        if video {
            if let Some(poster) = crate::scanner::thumbs::poster_for_media(path) {
                set_native_image(&poster, scaling)?;
            }
        } else {
            set_native_image(path, scaling)?;
        }
    }
    set_entry(output, path, scaling, video, mute, volume, false, Some(ticket))
}

fn is_primary_output(output: &str) -> bool {
    crate::engine::detect_outputs().iter()
        .any(|monitor| monitor.is_primary && monitor.name == output)
}

pub fn wait_ready(output: &str, path: &Path, ticket: ApplyTicket) -> Result<(), String> {
    let _ = refresh_runtime();
    if !plugin_enabled() {
        return Err(SESSION_RESTART_REQUIRED.into());
    }
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        if !current_request(output, ticket) { return Ok(()); }
        let _ = refresh_runtime();
        let status = runtime();
        if status["protocol"] == PROTOCOL && status["active"] == true {
            let entries: Vec<&Value> = if output == "*" {
                status["outputs"].as_object().map(|v| v.values().collect()).unwrap_or_default()
            } else { vec![&status["outputs"][output]] };
            if !entries.is_empty() && entries.iter().all(|entry| entry["ready"] == true &&
                (entry["path"].as_str() == path.to_str() || entry["kind"] == "depth")) { return Ok(()); }
            if let Some(error) = entries.iter().filter_map(|e| e["error"].as_str()).find(|e| !e.is_empty()) {
                return Err(error.into());
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("GNOME no confirmó el fondo. Revisa el estado de la extensión; si se actualizó, vuelve a iniciar sesión.".into())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let parent = path.parent().ok_or("Invalid config path")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    temp.write_all(bytes).map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

fn set_native_image(path: &Path, scaling: &str) -> Result<(), String> {
    let options = match scaling { "fill" => "zoom", "stretch" => "stretched", _ => "scaled" };
    let uri = file_uri(path);
    let variant = format!("'{}'", uri.replace('\\', "\\\\").replace('\'', "\\'"));
    let option_variant = format!("'{options}'");
    run(Command::new("gsettings").args(["set", BACKGROUND_SCHEMA, "picture-options", &option_variant]))?;
    run(Command::new("gsettings").args(["set", BACKGROUND_SCHEMA, "picture-uri", &variant]))?;
    run(Command::new("gsettings").args(["set", BACKGROUND_SCHEMA, "picture-uri-dark", &variant]))?;
    Ok(())
}

fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => uri.push(byte as char),
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri
}

fn update_all(mut edit: impl FnMut(&mut Value)) -> bool {
    let _guard = state_lock();
    let mut state = load_state();
    let Some(outputs) = state["outputs"].as_object_mut() else { return false; };
    for entry in outputs.values_mut() { edit(entry); }
    save_state(&state).is_ok()
}

pub fn set_mute(mute: bool) -> bool { update_all(|entry| entry["mute"] = json!(mute)) }
pub fn set_volume(volume: u8) -> bool { update_all(|entry| entry["volume"] = json!(volume.min(100))) }
pub fn set_scaling(output: &str, scaling: &str) -> bool {
    let _guard = state_lock();
    let mut state = load_state();
    if state["outputs"][output].is_null() { return false; }
    state["outputs"][output]["scaling"] = json!(scaling);
    save_state(&state).is_ok()
}
pub fn pause_state(output: &str) -> Option<bool> {
    let state = load_state();
    state["outputs"][output].get("paused")
        .or_else(|| state["outputs"]["*"].get("paused"))?.as_bool()
}
pub fn wallpaper_path(output: &str) -> Option<String> {
    let state = load_state();
    state["outputs"][output].get("path")
        .or_else(|| state["outputs"]["*"].get("path"))?
        .as_str().map(str::to_string)
}
pub fn wallpaper_scaling(output: &str) -> Option<String> {
    let state = load_state();
    state["outputs"][output].get("scaling")
        .or_else(|| state["outputs"]["*"].get("scaling"))?
        .as_str().map(str::to_string)
}
pub fn set_paused(output: &str, paused: bool) -> bool { set_pause(output, paused, true) }
pub fn reset_startup_pause(output: &str) -> bool { set_pause(output, false, false) }
fn set_pause(output: &str, paused: bool, override_layout: bool) -> bool {
    let _guard = state_lock();
    let mut state = load_state();
    if output == "*" {
        let Some(outputs) = state["outputs"].as_object_mut() else { return false; };
        for entry in outputs.values_mut() { entry["paused"] = json!(paused); }
    } else if state["outputs"][output].is_object() {
        state["outputs"][output]["paused"] = json!(paused);
    } else if state["outputs"]["*"].is_object() {
        // A monitor inherits the wildcard wallpaper but can pause independently.
        state["outputs"][output] = state["outputs"]["*"].clone();
        state["outputs"][output]["paused"] = json!(paused);
    } else { return false; }
    if !paused && override_layout {
        let serial = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        if output == "*" {
            if let Some(outputs) = state["outputs"].as_object_mut() {
                for entry in outputs.values_mut() { entry["resume_serial"] = json!(serial); }
            }
        } else { state["outputs"][output]["resume_serial"] = json!(serial); }
    }
    save_state(&state).is_ok()
}

pub fn set_effects(config: &str) -> Result<(), String> {
    enqueue("effects", variant_string(config))
}

pub fn pause() { let _ = update_all(|entry| entry["paused"] = json!(true)); }
pub fn play() { let _ = update_all(|entry| entry["paused"] = json!(false)); }

pub fn stop(output: Option<&str>) {
    let _guard = state_lock();
    let mut state = load_state();
    if let Some(outputs) = state["outputs"].as_object_mut() {
        if let Some(output) = output.filter(|output| *output != "*") {
            outputs.remove(output);
        } else {
            outputs.clear();
        }
        let _ = save_state(&state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_uri_encodes_non_ascii_and_spaces() {
        assert_eq!(file_uri(Path::new("/a/b ñ.png")), "file:///a/b%20%C3%B1.png");
    }

    #[test]
    fn requests_cancel_overlapping_outputs() {
        let left = begin_request("eDP-1");
        let right = begin_request("HDMI-1");
        assert!(current_request("eDP-1", left));
        assert!(current_request("HDMI-1", right));

        let all = begin_request("*");
        assert!(!current_request("eDP-1", left));
        assert!(!current_request("HDMI-1", right));
        assert!(current_request("*", all));

        let left_again = begin_request("eDP-1");
        assert!(!current_request("*", all));
        assert!(current_request("eDP-1", left_again));
    }

    fn approx(value: &Value, expected: f64) -> bool {
        value.as_f64().is_some_and(|actual| (actual - expected).abs() < 1e-6)
    }

    #[test]
    fn plugin_version_matches_metadata() {
        let metadata = include_str!("../../resources/gnome-wallpaper/metadata.json");
        assert!(metadata.contains(&format!("\"version\": {PLUGIN_VERSION}")));
    }

    #[test]
    fn lyrics_payload_defaults() {
        let payload = lyrics_payload(&crate::config::Config::default());
        assert_eq!(payload["enabled"], json!(false));
        assert!(approx(&payload["size"], 1.0));
        assert_eq!(payload["width_pct"], json!(78));
        assert!(approx(&payload["position"], 0.78));
        assert!(approx(&payload["position_x"], 0.5));
        assert_eq!(payload["offset_ms"], json!(0));
        assert_eq!(payload["auto_pause"], json!(true));
    }

    #[test]
    fn lyrics_payload_carries_enabled_values() {
        let config = crate::config::Config {
            lyrics_enabled: true,
            lyrics_size: 1.25,
            lyrics_width_pct: 64,
            lyrics_position: 0.42,
            lyrics_position_x: 0.31,
            lyrics_offset_ms: -350,
            lyrics_auto_pause: false,
            ..crate::config::Config::default()
        };
        let payload = lyrics_payload(&config);
        assert_eq!(payload["enabled"], json!(true));
        assert!(approx(&payload["size"], 1.25));
        assert_eq!(payload["width_pct"], json!(64));
        assert!(approx(&payload["position"], 0.42));
        assert!(approx(&payload["position_x"], 0.31));
        assert_eq!(payload["offset_ms"], json!(-350));
        assert_eq!(payload["auto_pause"], json!(false));
    }

    #[test]
    fn lyrics_payload_clamps_out_of_range_values() {
        let config = crate::config::Config {
            lyrics_size: 9.0,
            lyrics_width_pct: 250,
            lyrics_position: -1.0,
            lyrics_position_x: 5.0,
            lyrics_offset_ms: 12000,
            ..crate::config::Config::default()
        };
        let high = lyrics_payload(&config);
        assert!(approx(&high["size"], 1.8));
        assert_eq!(high["width_pct"], json!(100));
        assert!(approx(&high["position"], 0.1));
        assert!(approx(&high["position_x"], 0.9));
        assert_eq!(high["offset_ms"], json!(2000));

        let config = crate::config::Config {
            lyrics_size: 0.1,
            lyrics_width_pct: 5,
            lyrics_position: 4.0,
            lyrics_position_x: -2.0,
            lyrics_offset_ms: -9000,
            ..crate::config::Config::default()
        };
        let low = lyrics_payload(&config);
        assert!(approx(&low["size"], 0.6));
        assert_eq!(low["width_pct"], json!(40));
        assert!(approx(&low["position"], 0.9));
        assert!(approx(&low["position_x"], 0.1));
        assert_eq!(low["offset_ms"], json!(-2000));

        let non_finite = crate::config::Config {
            lyrics_size: f32::NAN,
            lyrics_position: f32::INFINITY,
            lyrics_position_x: f32::NAN,
            ..crate::config::Config::default()
        };
        let payload = lyrics_payload(&non_finite);
        assert!(approx(&payload["size"], 1.0));
        assert!(approx(&payload["position"], 0.78));
        assert!(approx(&payload["position_x"], 0.5));
    }
}
