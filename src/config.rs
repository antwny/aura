use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Auto,
    Dark,
    Light,
    Manual,
}

impl Default for ThemeMode {
    fn default() -> Self {
        ThemeMode::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitcherStyle {
    Classic,
    Cinematic,
    Honeycomb,
}

impl Default for SwitcherStyle {
    fn default() -> Self {
        SwitcherStyle::Honeycomb
    }
}

fn default_auto_dark() -> bool {
    true
}

/// Wallpaper backend preference. `Auto` keeps the historical platform
/// detection, while the explicit variants let users override a misdetected
/// session without touching environment variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BackendPreference {
    #[default]
    Auto,
    Mpvpaper,
    Gnome,
    Kde,
    Static,
}

impl BackendPreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Mpvpaper => "mpvpaper",
            Self::Gnome => "gnome",
            Self::Kde => "kde",
            Self::Static => "static",
        }
    }
}

/// How much of a monitor has to be covered before the wallpaper pauses
/// automatically. On COSMIC and Niri, Aura's occlusion watcher owns the pause
/// state (mpvpaper's `-p` is not passed on Niri). Other wlroots compositors
/// still rely on `mpvpaper -p` / `--auto-mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AutoPauseMode {
    /// Only pause when the whole output is covered.
    Full,
    /// Pause for maximized/fullscreen windows. COSMIC reports the real
    /// toplevel state; compositors that do not are matched by coverage.
    Maximized,
    /// Pause when windows cover at least a quarter of the output. Default:
    /// covers tiled windows on COSMIC without reacting to small dialogs.
    #[default]
    Partial,
    /// Pause when any window is visible on the output.
    AnyWindow,
}

impl AutoPauseMode {
    /// Whether a monitor with this covered fraction should pause. `coverage`
    /// is clamped to `0.0..=1.0`.
    pub fn should_pause(self, coverage: f32) -> bool {
        let coverage = coverage.clamp(0.0, 1.0);
        match self {
            Self::Full => coverage >= 0.95,
            // Coverage fallback for compositors without toplevel state. COSMIC
            // keeps the panel and tiling gaps visible when a window is
            // maximized, so maximized windows normally cover ~90–95% there;
            // COSMIC itself now pauses from the reported state instead.
            Self::Maximized => coverage >= 0.90,
            Self::Partial => coverage >= 0.25,
            Self::AnyWindow => coverage > 0.01,
        }
    }

    /// mpvpaper 1.9+ `--auto-mode` value used on compositors without the
    /// COSMIC toplevel protocol. `None` means plain `-p` (fullscreen only).
    pub fn mpvpaper_auto_mode(self) -> Option<&'static str> {
        match self {
            Self::Full => None,
            Self::Maximized | Self::Partial => Some("MAX"),
            Self::AnyWindow => Some("ACTIVE"),
        }
    }
}

/// How the spectrum is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpectrumStyle {
    #[default]
    Bars,
    Wave,
    Dots,
    Mirror,
}

/// How synced lyrics are drawn over the wallpaper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LyricsStyle {
    #[default]
    Classic,
    Messages,
}

impl LyricsStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Messages => "messages",
        }
    }
}

/// Where the spectrum strip is anchored on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpectrumPosition {
    #[default]
    Bottom,
    Top,
}

/// How the spectrum picks its colors: derived from the active wallpaper or
/// taken verbatim from the two manual color fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpectrumColorMode {
    #[default]
    Auto,
    Manual,
    Desktop,
}

/// Parses `#RRGGBB` or `RRGGBB` into an RGB triple.
pub fn parse_hex_color(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ])
}

/// Optional second axis for playlist rotation. Kept separate from the
/// favorites switch so existing configurations keep their exact behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RotationMediaFilter {
    #[default]
    All,
    Live,
    Static,
}

impl RotationMediaFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Live => "live",
            Self::Static => "static",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub version: Option<String>,
    pub current: Option<String>,
    pub wallpapers: HashMap<String, String>,
    pub dirs: Vec<String>,
    pub custom_videos: Vec<String>,
    /// Paths the user asked Aura to stop showing in the library without
    /// deleting the file from disk.
    #[serde(default)]
    pub hidden: Vec<String>,
    /// Import timestamps (unix seconds) for media added manually. The library
    /// "newest/oldest" sort uses them instead of the file's mtime.
    #[serde(default)]
    pub added_at: HashMap<String, u64>,
    pub output: String,
    pub scaling: HashMap<String, String>,
    pub auto_theme: bool,
    #[serde(default = "default_auto_dark")]
    pub auto_dark: bool,
    #[serde(default)]
    pub theme_mode: ThemeMode,
    pub rotation: bool,
    pub interval: u64, // In minutes
    pub order: String, // "random" | "sequential"
    pub seq_index: usize,
    pub mute: bool,
    #[serde(default)]
    pub mute_when_media_playing: bool,
    #[serde(default = "default_volume")]
    pub volume: u8,
    pub hwdec: String, // "auto-safe" | "vaapi" | "nvdec" | "no"
    #[serde(default = "default_gpu_preference")]
    pub gpu_preference: String, // "auto" | "discrete" | "integrated" | render node
    pub smart_pause: bool,
    #[serde(default = "default_auto_pause")]
    pub auto_pause: bool,
    #[serde(default)]
    pub auto_pause_mode: AutoPauseMode,
    #[serde(default)]
    pub pause_on_battery: bool,
    pub keep_running_on_close: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default = "default_library_sort")]
    pub library_sort: String,
    #[serde(default)]
    pub rotation_only_favorites: bool,
    /// When true (and 2+ monitors), rotation and "Next" give every monitor its own image.
    #[serde(default)]
    pub rotation_per_monitor: bool,
    #[serde(default)]
    pub rotation_media_filter: RotationMediaFilter,
    #[serde(default)]
    pub backend: BackendPreference,
    #[serde(default = "default_tray_click_action")]
    pub tray_click_action: String,
    #[serde(default)]
    pub switcher_only_favorites: bool,
    #[serde(default = "default_switcher_position")]
    pub switcher_position: String,
    #[serde(default)]
    pub switcher_style: SwitcherStyle,
    #[serde(default = "default_window_width")]
    pub window_width: f32,
    #[serde(default = "default_window_height")]
    pub window_height: f32,
    #[serde(default)]
    pub window_x: Option<f32>,
    #[serde(default)]
    pub window_y: Option<f32>,
    #[serde(default = "default_true")]
    pub dms_underlay_sync: bool,
    /// User-preferred monitor order. The compositor layout still decides the
    /// canvas positions; this order drives the list and keyboard navigation.
    #[serde(default)]
    pub monitor_order: Vec<String>,
    #[serde(default)]
    pub parallax_enabled: bool,
    #[serde(default = "default_parallax_strength")]
    pub parallax_strength: f32,
    #[serde(default = "default_true")]
    pub parallax_auto_pause: bool,
    #[serde(default)]
    pub spectrum_enabled: bool,
    #[serde(default = "default_spectrum_bars")]
    pub spectrum_bars: u32,
    #[serde(default = "default_spectrum_height")]
    pub spectrum_height_pct: u32,
    #[serde(default = "default_spectrum_alpha")]
    pub spectrum_alpha: f32,
    #[serde(default)]
    pub spectrum_color_mode: SpectrumColorMode,
    #[serde(default = "default_spectrum_color1")]
    pub spectrum_color1: String,
    #[serde(default = "default_spectrum_color2")]
    pub spectrum_color2: String,
    #[serde(default)]
    pub spectrum_position: SpectrumPosition,
    #[serde(default)]
    pub spectrum_style: SpectrumStyle,
    #[serde(default = "default_spectrum_bar_width")]
    pub spectrum_bar_width_pct: u32,
    #[serde(default = "default_true")]
    pub spectrum_glow: bool,
    #[serde(default = "default_true")]
    pub spectrum_auto_pause: bool,
    #[serde(default)]
    pub spectrum_idle_animation: bool,
    /// Synced lyrics overlay drawn by the GNOME renderer (MPRIS + LRCLIB).
    #[serde(default)]
    pub lyrics_enabled: bool,
    #[serde(default = "default_lyrics_size")]
    pub lyrics_size: f32,
    #[serde(default = "default_lyrics_width")]
    pub lyrics_width_pct: u32,
    #[serde(default = "default_lyrics_position")]
    pub lyrics_position: f32,
    #[serde(default = "default_lyrics_position_x")]
    pub lyrics_position_x: f32,
    #[serde(default)]
    pub lyrics_offset_ms: i32,
    #[serde(default)]
    pub lyrics_style: LyricsStyle,
}

fn default_window_width() -> f32 {
    960.0
}

fn default_window_height() -> f32 {
    640.0
}

fn default_true() -> bool {
    true
}

fn default_parallax_strength() -> f32 {
    0.55
}

fn default_spectrum_bars() -> u32 {
    56
}

fn default_spectrum_height() -> u32 {
    16
}

fn default_spectrum_alpha() -> f32 {
    0.88
}

fn default_spectrum_color1() -> String {
    "#78BEFF".into()
}

fn default_spectrum_color2() -> String {
    "#C478FF".into()
}

fn default_spectrum_bar_width() -> u32 {
    76
}

pub const LYRICS_SIZE_MIN: f32 = 0.3;
pub const LYRICS_SIZE_MAX: f32 = 1.8;
pub const LYRICS_WIDTH_MIN: u32 = 20;
pub const LYRICS_WIDTH_MAX: u32 = 100;
pub const LYRICS_POSITION_MIN: f32 = 0.1;
pub const LYRICS_POSITION_MAX: f32 = 0.9;
pub const LYRICS_POSITION_X_MIN: f32 = 0.1;
pub const LYRICS_POSITION_X_MAX: f32 = 0.9;
pub const LYRICS_OFFSET_MIN: i32 = -2000;
pub const LYRICS_OFFSET_MAX: i32 = 2000;

fn default_lyrics_size() -> f32 {
    1.0
}

fn default_lyrics_width() -> u32 {
    78
}

fn default_lyrics_position() -> f32 {
    0.78
}

fn default_lyrics_position_x() -> f32 {
    0.5
}

pub fn clamp_lyrics_size(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(LYRICS_SIZE_MIN, LYRICS_SIZE_MAX)
    } else {
        default_lyrics_size()
    }
}

pub fn clamp_lyrics_width(value: u32) -> u32 {
    value.clamp(LYRICS_WIDTH_MIN, LYRICS_WIDTH_MAX)
}

pub fn clamp_lyrics_position(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(LYRICS_POSITION_MIN, LYRICS_POSITION_MAX)
    } else {
        default_lyrics_position()
    }
}

pub fn clamp_lyrics_position_x(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(LYRICS_POSITION_X_MIN, LYRICS_POSITION_X_MAX)
    } else {
        default_lyrics_position_x()
    }
}

pub fn clamp_lyrics_offset(value: i32) -> i32 {
    value.clamp(LYRICS_OFFSET_MIN, LYRICS_OFFSET_MAX)
}

fn default_switcher_position() -> String {
    "top".to_string()
}

fn default_tray_click_action() -> String {
    "switcher".to_string()
}

fn default_library_sort() -> String {
    "newest".to_string()
}

fn default_auto_pause() -> bool {
    true
}

fn default_volume() -> u8 {
    100
}

fn default_gpu_preference() -> String {
    "auto".to_string()
}

fn default_language() -> String {
    crate::i18n::detect_system_language().code().to_string()
}

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

fn parse_version(version: &str) -> Option<(u64, u64, u64)> {
    let clean = version.trim().trim_start_matches('v');
    let mut parts = clean.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// Effects require a fresh opt-in on the release that ships the expanded
/// effects page. Bump the target when that release is versioned so the reset
/// happens exactly once per existing configuration.
fn effects_opt_in_required(old: (u64, u64, u64), current: (u64, u64, u64)) -> bool {
    old < (1, 11, 0) && current >= (1, 11, 0)
}

fn migrate_config(cfg: &mut Config) -> bool {
    let old_version = cfg.version.as_deref().and_then(parse_version);
    let current_version = parse_version(CURRENT_VERSION).unwrap_or((0, 0, 0));
    let mut changed = false;

    if let Some(old) = old_version {
        if old < (1, 6, 0) && cfg.switcher_style != SwitcherStyle::Honeycomb {
            cfg.switcher_style = SwitcherStyle::Honeycomb;
            changed = true;
        }
        // Effects become opt-in again when the expanded effects page ships.
        // Guarded on the running version so nothing changes before that release.
        if effects_opt_in_required(old, current_version)
            && (cfg.spectrum_enabled || cfg.parallax_enabled)
        {
            cfg.spectrum_enabled = false;
            cfg.parallax_enabled = false;
            changed = true;
        }
        if old < current_version {
            cfg.version = Some(CURRENT_VERSION.into());
            changed = true;
        }
    } else {
        // Missing or malformed version: stamp it without discarding user choices.
        cfg.version = Some(CURRENT_VERSION.into());
        changed = true;
    }

    changed
}

pub fn config_home() -> PathBuf {
    #[cfg(test)]
    crate::test_support::init();

    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config")
}

fn resolve_xdg_user_dir(name: &str) -> Option<PathBuf> {
    if let Ok(home) = std::env::var("HOME") {
        let user_dirs_file = config_home().join("user-dirs.dirs");
        if let Ok(content) = std::fs::read_to_string(user_dirs_file) {
            let key = format!("XDG_{}_DIR=", name.to_uppercase());
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with(&key) {
                    let val = trimmed.trim_start_matches(&key).trim_matches('"');
                    let expanded = val.replace("$HOME", &home);
                    let p = PathBuf::from(expanded);
                    if p.exists() {
                        return Some(p);
                    }
                }
            }
        }
    }

    if let Ok(output) = std::process::Command::new("xdg-user-dir")
        .arg(name)
        .output()
    {
        if output.status.success() {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                let p = PathBuf::from(path_str);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn default_library_dirs() -> Vec<String> {
    let mut dirs = Vec::new();
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());

    // 1. Online downloaded wallpapers dir (always first)
    let online_dir = crate::online::wallpapers_online_dir()
        .to_string_lossy()
        .to_string();
    dirs.push(online_dir);

    // 2. Specific wallpaper subdirectories only (never general Downloads or root Videos/Pictures)
    if let Some(p) = resolve_xdg_user_dir("PICTURES") {
        for sub in &["Wallpapers", "Wallpaper", "Fondos"] {
            let wall_sub = p.join(sub);
            if wall_sub.exists() {
                let s = wall_sub.to_string_lossy().to_string();
                if !dirs.contains(&s) {
                    dirs.push(s);
                }
            }
        }
    }
    if let Some(v) = resolve_xdg_user_dir("VIDEOS") {
        for sub in &["Wallpapers", "Wallpaper", "Fondos"] {
            let wall_sub = v.join(sub);
            if wall_sub.exists() {
                let s = wall_sub.to_string_lossy().to_string();
                if !dirs.contains(&s) {
                    dirs.push(s);
                }
            }
        }
    }

    // 3. Fallback dedicated wallpaper candidates (multilingual & common paths)
    let candidates = [
        format!("{}/Pictures/Wallpapers", home),
        format!("{}/Pictures/Wallpaper", home),
        format!("{}/Imágenes/Wallpapers", home),
        format!("{}/Videos/Wallpapers", home),
        format!("{}/Videos/Wallpaper", home),
        format!("{}/Vídeos/Wallpapers", home),
        format!("{}/Wallpapers", home),
        format!("{}/Fondos", home),
    ];

    for c in candidates {
        if std::path::Path::new(&c).exists() && !dirs.contains(&c) {
            dirs.push(c);
        }
    }

    // If only online_dir was added, provide standard pictures/wallpapers path
    if dirs.len() <= 1 {
        dirs.push(format!("{}/Pictures/Wallpapers", home));
    }

    dirs
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: Some(CURRENT_VERSION.into()),
            current: None,
            wallpapers: HashMap::new(),
            dirs: default_library_dirs(),
            custom_videos: Vec::new(),
            hidden: Vec::new(),
            added_at: HashMap::new(),
            output: "*".into(),
            scaling: HashMap::new(),
            auto_theme: true,
            auto_dark: true,
            theme_mode: ThemeMode::Auto,
            rotation: false,
            interval: 30,
            order: "random".into(),
            seq_index: 0,
            mute: true,
            mute_when_media_playing: false,
            volume: 100,
            hwdec: "auto-safe".into(),
            gpu_preference: default_gpu_preference(),
            smart_pause: true,
            auto_pause: true,
            auto_pause_mode: AutoPauseMode::default(),
            pause_on_battery: false,
            keep_running_on_close: true,
            autostart: false,
            language: default_language(),
            favorites: Vec::new(),
            library_sort: default_library_sort(),
            rotation_only_favorites: false,
            rotation_per_monitor: false,
            rotation_media_filter: RotationMediaFilter::All,
            backend: BackendPreference::Auto,
            tray_click_action: default_tray_click_action(),
            switcher_only_favorites: false,
            switcher_position: default_switcher_position(),
            switcher_style: SwitcherStyle::Honeycomb,
            window_width: default_window_width(),
            window_height: default_window_height(),
            window_x: None,
            window_y: None,
            dms_underlay_sync: true,
            monitor_order: Vec::new(),
            parallax_enabled: false,
            parallax_strength: default_parallax_strength(),
            parallax_auto_pause: true,
            spectrum_enabled: false,
            spectrum_bars: default_spectrum_bars(),
            spectrum_height_pct: default_spectrum_height(),
            spectrum_alpha: default_spectrum_alpha(),
            spectrum_color_mode: SpectrumColorMode::Auto,
            spectrum_color1: default_spectrum_color1(),
            spectrum_color2: default_spectrum_color2(),
            spectrum_position: SpectrumPosition::Bottom,
            spectrum_style: SpectrumStyle::Bars,
            spectrum_bar_width_pct: default_spectrum_bar_width(),
            spectrum_glow: true,
            spectrum_auto_pause: true,
            spectrum_idle_animation: false,
            lyrics_enabled: false,
            lyrics_size: default_lyrics_size(),
            lyrics_width_pct: default_lyrics_width(),
            lyrics_position: default_lyrics_position(),
            lyrics_position_x: default_lyrics_position_x(),
            lyrics_offset_ms: 0,
            lyrics_style: LyricsStyle::Classic,
        }
    }
}

impl Config {
    /// Clamp and sanitise the synced-lyrics overlay settings. Returns true when
    /// anything changed.
    pub fn normalize_lyrics(&mut self) -> bool {
        let old_size = self.lyrics_size;
        self.lyrics_size = clamp_lyrics_size(self.lyrics_size);
        let old_width = self.lyrics_width_pct;
        self.lyrics_width_pct = clamp_lyrics_width(self.lyrics_width_pct);
        let old_position = self.lyrics_position;
        self.lyrics_position = clamp_lyrics_position(self.lyrics_position);
        let old_position_x = self.lyrics_position_x;
        self.lyrics_position_x = clamp_lyrics_position_x(self.lyrics_position_x);
        let old_offset = self.lyrics_offset_ms;
        self.lyrics_offset_ms = clamp_lyrics_offset(self.lyrics_offset_ms);
        self.lyrics_size != old_size
            || self.lyrics_width_pct != old_width
            || self.lyrics_position != old_position
            || self.lyrics_position_x != old_position_x
            || self.lyrics_offset_ms != old_offset
    }

    /// Records `path` as active on `output`, keeping the map in step with the engine:
    /// "*" is the default for every monitor; per-output entries are overrides and
    /// never remove the default.
    pub fn record_wallpaper(&mut self, output: &str, path: &str) {
        if output == "*" {
            self.wallpapers.clear();
            self.wallpapers.insert("*".into(), path.into());
        } else {
            self.wallpapers.insert(output.into(), path.into());
        }
        self.current = Some(path.into());
    }

    /// Returns the wallpaper that should be visible on an output, taking the
    /// wildcard default into account.
    pub fn wallpaper_for(&self, output: &str) -> Option<&str> {
        self.wallpapers
            .get(output)
            .or_else(|| self.wallpapers.get("*"))
            .map(String::as_str)
    }

    pub fn is_default_wallpaper(&self, output: &str) -> bool {
        output == "*" || !self.wallpapers.contains_key(output)
    }

    pub fn config_dir() -> PathBuf {
        config_home().join("aura")
    }

    pub fn config_file() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    fn backup_file() -> PathBuf {
        Self::config_dir().join("config.json.bak")
    }

    fn load_from_path(path: &Path) -> Option<(Config, serde_json::Value)> {
        let content = std::fs::read_to_string(path).ok()?;
        match serde_json::from_str::<Config>(&content) {
            Ok(cfg) => {
                let value = serde_json::from_str::<serde_json::Value>(&content).ok()?;
                Some((cfg, value))
            }
            Err(e) => {
                eprintln!(
                    "[Aura Config] No se pudo interpretar {}: {}",
                    path.display(),
                    e
                );
                None
            }
        }
    }

    fn quarantine(path: &Path) {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.json");
        let dest = path.with_file_name(format!("{}.corrupt.{}", name, stamp));
        if std::fs::rename(path, &dest).is_ok() {
            eprintln!(
                "[Aura Config] Configuración corrupta guardada en {}",
                dest.display()
            );
        }
    }

    pub fn load() -> Self {
        let path = Self::config_file();
        let mut should_save = false;

        let loaded = match Self::load_from_path(&path) {
            Some(loaded) => Some(loaded),
            None => {
                if path.exists() {
                    Self::quarantine(&path);
                    should_save = true;
                }
                Self::load_from_path(&Self::backup_file()).map(|loaded| {
                    should_save = true;
                    loaded
                })
            }
        };

        let Some((mut cfg, val)) = loaded else {
            let cfg = Self::default();
            let _ = cfg.save();
            return cfg;
        };

        let mut changed = should_save || migrate_config(&mut cfg);

        if val.get("theme_mode").is_none() {
            if let Some(false) = val.get("auto_dark").and_then(|v| v.as_bool()) {
                cfg.theme_mode = ThemeMode::Manual;
                changed = true;
            }
        }

        let online_dir = crate::online::wallpapers_online_dir()
            .to_string_lossy()
            .to_string();
        if !cfg.dirs.contains(&online_dir) {
            cfg.dirs.insert(0, online_dir);
            changed = true;
        }

        let dirs_before = cfg.dirs.len();
        cfg.dirs.retain(|d| {
            let p = std::path::Path::new(d);
            let is_downloads = p
                .file_name()
                .and_then(|n| n.to_str())
                .map(|name| {
                    name.eq_ignore_ascii_case("downloads") || name.eq_ignore_ascii_case("descargas")
                })
                .unwrap_or(false);
            !is_downloads
        });
        changed |= cfg.dirs.len() != dirs_before;

        let has_valid_dir = cfg.dirs.iter().any(|d| std::path::Path::new(d).exists());
        if !has_valid_dir {
            for d in default_library_dirs() {
                if !cfg.dirs.contains(&d) {
                    cfg.dirs.push(d);
                    changed = true;
                }
            }
        }

        let old_interval = cfg.interval;
        if cfg.interval == 0 {
            cfg.interval = 30;
        } else {
            cfg.interval = cfg.interval.clamp(1, 1440);
        }
        changed |= cfg.interval != old_interval;

        let old_parallax_strength = cfg.parallax_strength;
        cfg.parallax_strength = cfg.parallax_strength.clamp(0.1, 1.0);
        changed |= cfg.parallax_strength != old_parallax_strength;
        let old_spectrum_bars = cfg.spectrum_bars;
        // CAVA requires an even bar count for stereo output.
        cfg.spectrum_bars = cfg.spectrum_bars.clamp(8, 64) & !1;
        changed |= cfg.spectrum_bars != old_spectrum_bars;
        let old_spectrum_height = cfg.spectrum_height_pct;
        cfg.spectrum_height_pct = cfg.spectrum_height_pct.clamp(4, 60);
        changed |= cfg.spectrum_height_pct != old_spectrum_height;
        let old_spectrum_alpha = cfg.spectrum_alpha;
        cfg.spectrum_alpha = cfg.spectrum_alpha.clamp(0.1, 1.0);
        changed |= cfg.spectrum_alpha != old_spectrum_alpha;
        let old_bar_width = cfg.spectrum_bar_width_pct;
        cfg.spectrum_bar_width_pct = cfg.spectrum_bar_width_pct.clamp(10, 100);
        changed |= cfg.spectrum_bar_width_pct != old_bar_width;
        changed |= cfg.normalize_lyrics();

        if changed {
            let _ = cfg.save();
        }
        cfg
    }

    pub fn save(&self) -> Result<(), std::io::Error> {
        self.save_to(&Self::config_file())
    }

    fn save_to(&self, target: &Path) -> Result<(), std::io::Error> {
        let dir = target.parent().unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(dir)?;

        let file_name = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.json");
        let backup = dir.join(format!("{}.bak", file_name));
        if target.exists() {
            let _ = std::fs::copy(target, &backup);
        }

        let content = serde_json::to_string_pretty(self)?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let tmp = dir.join(format!(
            "{}.tmp.{}.{}",
            file_name,
            std::process::id(),
            stamp
        ));

        let result = (|| -> Result<(), std::io::Error> {
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&tmp)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&tmp, target)?;
            if let Ok(dir_handle) = std::fs::File::open(dir) {
                let _ = dir_handle.sync_all();
            }
            Ok(())
        })();

        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        result
    }

    pub fn is_favorite(&self, path: &str) -> bool {
        let target = Path::new(path);
        self.favorites
            .iter()
            .any(|favorite| crate::scanner::same_path(Path::new(favorite), target))
    }

    pub fn toggle_favorite(&mut self, path: &str) -> bool {
        let target = Path::new(path);
        if let Some(pos) = self
            .favorites
            .iter()
            .position(|favorite| crate::scanner::same_path(Path::new(favorite), target))
        {
            self.favorites.remove(pos);
            false
        } else {
            self.favorites.push(path.to_string());
            true
        }
    }

    /// Adds `path` to the library and records the import time. Re-importing an
    /// item bumps it to the top of the "newest" sort and unhides it.
    pub fn register_custom_video(&mut self, path: &Path) {
        let path_str = path.to_string_lossy().to_string();
        if !self
            .custom_videos
            .iter()
            .any(|entry| crate::scanner::same_path(Path::new(entry), path))
        {
            self.custom_videos.push(path_str.clone());
        }
        self.hidden
            .retain(|entry| !crate::scanner::same_path(Path::new(entry), path));
        self.added_at.insert(path_str, unix_now());
    }

    /// Stops showing `path` in the library without touching the file on disk.
    pub fn hide_from_library(&mut self, path: &Path) {
        if !self
            .hidden
            .iter()
            .any(|entry| crate::scanner::same_path(Path::new(entry), path))
        {
            self.hidden.push(path.to_string_lossy().to_string());
        }
        self.custom_videos
            .retain(|entry| !crate::scanner::same_path(Path::new(entry), path));
        self.added_at
            .retain(|entry, _| !crate::scanner::same_path(Path::new(entry), path));
    }

    /// Forgets every library reference to `path`. Used after a download is
    /// physically deleted (or already missing from disk).
    pub fn forget_media(&mut self, path: &Path) {
        self.custom_videos
            .retain(|entry| !crate::scanner::same_path(Path::new(entry), path));
        self.hidden
            .retain(|entry| !crate::scanner::same_path(Path::new(entry), path));
        self.favorites
            .retain(|entry| !crate::scanner::same_path(Path::new(entry), path));
        self.added_at
            .retain(|entry, _| !crate::scanner::same_path(Path::new(entry), path));
    }

    /// Drops import timestamps that no longer belong to an existing custom
    /// file. Custom entries and favorites are kept on purpose: their drive may
    /// simply be unmounted, and losing them would be worse than a stale entry.
    pub fn prune_stale_media(&mut self) -> bool {
        let timestamps_before = self.added_at.len();
        let custom: Vec<PathBuf> = self.custom_videos.iter().map(PathBuf::from).collect();
        self.added_at.retain(|entry, _| {
            let path = Path::new(entry);
            path.is_file()
                || custom
                    .iter()
                    .any(|custom_path| crate::scanner::same_path(custom_path, path))
        });
        timestamps_before != self.added_at.len()
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let cfg = Config::default();
        assert_eq!(cfg.order, "random");
        assert_eq!(cfg.interval, 30);
        assert!(cfg.auto_theme);
        assert!(cfg.auto_dark);
        assert_eq!(cfg.theme_mode, ThemeMode::Auto);
        assert!(cfg.mute);
        assert!(cfg.smart_pause);
        assert!(cfg.auto_pause);
        assert_eq!(cfg.auto_pause_mode, AutoPauseMode::Partial);
        assert!(cfg.keep_running_on_close);
        assert_eq!(cfg.volume, 100);
        assert!(!cfg.pause_on_battery);
        assert_eq!(cfg.hwdec, "auto-safe");
        assert_eq!(cfg.gpu_preference, "auto");
        assert_eq!(cfg.output, "*");
        assert!(!cfg.dirs.is_empty());
        assert!(!cfg
            .dirs
            .iter()
            .any(|d| d.to_lowercase().ends_with("downloads")
                || d.to_lowercase().ends_with("descargas")));
        assert!(!cfg.autostart);
        assert!(!cfg.rotation_only_favorites);
        assert_eq!(cfg.rotation_media_filter, RotationMediaFilter::All);
        assert_eq!(cfg.backend, BackendPreference::Auto);
        assert!(cfg.parallax_auto_pause);
        assert_eq!(cfg.spectrum_color_mode, SpectrumColorMode::Auto);
        assert_eq!(cfg.spectrum_position, SpectrumPosition::Bottom);
        assert_eq!(cfg.spectrum_style, SpectrumStyle::Bars);
        assert_eq!(cfg.spectrum_bar_width_pct, 76);
        assert!(cfg.spectrum_glow);
        assert_eq!(parse_hex_color(&cfg.spectrum_color1), Some([120, 190, 255]));
        assert!(!cfg.lyrics_enabled);
        assert_eq!(cfg.lyrics_size, 1.0);
        assert_eq!(cfg.lyrics_width_pct, 78);
        assert_eq!(cfg.lyrics_position, 0.78);
        assert_eq!(cfg.lyrics_position_x, 0.5);
        assert_eq!(cfg.lyrics_offset_ms, 0);
        assert_eq!(cfg.lyrics_style, LyricsStyle::Classic);
    }

    #[test]
    fn test_lyrics_config_roundtrip_and_legacy_defaults() {
        let cfg = Config {
            lyrics_enabled: true,
            lyrics_size: 1.25,
            lyrics_width_pct: 64,
            lyrics_position: 0.42,
            lyrics_position_x: 0.31,
            lyrics_offset_ms: -350,
            lyrics_style: LyricsStyle::Messages,
            ..Config::default()
        };
        let json = serde_json::to_string(&cfg).expect("serialize lyrics config");
        let decoded: Config = serde_json::from_str(&json).expect("deserialize lyrics config");
        assert!(decoded.lyrics_enabled);
        assert_eq!(decoded.lyrics_size, 1.25);
        assert_eq!(decoded.lyrics_width_pct, 64);
        assert_eq!(decoded.lyrics_position, 0.42);
        assert_eq!(decoded.lyrics_position_x, 0.31);
        assert_eq!(decoded.lyrics_offset_ms, -350);
        assert_eq!(decoded.lyrics_style, LyricsStyle::Messages);
        assert_eq!(serde_json::to_string(&LyricsStyle::Classic).unwrap(), "\"classic\"");
        assert_eq!(serde_json::to_string(&LyricsStyle::Messages).unwrap(), "\"messages\"");

        // Older configs without the lyrics keys get safe defaults.
        let legacy: Config = serde_json::from_str("{\"current\":null,\"wallpapers\":{},\"dirs\":[],\"custom_videos\":[],\"output\":\"*\",\"scaling\":{},\"auto_theme\":true,\"rotation\":false,\"interval\":30,\"order\":\"random\",\"seq_index\":0,\"mute\":true,\"hwdec\":\"auto-safe\",\"smart_pause\":true,\"keep_running_on_close\":true}")
            .expect("deserialize legacy config");
        assert!(!legacy.lyrics_enabled);
        assert_eq!(legacy.lyrics_size, 1.0);
        assert_eq!(legacy.lyrics_width_pct, 78);
        assert_eq!(legacy.lyrics_position, 0.78);
        assert_eq!(legacy.lyrics_position_x, 0.5);
        assert_eq!(legacy.lyrics_offset_ms, 0);
        assert_eq!(legacy.lyrics_style, LyricsStyle::Classic);
    }

    #[test]
    fn test_spectrum_hex_colors_and_new_defaults() {
        assert_eq!(parse_hex_color("#C478FF"), Some([196, 120, 255]));
        assert_eq!(parse_hex_color("78beff"), Some([120, 190, 255]));
        assert_eq!(parse_hex_color("#78BE"), None);
        assert_eq!(parse_hex_color("zzzzzz"), None);

        let old_json = r#"{
            "current": null,
            "wallpapers": {},
            "dirs": ["/home/test/Videos"],
            "custom_videos": [],
            "output": "*",
            "scaling": {},
            "auto_theme": true,
            "rotation": false,
            "interval": 30,
            "order": "random",
            "seq_index": 0,
            "mute": true,
            "hwdec": "auto-safe",
            "smart_pause": true,
            "keep_running_on_close": true
        }"#;
        let cfg: Config = serde_json::from_str(old_json).expect("legacy config");
        assert!(cfg.parallax_auto_pause);
        assert_eq!(cfg.spectrum_color_mode, SpectrumColorMode::Auto);
        assert_eq!(cfg.spectrum_position, SpectrumPosition::Bottom);
        assert_eq!(cfg.spectrum_style, SpectrumStyle::Bars);
        assert_eq!(cfg.spectrum_bar_width_pct, 76);
        assert!(cfg.spectrum_glow);
    }

    #[test]
    fn test_parallax_auto_pause_default_and_roundtrip() {
        let mut config = Config::default();
        assert!(config.parallax_auto_pause);
        config.parallax_auto_pause = false;
        let mut json = serde_json::to_value(&config).unwrap();
        let restored: Config = serde_json::from_value(json.clone()).unwrap();
        assert!(!restored.parallax_auto_pause);
        json.as_object_mut().unwrap().remove("parallax_auto_pause");
        let legacy: Config = serde_json::from_value(json).unwrap();
        assert!(legacy.parallax_auto_pause);
    }

    #[test]
    fn test_record_wallpaper_keeps_wildcard_default() {
        if crate::engine::gnome::is_active() {
            return;
        }
        let mut cfg = Config::default();
        cfg.record_wallpaper("DP-1", "/a.mp4");
        cfg.record_wallpaper("HDMI-A-1", "/b.mp4");
        assert_eq!(cfg.wallpapers.len(), 2);

        cfg.record_wallpaper("*", "/c.mp4");
        assert_eq!(cfg.wallpapers.len(), 1);
        assert_eq!(cfg.wallpapers.get("*").unwrap(), "/c.mp4");

        cfg.record_wallpaper("DP-1", "/d.mp4");
        assert_eq!(cfg.wallpapers.get("*").unwrap(), "/c.mp4");
        assert_eq!(cfg.wallpapers.get("DP-1").unwrap(), "/d.mp4");
        assert_eq!(cfg.current.as_deref(), Some("/d.mp4"));
        assert_eq!(cfg.wallpaper_for("DP-1"), Some("/d.mp4"));
        assert_eq!(cfg.wallpaper_for("HDMI-A-1"), Some("/c.mp4"));
    }

    #[test]
    fn test_normalize_lyrics_clamps_and_is_idempotent() {
        let mut cfg = Config {
            lyrics_size: 9.0,
            lyrics_width_pct: 250,
            lyrics_position: -4.0,
            lyrics_position_x: 4.0,
            lyrics_offset_ms: 9000,
            ..Config::default()
        };
        assert!(cfg.normalize_lyrics());
        assert_eq!(cfg.lyrics_size, LYRICS_SIZE_MAX);
        assert_eq!(cfg.lyrics_width_pct, LYRICS_WIDTH_MAX);
        assert_eq!(cfg.lyrics_position, LYRICS_POSITION_MIN);
        assert_eq!(cfg.lyrics_position_x, LYRICS_POSITION_X_MAX);
        assert_eq!(cfg.lyrics_offset_ms, LYRICS_OFFSET_MAX);
        assert!(!cfg.normalize_lyrics());

        let mut low = Config {
            lyrics_size: 0.0,
            lyrics_width_pct: 0,
            lyrics_position: 4.0,
            lyrics_position_x: -4.0,
            lyrics_offset_ms: -9000,
            ..Config::default()
        };
        assert!(low.normalize_lyrics());
        assert_eq!(low.lyrics_size, LYRICS_SIZE_MIN);
        assert_eq!(low.lyrics_width_pct, LYRICS_WIDTH_MIN);
        assert_eq!(low.lyrics_position, LYRICS_POSITION_MAX);
        assert_eq!(low.lyrics_position_x, LYRICS_POSITION_X_MIN);
        assert_eq!(low.lyrics_offset_ms, LYRICS_OFFSET_MIN);

        let mut non_finite = Config {
            lyrics_size: f32::NAN,
            lyrics_position: f32::INFINITY,
            lyrics_position_x: f32::NEG_INFINITY,
            ..Config::default()
        };
        assert!(non_finite.normalize_lyrics());
        assert_eq!(non_finite.lyrics_size, 1.0);
        assert_eq!(non_finite.lyrics_position, 0.78);
        assert_eq!(non_finite.lyrics_position_x, 0.5);
        assert!(!non_finite.normalize_lyrics());

        let mut valid = Config {
            lyrics_size: 0.6,
            lyrics_width_pct: 40,
            lyrics_position: 0.9,
            lyrics_position_x: 0.1,
            lyrics_offset_ms: -2000,
            ..Config::default()
        };
        assert!(!valid.normalize_lyrics());
    }

    #[test]
    fn test_config_serialization_roundtrip() {
        let mut cfg = Config::default();
        cfg.wallpapers
            .insert("DP-1".into(), "/path/to/vid.mp4".into());
        cfg.scaling.insert("DP-1".into(), "fill".into());
        cfg.current = Some("/path/to/vid.mp4".into());
        cfg.language = "en".into();
        cfg.rotation_only_favorites = true;
        cfg.rotation_media_filter = RotationMediaFilter::Live;
        cfg.backend = BackendPreference::Kde;

        let json = serde_json::to_string_pretty(&cfg).expect("serialize config");
        let deserialized: Config = serde_json::from_str(&json).expect("deserialize config");

        assert_eq!(deserialized.current, Some("/path/to/vid.mp4".into()));
        assert_eq!(
            deserialized.wallpapers.get("DP-1").unwrap(),
            "/path/to/vid.mp4"
        );
        assert_eq!(deserialized.scaling.get("DP-1").unwrap(), "fill");
        assert_eq!(deserialized.language, "en");
        assert!(deserialized.rotation_only_favorites);
        assert_eq!(
            deserialized.rotation_media_filter,
            RotationMediaFilter::Live
        );
        assert_eq!(deserialized.backend, BackendPreference::Kde);
    }

    #[test]
    fn test_config_backward_compatibility_missing_language() {
        // Old configs without the "language" key should deserialize properly
        let old_json = r#"{
            "current": null,
            "wallpapers": {},
            "dirs": ["/home/test/Videos"],
            "custom_videos": [],
            "output": "*",
            "scaling": {},
            "auto_theme": true,
            "auto_dark": true,
            "rotation": false,
            "interval": 30,
            "order": "random",
            "seq_index": 0,
            "mute": true,
            "hwdec": "auto-safe",
            "smart_pause": true,
            "keep_running_on_close": true
        }"#;

        let cfg: Result<Config, _> = serde_json::from_str(old_json);
        assert!(cfg.is_ok());
        let cfg = cfg.unwrap();
        assert!(!cfg.language.is_empty());
        assert!(cfg.auto_pause);
        assert_eq!(cfg.auto_pause_mode, AutoPauseMode::Partial);
        assert_eq!(cfg.theme_mode, ThemeMode::Auto);
        assert_eq!(cfg.gpu_preference, "auto");
        assert_eq!(cfg.backend, BackendPreference::Auto);
        assert_eq!(cfg.rotation_media_filter, RotationMediaFilter::All);
    }

    #[test]
    fn test_auto_pause_mode_thresholds_and_serialization() {
        assert!(!AutoPauseMode::Full.should_pause(0.4));
        assert!(AutoPauseMode::Full.should_pause(1.0));
        assert!(!AutoPauseMode::Maximized.should_pause(0.5));
        assert!(AutoPauseMode::Maximized.should_pause(0.90));
        assert!(AutoPauseMode::Partial.should_pause(0.25));
        assert!(!AutoPauseMode::Partial.should_pause(0.24));
        assert!(AutoPauseMode::AnyWindow.should_pause(0.02));
        assert!(!AutoPauseMode::AnyWindow.should_pause(0.0));
        assert_eq!(AutoPauseMode::Partial.mpvpaper_auto_mode(), Some("MAX"));
        assert_eq!(AutoPauseMode::Full.mpvpaper_auto_mode(), None);
        assert_eq!(
            serde_json::to_string(&AutoPauseMode::AnyWindow).unwrap(),
            "\"any_window\""
        );
        let mode: AutoPauseMode = serde_json::from_str("\"maximized\"").unwrap();
        assert_eq!(mode, AutoPauseMode::Maximized);
    }

    #[test]
    fn test_theme_mode_serialization() {
        for mode in [
            ThemeMode::Auto,
            ThemeMode::Dark,
            ThemeMode::Light,
            ThemeMode::Manual,
        ] {
            let mut cfg = Config::default();
            cfg.theme_mode = mode;
            let json = serde_json::to_string(&cfg).expect("serialize");
            let deserialized: Config = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(deserialized.theme_mode, mode);
        }
    }

    #[test]
    fn test_config_paths() {
        let dir = Config::config_dir();
        let file = Config::config_file();
        assert!(dir.ends_with(".config/aura"));
        assert!(file.ends_with(".config/aura/config.json"));
    }

    #[test]
    fn test_favorites_and_sort() {
        let mut cfg = Config::default();
        assert_eq!(cfg.library_sort, "newest");
        assert!(!cfg.is_favorite("/path/to/test.mp4"));

        assert!(cfg.toggle_favorite("/path/to/test.mp4"));
        assert!(cfg.is_favorite("/path/to/test.mp4"));

        assert!(!cfg.toggle_favorite("/path/to/test.mp4"));
        assert!(!cfg.is_favorite("/path/to/test.mp4"));

        assert!(!cfg.rotation_only_favorites);
        cfg.rotation_only_favorites = true;
        assert!(cfg.rotation_only_favorites);
    }

    #[test]
    fn test_switcher_config() {
        let mut cfg = Config::default();
        assert_eq!(cfg.tray_click_action, "switcher");
        assert!(!cfg.switcher_only_favorites);
        assert_eq!(cfg.switcher_position, "top");
        assert_eq!(cfg.switcher_style, SwitcherStyle::Honeycomb);

        cfg.tray_click_action = "main_window".to_string();
        cfg.switcher_only_favorites = true;
        cfg.switcher_position = "left".to_string();
        cfg.switcher_style = SwitcherStyle::Classic;
        assert_eq!(cfg.tray_click_action, "main_window");
        assert!(cfg.switcher_only_favorites);
        assert_eq!(cfg.switcher_position, "left");
        assert_eq!(cfg.switcher_style, SwitcherStyle::Classic);

        let json = serde_json::to_string(&cfg).expect("serialize");
        let deserialized: Config = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deserialized.switcher_style, SwitcherStyle::Classic);

        cfg.switcher_style = SwitcherStyle::Honeycomb;
        let json_honeycomb = serde_json::to_string(&cfg).expect("serialize honeycomb");
        assert!(json_honeycomb.contains("\"switcher_style\":\"honeycomb\""));
        let deserialized_honeycomb: Config =
            serde_json::from_str(&json_honeycomb).expect("deserialize honeycomb");
        assert_eq!(
            deserialized_honeycomb.switcher_style,
            SwitcherStyle::Honeycomb
        );
    }

    #[test]
    fn test_custom_interval_serialization_and_clamping() {
        let mut cfg = Config::default();
        cfg.interval = 45;
        let json = serde_json::to_string_pretty(&cfg).expect("serialize config");
        let mut deserialized: Config = serde_json::from_str(&json).expect("deserialize config");
        assert_eq!(deserialized.interval, 45);

        // Test clamping on corrupted zero or excessive values
        deserialized.interval = 0;
        if deserialized.interval == 0 {
            deserialized.interval = 30;
        } else {
            deserialized.interval = deserialized.interval.clamp(1, 1440);
        }
        assert_eq!(deserialized.interval, 30);

        deserialized.interval = 5000;
        deserialized.interval = deserialized.interval.clamp(1, 1440);
        assert_eq!(deserialized.interval, 1440);

        deserialized.interval = 7;
        deserialized.interval = deserialized.interval.clamp(1, 1440);
        assert_eq!(deserialized.interval, 7);
    }

    #[test]
    fn test_legacy_config_migration_preserves_user_choices() {
        // Simulate a legacy config without "version" field and with an explicit switcher style.
        let legacy_json = r#"{
            "current": "/wallpapers/live.mp4",
            "wallpapers": { "eDP-1": "/wallpapers/live.mp4" },
            "dirs": ["/home/user/Wallpapers"],
            "custom_videos": [],
            "output": "eDP-1",
            "scaling": {},
            "auto_theme": true,
            "auto_dark": true,
            "theme_mode": "dark",
            "rotation": true,
            "interval": 15,
            "order": "random",
            "seq_index": 0,
            "mute": false,
            "volume": 80,
            "hwdec": "auto-safe",
            "gpu_preference": "auto",
            "smart_pause": true,
            "auto_pause": true,
            "pause_on_battery": true,
            "keep_running_on_close": true,
            "autostart": false,
            "language": "es",
            "favorites": ["/wallpapers/live.mp4"],
            "library_sort": "newest",
            "rotation_only_favorites": true,
            "tray_click_action": "switcher",
            "switcher_only_favorites": false,
            "switcher_position": "top",
            "switcher_style": "cinematic"
        }"#;

        let mut cfg: Config = serde_json::from_str(legacy_json).expect("deserialize legacy json");
        assert_eq!(cfg.version, None);
        assert_eq!(cfg.switcher_style, SwitcherStyle::Cinematic);
        assert_eq!(cfg.interval, 15);
        assert_eq!(cfg.volume, 80);
        assert_eq!(cfg.theme_mode, ThemeMode::Dark);
        assert!(cfg.rotation_only_favorites);
        assert_eq!(cfg.backend, BackendPreference::Auto);
        assert_eq!(cfg.rotation_media_filter, RotationMediaFilter::All);

        assert!(migrate_config(&mut cfg));

        assert_eq!(cfg.interval, 15);
        assert_eq!(cfg.volume, 80);
        assert_eq!(cfg.theme_mode, ThemeMode::Dark);
        assert!(cfg.rotation_only_favorites);
        assert_eq!(cfg.favorites.len(), 1);
        assert_eq!(cfg.output, "eDP-1");
        assert_eq!(cfg.switcher_style, SwitcherStyle::Cinematic);
        assert_eq!(cfg.version.as_deref(), Some(CURRENT_VERSION));
    }

    #[test]
    fn test_v171_config_does_not_reset_switcher_style() {
        let mut cfg = Config::default();
        cfg.version = Some("1.7.0".into());
        cfg.switcher_style = SwitcherStyle::Cinematic;

        assert!(migrate_config(&mut cfg));
        assert_eq!(cfg.switcher_style, SwitcherStyle::Cinematic);
        assert_eq!(cfg.version.as_deref(), Some(CURRENT_VERSION));
    }

    #[test]
    fn test_future_config_version_is_not_downgraded() {
        let mut cfg = Config::default();
        cfg.version = Some("99.0.0".into());
        cfg.switcher_style = SwitcherStyle::Classic;

        assert!(!migrate_config(&mut cfg));
        assert_eq!(cfg.version.as_deref(), Some("99.0.0"));
        assert_eq!(cfg.switcher_style, SwitcherStyle::Classic);
    }

    #[test]
    fn test_effects_opt_in_only_happens_on_target_release() {
        assert!(!effects_opt_in_required((1, 10, 0), (1, 10, 0)));
        assert!(!effects_opt_in_required((1, 9, 0), (1, 10, 0)));
        assert!(effects_opt_in_required((1, 10, 0), (1, 11, 0)));
        assert!(effects_opt_in_required((1, 7, 0), (1, 12, 0)));
        assert!(!effects_opt_in_required((1, 11, 0), (1, 11, 0)));
        assert!(!effects_opt_in_required((1, 11, 0), (1, 12, 0)));
    }

    #[test]
    fn test_hidden_and_import_timestamp_roundtrip() {
        let mut cfg = Config::default();
        let path = Path::new("/tmp/aura-issue-30-test.mp4");

        cfg.register_custom_video(path);
        assert!(cfg
            .custom_videos
            .iter()
            .any(|entry| entry == "/tmp/aura-issue-30-test.mp4"));
        assert!(cfg.added_at.contains_key("/tmp/aura-issue-30-test.mp4"));

        cfg.hide_from_library(path);
        assert!(cfg
            .hidden
            .iter()
            .any(|entry| entry == "/tmp/aura-issue-30-test.mp4"));
        assert!(!cfg
            .custom_videos
            .iter()
            .any(|entry| entry == "/tmp/aura-issue-30-test.mp4"));
        assert!(!cfg.added_at.contains_key("/tmp/aura-issue-30-test.mp4"));

        cfg.register_custom_video(path);
        assert!(!cfg
            .hidden
            .iter()
            .any(|entry| entry == "/tmp/aura-issue-30-test.mp4"));

        cfg.forget_media(path);
        assert!(cfg.custom_videos.is_empty());
        assert!(cfg.hidden.is_empty());
        assert!(cfg.favorites.is_empty());
        assert!(cfg.added_at.is_empty());

        let json = serde_json::to_string(&cfg).expect("serialize config");
        let restored: Config = serde_json::from_str(&json).expect("deserialize config");
        assert!(restored.hidden.is_empty());
        assert!(restored.added_at.is_empty());
    }

    #[test]
    fn test_save_creates_readable_backup() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.json");
        let mut cfg = Config::default();
        cfg.volume = 42;
        cfg.save_to(&path).expect("save config");
        cfg.save_to(&path).expect("save config again");
        assert!(path.exists());

        std::fs::write(&path, "{ not valid json").expect("corrupt config");
        assert!(Config::load_from_path(&path).is_none());
        let backup = dir.path().join("config.json.bak");
        assert!(backup.exists());
        let (restored, _) = Config::load_from_path(&backup).expect("load backup");
        assert_eq!(restored.volume, 42);
    }
}
