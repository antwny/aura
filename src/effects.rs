//! Lifecycle manager for Aura's independent Wayland effects renderer.

use crate::config::Config;
use crate::engine::outputs::MonitorOutput;
use serde::Serialize;
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::OnceLock;
use std::time::Instant;
use wayland_client::{
    globals::{registry_queue_init, GlobalListContents},
    protocol::wl_registry,
    Connection, Dispatch, QueueHandle,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectsStatus {
    Disabled,
    Running,
    Failed(String),
}

#[derive(Default)]
pub struct EffectsManager {
    child: Option<Child>,
    started_at: Option<Instant>,
    config_path: Option<PathBuf>,
    last_config: Option<String>,
    last_error: Option<String>,
    desired_paused: Vec<u8>,
    last_sent_paused: Option<Vec<u8>>,
    control_stdin: Option<ChildStdin>,
    control_pipe_buf: usize,
    control_error: Option<String>,
    gnome_running: bool,
    palette_cache: std::collections::HashMap<(PathBuf, bool), (u64, ([u8; 3], [u8; 3], [u8; 3]))>,
}

#[derive(Serialize)]
struct EffectsConfig {
    outputs: Vec<EffectOutput>,
}

#[derive(Serialize)]
struct EffectOutput {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    paused: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parallax: Option<Parallax>,
    #[serde(skip_serializing_if = "Option::is_none")]
    spectrum: Option<Spectrum>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lyrics: Option<Lyrics>,
}

#[derive(Serialize)]
struct Parallax {
    image: String,
    depth: String,
    strength: f32,
    auto_pause: bool,
}

#[derive(Clone, Serialize)]
struct Lyrics {
    enabled: bool,
    auto_pause: bool,
    size: f32,
    width_pct: u32,
    position: f32,
    position_x: f32,
    offset_ms: i32,
}

#[derive(Serialize)]
struct Spectrum {
    bars: u32,
    height_pct: u32,
    color1: [u8; 3],
    color2: [u8; 3],
    halo: [u8; 3],
    alpha: f32,
    position: &'static str,
    style: &'static str,
    bar_width_pct: u32,
    glow: bool,
    idle_animation: bool,
    auto_pause: bool,
}

struct GlobalProbe;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for GlobalProbe {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _queue: &QueueHandle<Self>,
    ) {
    }
}

const LAYER_SHELL_INTERFACE: &str = "zwlr_layer_shell_v1";

fn has_layer_shell_interface<'a>(interfaces: impl IntoIterator<Item = &'a str>) -> bool {
    interfaces
        .into_iter()
        .any(|interface| interface == LAYER_SHELL_INTERFACE)
}

fn wayland_layer_shell_available() -> bool {
    static CACHE: OnceLock<bool> = OnceLock::new();
    *CACHE.get_or_init(|| {
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return false;
        }
        let Ok(connection) = Connection::connect_to_env() else {
            return false;
        };
        let Ok((globals, _queue)) = registry_queue_init::<GlobalProbe>(&connection) else {
            return false;
        };
        globals.contents().with_list(|list| {
            has_layer_shell_interface(list.iter().map(|global| global.interface.as_str()))
        })
    })
}

/// True when the running Wayland compositor advertises `zwlr_layer_shell_v1`.
/// The probe is cached for the lifetime of the process.
pub fn layer_shell_supported() -> bool {
    if std::env::var_os("AURA_EFFECTS_FORCE").is_some_and(|value| value != "0") {
        return true;
    }
    wayland_layer_shell_available()
}

/// Effects use layer-shell on compositors that advertise it and Aura's Shell
/// component on GNOME. X11 sessions cannot run either Wayland renderer.
pub fn renderer_supported() -> bool {
    if std::env::var_os("AURA_EFFECTS_FORCE").is_some_and(|value| value != "0") {
        return true;
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return false;
    }
    if crate::engine::DesktopEnvironment::detect() == crate::engine::DesktopEnvironment::Gnome {
        crate::engine::gnome::plugin_installed()
    } else {
        wayland_layer_shell_available()
    }
}

/// Whether the running session can display synced lyrics right now: the GNOME
/// Shell component must be ready, or the Wayland compositor must advertise
/// `zwlr_layer_shell_v1` for the layer surface renderer.
pub fn lyrics_backend_ready() -> bool {
    if crate::engine::DesktopEnvironment::detect() == crate::engine::DesktopEnvironment::Gnome {
        crate::engine::gnome::lyrics_component_ready()
    } else {
        layer_shell_supported()
    }
}

/// Layer-shell lyrics and static Depth Parallax both own the bottom layer on
/// a display, so parallax takes precedence on images while videos keep lyrics.
fn output_lyrics(layer_lyrics: Option<&Lyrics>, has_parallax: bool) -> Option<Lyrics> {
    if has_parallax {
        None
    } else {
        layer_lyrics.cloned()
    }
}

fn lyrics_payload(config: &Config) -> Lyrics {
    Lyrics {
        enabled: true,
        auto_pause: config.lyrics_auto_pause,
        size: crate::config::clamp_lyrics_size(config.lyrics_size),
        width_pct: crate::config::clamp_lyrics_width(config.lyrics_width_pct),
        position: crate::config::clamp_lyrics_position(config.lyrics_position),
        position_x: crate::config::clamp_lyrics_position_x(config.lyrics_position_x),
        offset_ms: crate::config::clamp_lyrics_offset(config.lyrics_offset_ms),
    }
}

/// Niri stacks layer-shell surfaces of the same layer by creation order, and
/// mpvpaper recreates its surface on every apply. Only there must the effects
/// surfaces be recreated afterwards. Everywhere else the renderer stays alive
/// so cava and the GPU device are not restarted at wallpaper-apply time.
pub fn restart_after_wallpaper_apply() -> bool {
    matches!(
        crate::engine::DesktopEnvironment::detect(),
        crate::engine::DesktopEnvironment::Niri
    )
}

impl EffectsManager {
    /// Returns a wallpaper-derived spectrum palette. The cache key includes the
    /// wallpaper timestamp so replacing a file with the same name refreshes it.
    /// `top` selects which screen edge the palette should match.
    fn auto_palette(&mut self, wallpaper: &Path, top: bool) -> ([u8; 3], [u8; 3], [u8; 3]) {
        let key = (wallpaper.to_path_buf(), top);
        let stamp_source = if is_static_image(wallpaper) {
            wallpaper.to_path_buf()
        } else {
            crate::scanner::thumbs::thumb_path_for_video(wallpaper)
        };
        let stamp = std::fs::metadata(stamp_source)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs())
            .unwrap_or(0);

        if let Some((cached_stamp, palette)) = self.palette_cache.get(&key) {
            if *cached_stamp == stamp {
                return *palette;
            }
        }

        let palette = sample_palette(wallpaper, top).unwrap_or(FALLBACK_PALETTE);
        if self.palette_cache.len() >= 64 {
            self.palette_cache.clear();
        }
        self.palette_cache.insert(key, (stamp, palette));
        palette
    }

    /// Keeps the renderer alive while any effect is enabled. Effects are
    /// deliberately independent from video pause state: a paused wallpaper
    /// should not hide the spectrum, and a static wallpaper has no player to
    /// pause at all.
    pub fn sync(
        &mut self,
        config: &Config,
        outputs: &[MonitorOutput],
        paused_outputs: &HashSet<String>,
        paused_lyrics: &HashSet<String>,
    ) -> Result<(), String> {
        let gnome = crate::engine::DesktopEnvironment::detect()
            == crate::engine::DesktopEnvironment::Gnome;
        let layer_lyrics = config.lyrics_enabled && !gnome;
        if !config.parallax_enabled && !config.spectrum_enabled && !layer_lyrics {
            self.stop();
            return Ok(());
        }
        if !renderer_supported() {
            self.stop();
            return Ok(());
        }

        let lyrics_config = layer_lyrics.then(|| lyrics_payload(config));
        let mut effect_outputs = Vec::new();
        for output in outputs.iter().filter(|output| output.name != "*") {
            let path = config.wallpaper_for(&output.name);
            let image_path = path.map(Path::new);
            let parallax = if config.parallax_enabled {
                image_path
                    .filter(|image_path| is_static_image(image_path))
                    .and_then(|image_path| {
                        let depth = crate::depth::depth_map_path(image_path);
                        crate::depth::depth_map_is_valid(&depth).then(|| Parallax {
                            image: path.unwrap_or_default().to_string(),
                            depth: depth.to_string_lossy().into_owned(),
                            strength: config.parallax_strength.clamp(0.1, 1.0),
                            auto_pause: config.parallax_auto_pause,
                        })
                    })
            } else {
                None
            };
            let spectrum = config.spectrum_enabled.then(|| {
                let (color1, color2, halo) = match config.spectrum_color_mode {
                    crate::config::SpectrumColorMode::Manual => {
                        let color1 = crate::config::parse_hex_color(&config.spectrum_color1)
                            .unwrap_or([120, 190, 255]);
                        let color2 = crate::config::parse_hex_color(&config.spectrum_color2)
                            .unwrap_or([196, 120, 255]);
                        (color1, color2, halo_for_colors(color1, color2))
                    }
                    crate::config::SpectrumColorMode::Auto => image_path
                        .map(|path| {
                            self.auto_palette(
                                path,
                                config.spectrum_position == crate::config::SpectrumPosition::Top,
                            )
                        })
                        .unwrap_or(FALLBACK_PALETTE),
                    crate::config::SpectrumColorMode::Desktop => {
                        let accent: cosmic::iced::Color =
                            cosmic::theme::active().cosmic().accent.base.into();
                        let color1 = [
                            (accent.r * 255.0).round() as u8,
                            (accent.g * 255.0).round() as u8,
                            (accent.b * 255.0).round() as u8,
                        ];
                        let color2 = [
                            color1[0].saturating_add(35),
                            color1[1].saturating_add(35),
                            color1[2].saturating_add(35),
                        ];
                        (color1, color2, halo_for_colors(color1, color2))
                    }
                };
                Spectrum {
                    // CAVA's stereo output requires an even number of bars.
                    bars: config.spectrum_bars.clamp(8, 64) & !1,
                    height_pct: config.spectrum_height_pct.clamp(4, 60),
                    color1,
                    color2,
                    halo,
                    alpha: config.spectrum_alpha.clamp(0.1, 1.0),
                    position: match config.spectrum_position {
                        crate::config::SpectrumPosition::Bottom => "bottom",
                        crate::config::SpectrumPosition::Top => "top",
                    },
                    style: match config.spectrum_style {
                        crate::config::SpectrumStyle::Bars => "bars",
                        crate::config::SpectrumStyle::Wave => "wave",
                        crate::config::SpectrumStyle::Dots => "dots",
                        crate::config::SpectrumStyle::Mirror => "mirror",
                    },
                    bar_width_pct: config.spectrum_bar_width_pct.clamp(10, 100),
                    glow: config.spectrum_glow,
                    idle_animation: config.spectrum_idle_animation,
                    auto_pause: config.spectrum_auto_pause,
                }
            });
            let lyrics = output_lyrics(lyrics_config.as_ref(), parallax.is_some());
            if parallax.is_some() || spectrum.is_some() || lyrics.is_some() {
                effect_outputs.push(EffectOutput {
                    name: output.name.clone(),
                    paused: gnome.then(|| paused_outputs.contains(&output.name)),
                    parallax,
                    spectrum,
                    lyrics,
                });
            }
        }

        if effect_outputs.is_empty() {
            // Nothing can be drawn yet (for example the depth map is still
            // being generated). Keep the manager idle instead of leaving a
            // stale renderer behind.
            self.stop();
            return Ok(());
        }

        self.desired_paused = paused_snapshot(paused_outputs, paused_lyrics)?;
        let config_text = serde_json::to_string(&EffectsConfig {
            outputs: effect_outputs,
        })
        .map_err(|error| error.to_string())?;

        if gnome {
            if self.last_config.as_deref() != Some(config_text.as_str()) {
                crate::engine::gnome::set_effects(&config_text)?;
            }
            self.gnome_running = true;
            self.last_config = Some(config_text);
            return Ok(());
        }

        if self.last_config.as_deref() == Some(config_text.as_str()) {
            if self.child_is_running() {
                return self.flush_control();
            }
            return self.start_child();
        }

        self.stop_renderer();
        let config_path =
            std::env::temp_dir().join(format!("aura-effects-{}.json", std::process::id()));
        std::fs::write(&config_path, &config_text).map_err(|error| error.to_string())?;
        self.config_path = Some(config_path);
        self.last_config = Some(config_text);
        self.start_child()
    }

    /// Recreates the layer-shell surfaces after a wallpaper is applied so they
    /// are created after `mpvpaper` and stay on top within the same layer.
    pub fn restart(&mut self) {
        if self.gnome_running {
            let _ = crate::engine::gnome::set_effects("{\"outputs\":[]}");
            self.last_config = None;
            return;
        }
        if self.config_path.is_none() {
            return;
        }
        self.stop_renderer();
        if let Err(error) = self.start_child() {
            eprintln!("[Aura] Could not restart wallpaper effects: {error}");
        }
    }

    /// The config sync may already have recreated the renderer after a
    /// wallpaper apply. Avoid the second Niri restack restart in that case.
    pub fn restart_after_apply_if_stale(&mut self, minimum_age: std::time::Duration) {
        if self
            .started_at
            .is_some_and(|started| started.elapsed() < minimum_age)
            && self.child_is_running()
        {
            return;
        }
        self.restart();
    }

    pub fn status(&mut self) -> EffectsStatus {
        if self.gnome_running {
            if let Some(error) = crate::engine::gnome::bridge_error() { return EffectsStatus::Failed(error); }
            let runtime = crate::engine::gnome::runtime();
            if runtime["active"] != true { return EffectsStatus::Failed("GNOME: esperando al componente de Shell".into()); }
            if let Some(error) = runtime["outputs"].as_object().into_iter().flat_map(|v| v.values())
                .filter_map(|v| v["error"].as_str()).find(|s| !s.is_empty()) {
                return EffectsStatus::Failed(error.into());
            }
            return if runtime["outputs"].as_object().is_some_and(|values| !values.is_empty() && values.values().all(|v| v["ready"] == true)) {
                EffectsStatus::Running
            } else { EffectsStatus::Disabled };
        }
        if self.child_is_running() {
            return match &self.control_error {
                Some(error) => EffectsStatus::Failed(error.clone()),
                None => EffectsStatus::Running,
            };
        }
        match &self.last_error {
            Some(error) => EffectsStatus::Failed(error.clone()),
            None => EffectsStatus::Disabled,
        }
    }

    pub fn stop(&mut self) {
        if self.gnome_running {
            let _ = crate::engine::gnome::set_effects("{\"outputs\":[]}");
            self.gnome_running = false;
        }
        self.stop_renderer();
        if let Some(path) = self.config_path.take() {
            let _ = std::fs::remove_file(path);
        }
        self.last_config = None;
        self.last_error = None;
        self.desired_paused.clear();
    }

    fn reset_control(&mut self) {
        self.control_stdin = None;
        self.last_sent_paused = None;
        self.control_pipe_buf = 0;
        self.control_error = None;
    }

    fn stop_renderer(&mut self) {
        self.started_at = None;
        self.reset_control();
        if let Some(mut child) = self.child.take() {
            if matches!(child.try_wait(), Ok(None)) {
                terminate_renderer(&mut child);
            }
            let _ = child.wait();
        }
    }

    fn child_is_running(&mut self) -> bool {
        let Some(child) = self.child.as_mut() else {
            return false;
        };
        match child.try_wait() {
            Ok(None) => true,
            Ok(Some(status)) => {
                self.child = None;
                self.reset_control();
                self.last_error = Some(format!(
                    "El renderizador terminó inesperadamente ({status}); revisa {}",
                    log_path().display()
                ));
                false
            }
            Err(error) => {
                self.child = None;
                self.reset_control();
                self.last_error = Some(format!("No se pudo consultar el renderizador: {error}"));
                false
            }
        }
    }

    fn fail_control(&mut self, error: io::Error) -> String {
        let message = format!("No se pudo controlar el paralaje: {error}");
        self.control_stdin = None;
        self.last_sent_paused = None;
        self.control_error = Some(message.clone());
        message
    }

    fn flush_control(&mut self) -> Result<(), String> {
        if let Some(error) = &self.control_error {
            return Err(error.clone());
        }
        if self.last_sent_paused.as_ref() == Some(&self.desired_paused) {
            return Ok(());
        }
        let result = match self.control_stdin.as_mut() {
            Some(stdin) => write_control(stdin, &self.desired_paused, self.control_pipe_buf),
            None => Err(io::Error::other("Control stdin unavailable")),
        };
        match result {
            Ok(true) => {
                self.last_sent_paused = Some(self.desired_paused.clone());
                Ok(())
            }
            Ok(false) => Ok(()),
            Err(error) => Err(self.fail_control(error)),
        }
    }

    fn start_child(&mut self) -> Result<(), String> {
        let config_path = self
            .config_path
            .as_ref()
            .ok_or_else(|| "Missing effects configuration".to_string())?;
        let helper = helper_path();
        let mut command = Command::new(&helper);
        command
            .arg("--config")
            .arg(config_path)
            .arg("--parent-pid")
            .arg(std::process::id().to_string())
            .arg("--control-stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::null());
        // Own process group: `cava` inherits it, so terminating the renderer
        // also reaps the audio visualizer instead of leaving it sampling.
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            unsafe {
                command.pre_exec(|| {
                    libc::setpgid(0, 0);
                    Ok(())
                });
            }
        }

        let log = logs_dir().and_then(|dir| {
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("aura-effects.log"))
                .ok()
        });
        command.stderr(match log {
            Some(file) => Stdio::from(file),
            None => Stdio::null(),
        });

        match command.spawn() {
            Ok(mut child) => {
                self.reset_control();
                let stdin = child.stdin.take();
                self.child = Some(child);
                self.started_at = Some(Instant::now());
                self.last_error = None;
                let setup = (|| {
                    let stdin = stdin.ok_or_else(|| io::Error::other("Missing control stdin"))?;
                    let fd = stdin.as_raw_fd();
                    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
                    if flags < 0
                        || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0
                    {
                        return Err(io::Error::last_os_error());
                    }
                    let pipe_buf = unsafe { libc::fpathconf(fd, libc::_PC_PIPE_BUF) };
                    if pipe_buf <= 0 {
                        return Err(io::Error::other("Cannot determine control PIPE_BUF"));
                    }
                    Ok((stdin, pipe_buf as usize))
                })();
                match setup {
                    Ok((stdin, pipe_buf)) => {
                        self.control_stdin = Some(stdin);
                        self.control_pipe_buf = pipe_buf;
                        self.flush_control()
                    }
                    Err(error) => Err(self.fail_control(error)),
                }
            }
            Err(error) => {
                let message = format!(
                    "No se pudo iniciar el renderizador de efectos: {error} ({})",
                    helper.display()
                );
                self.last_error = Some(message.clone());
                Err(message)
            }
        }
    }
}

fn paused_snapshot(
    outputs: &HashSet<String>,
    lyrics_outputs: &HashSet<String>,
) -> Result<Vec<u8>, String> {
    for names in [outputs, lyrics_outputs] {
        if names.len() > 64
            || names
                .iter()
                .any(|name| name.is_empty() || name.len() > 256)
        {
            return Err(
                "Invalid paused outputs: maximum 64 nonempty names of 256 bytes".into(),
            );
        }
    }
    let mut names: Vec<&str> = outputs.iter().map(String::as_str).collect();
    names.sort_unstable();
    let mut lyric_names: Vec<&str> = lyrics_outputs.iter().map(String::as_str).collect();
    lyric_names.sort_unstable();
    let mut message = serde_json::to_vec(&serde_json::json!({
        "paused_outputs": names,
        "paused_lyrics": lyric_names,
    }))
    .map_err(|error| error.to_string())?;
    message.push(b'\n');
    if message.len() >= 4096 {
        return Err("Paused outputs control snapshot must be smaller than 4096 bytes".into());
    }
    Ok(message)
}

fn write_control(writer: &mut impl Write, message: &[u8], pipe_buf: usize) -> io::Result<bool> {
    if message.is_empty() || message.len() >= pipe_buf {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Control snapshot exceeds PIPE_BUF",
        ));
    }
    // One atomic pipe write; EAGAIN keeps only the latest desired snapshot.
    match writer.write(message) {
        Ok(written) if written == message.len() => Ok(true),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::WriteZero,
            "Incomplete atomic control write",
        )),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

impl Drop for EffectsManager {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Sends SIGTERM to the renderer's process group so it can also stop cava,
/// then force-kills it if it does not exit promptly.
fn terminate_renderer(child: &mut Child) {
    #[cfg(unix)]
    {
        let pid = child.id() as i32;
        // The renderer was spawned with its own process group (pgid == pid).
        if unsafe { libc::kill(-pid, libc::SIGTERM) } != 0 {
            let _ = child.kill();
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while std::time::Instant::now() < deadline {
            match child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
                Err(_) => break,
            }
        }
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    let _ = child.kill();
}

fn logs_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?
        .join("aura")
        .join("logs");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir)
}

pub fn log_path() -> PathBuf {
    logs_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("aura-effects.log")
}

/// Locates `cava` the same way the renderer does: PATH first (so distro,
/// Flatpak and user installs win), then common prefixes used by GNOME, KDE and
/// minimal Wayland sessions that do not export `~/.local/bin`.
pub fn cava_binary() -> Option<PathBuf> {
    if let Some(bundled) = crate::appimage::bundled_helper("cava") {
        return Some(bundled);
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join("cava");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let mut candidates = vec![
        PathBuf::from("/usr/bin/cava"),
        PathBuf::from("/usr/local/bin/cava"),
        PathBuf::from("/app/bin/cava"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join(".local/bin/cava"));
    }
    candidates.into_iter().find(|candidate| candidate.is_file())
}

/// True when a `cava` executable is reachable. Without it the renderer still
/// runs, but the spectrum stays on its idle animation.
pub fn cava_available() -> bool {
    cava_binary().is_some()
}

fn helper_path() -> PathBuf {
    if let Ok(executable) = std::env::current_exe() {
        if let Some(sibling) = executable
            .parent()
            .map(|parent| parent.join("aura-effects"))
        {
            if sibling.is_file() {
                return sibling;
            }
        }
    }
    PathBuf::from("aura-effects")
}

fn is_static_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            crate::scanner::IMAGE_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
        })
        .unwrap_or(false)
}

const FALLBACK_PALETTE: ([u8; 3], [u8; 3], [u8; 3]) =
    ([120, 190, 255], [196, 120, 255], [255, 255, 255]);

/// Derives two bright, saturated bar colors from the wallpaper while forcing
/// enough contrast against the area the strip actually covers. The halo color
/// is chosen opposite to the bars so they keep a visible edge on any backdrop.
pub(crate) fn palette_for_background(background: [u8; 3]) -> ([u8; 3], [u8; 3], [u8; 3]) {
    let (hue, saturation, _) = rgb_to_hsl(background);
    let luma = relative_luminance(background);
    let dark_background = luma < 0.38;
    let saturation = saturation.max(0.72);

    let start_lightness = if dark_background { 0.80 } else { 0.30 };
    let lifted = lift_contrast(
        hsl_to_rgb(hue, saturation, start_lightness),
        background,
        3.0,
        dark_background,
    );
    let color1 = if contrast_ratio(lifted, background) >= 3.0 {
        lifted
    } else {
        let flipped = lift_contrast(
            hsl_to_rgb(
                (hue + 180.0) % 360.0,
                saturation.max(0.80),
                if dark_background { 0.88 } else { 0.22 },
            ),
            background,
            3.0,
            dark_background,
        );
        if contrast_ratio(flipped, background) > contrast_ratio(lifted, background) {
            flipped
        } else {
            lifted
        }
    };

    let (color1_hue, color1_saturation, _) = rgb_to_hsl(color1);
    let color2 = lift_contrast(
        hsl_to_rgb(
            (color1_hue + 38.0) % 360.0,
            (color1_saturation + 0.08).min(0.95),
            if dark_background { 0.58 } else { 0.46 },
        ),
        background,
        2.4,
        dark_background,
    );

    let halo = halo_for_colors(color1, color2);
    (color1, color2, halo)
}

/// Moves HSL lightness away from the background luminance until the color
/// reaches `min_ratio` contrast. Some saturated hues (deep blue, violet) have
/// surprisingly low luminance, so a fixed lightness target is not enough.
fn lift_contrast(
    color: [u8; 3],
    background: [u8; 3],
    min_ratio: f32,
    dark_background: bool,
) -> [u8; 3] {
    let (hue, saturation, mut lightness) = rgb_to_hsl(color);
    let mut candidate = color;
    for _ in 0..32 {
        if contrast_ratio(candidate, background) >= min_ratio {
            break;
        }
        lightness = if dark_background {
            lightness + 0.03
        } else {
            lightness - 0.03
        };
        if !(0.0..=1.0).contains(&lightness) {
            break;
        }
        candidate = hsl_to_rgb(hue, saturation, lightness);
    }
    candidate
}

fn halo_for_colors(color1: [u8; 3], color2: [u8; 3]) -> [u8; 3] {
    let luma = (relative_luminance(color1) + relative_luminance(color2)) * 0.5;
    if luma > 0.45 {
        [6, 6, 10]
    } else {
        [255, 255, 255]
    }
}

fn sample_palette(wallpaper: &Path, top: bool) -> Option<([u8; 3], [u8; 3], [u8; 3])> {
    use image::GenericImageView;
    let source = if is_static_image(wallpaper) {
        wallpaper.to_path_buf()
    } else {
        let thumbnail = crate::scanner::thumbs::thumb_path_for_video(wallpaper);
        if !thumbnail.is_file() {
            return None;
        }
        thumbnail
    };

    let image = image::open(&source).ok()?.thumbnail(64, 36);
    let (width, height) = (image.width().max(1), image.height().max(1));
    let (start_row, end_row) = if top {
        (0, ((height as f32) * 0.45) as u32)
    } else {
        (((height as f32) * 0.55) as u32, height)
    };
    let mut sum = [0u64; 3];
    let mut count = 0u64;
    for y in start_row..end_row {
        for x in 0..width {
            let pixel = image.get_pixel(x, y);
            sum[0] += pixel[0] as u64;
            sum[1] += pixel[1] as u64;
            sum[2] += pixel[2] as u64;
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }
    let background = [
        (sum[0] / count) as u8,
        (sum[1] / count) as u8,
        (sum[2] / count) as u8,
    ];
    Some(palette_for_background(background))
}

fn rgb_to_hsl([red, green, blue]: [u8; 3]) -> (f32, f32, f32) {
    let r = red as f32 / 255.0;
    let g = green as f32 / 255.0;
    let b = blue as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) * 0.5;
    let delta = max - min;
    if delta <= f32::EPSILON {
        return (0.0, 0.0, lightness);
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    let hue = if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    (hue.rem_euclid(360.0), saturation, lightness)
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> [u8; 3] {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let hue = hue.rem_euclid(360.0) / 60.0;
    let x = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
    let (r, g, b) = match hue as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = lightness - chroma * 0.5;
    let channel = |value: f32| ((value + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    [channel(r), channel(g), channel(b)]
}

fn channel_luminance(value: u8) -> f32 {
    let channel = value as f32 / 255.0;
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance([red, green, blue]: [u8; 3]) -> f32 {
    0.2126 * channel_luminance(red)
        + 0.7152 * channel_luminance(green)
        + 0.0722 * channel_luminance(blue)
}

fn contrast_ratio(foreground: [u8; 3], background: [u8; 3]) -> f32 {
    let a = relative_luminance(foreground) + 0.05;
    let b = relative_luminance(background) + 0.05;
    a.max(b) / a.min(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_palette_stays_visible_on_any_background() {
        let backgrounds = [
            [8, 10, 16],
            [36, 32, 48],
            [90, 92, 96],
            [220, 226, 240],
            [246, 240, 228],
            [24, 70, 130],
            [210, 160, 40],
            [150, 30, 40],
        ];
        for background in backgrounds {
            let (color1, color2, halo) = palette_for_background(background);
            assert!(
                contrast_ratio(color1, background) >= 3.0,
                "base color {color1:?} too weak over {background:?}"
            );
            assert!(
                contrast_ratio(color2, background) >= 2.4,
                "tip color {color2:?} too weak over {background:?}"
            );

            let bars_luma = (relative_luminance(color1) + relative_luminance(color2)) * 0.5;
            let expected_halo = if bars_luma > 0.45 {
                [6, 6, 10]
            } else {
                [255, 255, 255]
            };
            assert_eq!(halo, expected_halo);
        }
    }

    #[test]
    fn layer_shell_detection_checks_protocol_name() {
        assert!(has_layer_shell_interface([
            "wl_compositor",
            "zwlr_layer_shell_v1",
            "xdg_wm_base"
        ]));
        assert!(!has_layer_shell_interface([
            "wl_compositor",
            "xdg_wm_base",
            "cosmic_toplevel_manager_v1"
        ]));
        assert!(!has_layer_shell_interface(Vec::<&str>::new()));
    }

    #[test]
    fn lyrics_payload_clamps_config_and_keeps_enabled_flag() {
        let mut config = Config::default();
        config.lyrics_enabled = true;
        config.lyrics_auto_pause = false;
        config.lyrics_size = 9.0;
        config.lyrics_width_pct = 5;
        config.lyrics_position = -1.0;
        config.lyrics_position_x = 5.0;
        config.lyrics_offset_ms = 9000;
        let payload = lyrics_payload(&config);
        assert!(payload.enabled);
        assert!(!payload.auto_pause);
        assert_eq!(payload.size, 1.8);
        assert_eq!(payload.width_pct, 40);
        assert_eq!(payload.position, 0.1);
        assert_eq!(payload.position_x, 0.9);
        assert_eq!(payload.offset_ms, 2000);
        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains("\"enabled\":true"));
        assert!(json.contains("\"width_pct\":40"));
    }

    #[test]
    fn layer_lyrics_yield_to_static_parallax_but_stay_on_video_outputs() {
        let mut config = Config::default();
        config.lyrics_enabled = true;
        let lyrics = lyrics_payload(&config);
        assert!(output_lyrics(Some(&lyrics), false).is_some());
        assert!(output_lyrics(Some(&lyrics), true).is_none());
        assert!(output_lyrics(None, false).is_none());
    }

    #[test]
    fn paused_snapshot_keeps_lyrics_and_other_effects_separate() {
        let effects = HashSet::from(["DP-1".to_string()]);
        let lyrics = HashSet::from(["HDMI-A-1".to_string()]);
        let message = paused_snapshot(&effects, &lyrics).unwrap();
        assert_eq!(
            message,
            b"{\"paused_outputs\":[\"DP-1\"],\"paused_lyrics\":[\"HDMI-A-1\"]}\n"
        );
        let empty = paused_snapshot(&effects, &HashSet::new()).unwrap();
        assert_eq!(
            empty,
            b"{\"paused_outputs\":[\"DP-1\"],\"paused_lyrics\":[]}\n"
        );
        assert!(paused_snapshot(&HashSet::from([String::new()]), &HashSet::new()).is_err());
        assert!(paused_snapshot(&HashSet::new(), &HashSet::from([String::new()])).is_err());
    }

    #[test]
    fn hsl_roundtrip_preserves_primary_colors() {
        for rgb in [[255u8, 0, 0], [0, 255, 0], [0, 0, 255]] {
            let (hue, saturation, lightness) = rgb_to_hsl(rgb);
            assert!(saturation > 0.99 && (lightness - 0.5).abs() < 0.01);
            assert_eq!(hsl_to_rgb(hue, saturation, lightness), rgb);
        }
    }
}
