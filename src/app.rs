use crate::config::{BackendPreference, Config, RotationMediaFilter};
use crate::engine::backend::{Backend, DesktopEnvironment};
use crate::engine::{detect_outputs, MonitorOutput, WallpaperEngine};
use crate::online::filters::{CategoryFilter, MediaFilter, ResolutionFilter};
use crate::online::{
    download_online_thumbnail, download_to_file_with_progress, fetch_bing_archive_page,
    fetch_bing_wallpapers, fetch_desktophut_wallpapers, fetch_lively_wallpapers,
    fetch_livewallpapers4free_page, fetch_minimalistic_wallpapers, fetch_moewalls_wallpapers,
    fetch_motionbgs_wallpapers, fetch_unified_wallpapers_filled, fetch_wallhaven_wallpapers,
    fetch_wallpaperwaifu_wallpapers, resolve_download_url, LiveWallpapers4FreePage, OnlineSource,
    OnlineWallpaperItem,
};
use crate::scanner::{path_in, same_path, scan_directories, thumbs::generate_thumbnail, VideoItem};

use cosmic::app::Core;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::platform_specific::runtime::wayland::layer_surface::{
    IcedMargin, SctkLayerSurfaceSettings,
};
use cosmic::iced::platform_specific::shell::commands::layer_surface::{
    Anchor, KeyboardInteractivity, Layer,
};
use cosmic::iced::{Alignment, Length, Subscription, Task};
use cosmic::surface::action::{app_layer_shell, destroy_layer_shell, LiveSettings};
use cosmic::widget::{self, nav_bar};
use cosmic::Element;
use std::path::{Path, PathBuf};

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod audio;

/// Number of unified results rendered on the first Explore paint. The rest of
/// the fetched page is revealed locally before another network request.
const UNIFIED_INITIAL_VISIBLE: usize = 72;

fn parallax_paused_outputs(
    config: &Config,
    outputs: &[MonitorOutput],
    snapshot: Option<&crate::toplevels::OcclusionSnapshot>,
    global_pause: bool,
    kde: bool,
) -> std::collections::HashSet<String> {
    if !config.parallax_enabled || !config.parallax_auto_pause {
        return std::collections::HashSet::new();
    }
    outputs
        .iter()
        .filter(|output| {
            config
                .wallpaper_for(&output.name)
                .is_some_and(|path| is_static_image(Path::new(path)))
                && (global_pause
                    || snapshot.is_some_and(|snapshot| {
                        if kde {
                            snapshot.should_pause_parallax_kde(&output.name)
                        } else {
                            snapshot.should_pause_parallax(&output.name)
                        }
                    }))
        })
        .map(|output| output.name.clone())
        .collect()
}

fn lyrics_paused_outputs(
    config: &Config,
    outputs: &[MonitorOutput],
    snapshot: Option<&crate::toplevels::OcclusionSnapshot>,
    global_pause: bool,
) -> std::collections::HashSet<String> {
    if !config.lyrics_enabled || !config.lyrics_auto_pause {
        return std::collections::HashSet::new();
    }
    outputs
        .iter()
        .filter(|output| {
            global_pause
                || snapshot.is_some_and(|snapshot| {
                    snapshot.available
                        && snapshot.should_pause(config.auto_pause_mode, &output.name)
                })
        })
        .map(|output| output.name.clone())
        .collect()
}

fn switch_effects_to_parallax(config: &mut Config) {
    config.parallax_enabled = true;
    config.lyrics_enabled = false;
}

fn switch_effects_to_lyrics(config: &mut Config) {
    config.lyrics_enabled = true;
    config.parallax_enabled = false;
}

fn unified_response_matches(current_token: u64, expected_page: u32, token: u64, page: u32) -> bool {
    current_token == token && expected_page == page
}

const SWITCHER_SCROLL_THRESHOLD: f32 = 60.0;

/// Keeps only digits (at most five) so the interval field cannot overflow.
fn sanitize_interval_input(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_digit())
        .take(5)
        .collect()
}

/// Parses a rotation interval in minutes, bounded to one day.
fn parse_custom_interval(input: &str) -> Option<u64> {
    input
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|minutes| (1..=1440).contains(minutes))
}

/// Adds a scroll delta, discarding inertia from the opposite direction.
fn accumulate_switcher_scroll(accum: f32, increment: f32) -> f32 {
    let reversed = (increment > 0.0 && accum < 0.0) || (increment < 0.0 && accum > 0.0);
    if reversed {
        increment
    } else {
        accum + increment
    }
}

/// Returns the column step once the accumulated scroll reaches the threshold.
fn switcher_scroll_step(accum: f32) -> i8 {
    if accum >= SWITCHER_SCROLL_THRESHOLD {
        1
    } else if accum <= -SWITCHER_SCROLL_THRESHOLD {
        -1
    } else {
        0
    }
}

fn switcher_edge_margin(width: f32) -> f32 {
    (width * 0.08).clamp(70.0, 130.0)
}

fn switcher_edge_direction(width: f32, x: f32) -> i8 {
    let margin = switcher_edge_margin(width);
    if x < margin {
        -1
    } else if x > width - margin {
        1
    } else {
        0
    }
}

/// True when every connected output has its own valid wallpaper. In that case
/// a wildcard player would only render a fully occluded surface underneath the
/// per-output players, duplicating decoding and GPU work.
fn all_outputs_have_own_wallpaper(
    outputs: &[MonitorOutput],
    wallpapers: &std::collections::HashMap<String, String>,
) -> bool {
    !outputs.is_empty()
        && outputs.iter().all(|output| {
            output.name != "*"
                && wallpapers
                    .get(&output.name)
                    .is_some_and(|path| std::path::Path::new(path).is_file())
        })
}

/// True when output detection only produced its `*` fallback (or nothing).
/// This is common during login before the compositor is ready.
fn outputs_are_unknown(outputs: &[MonitorOutput]) -> bool {
    outputs.is_empty() || (outputs.len() == 1 && outputs[0].name == "*")
}

pub(crate) fn is_static_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            crate::scanner::IMAGE_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
        })
        .unwrap_or(false)
}

fn spectrum_color_picker(
    hex: &str,
    fallback: [u8; 3],
) -> cosmic::widget::color_picker::ColorPickerModel {
    let rgb = crate::config::parse_hex_color(hex).unwrap_or(fallback);
    let color = cosmic::iced::Color::from_rgb8(rgb[0], rgb[1], rgb[2]);
    cosmic::widget::color_picker::ColorPickerModel::new("Hex", "RGB", Some(color), Some(color))
}

pub(crate) fn iced_color_to_hex(color: cosmic::iced::Color) -> String {
    let [red, green, blue, _] = color.into_rgba8();
    format!("#{red:02X}{green:02X}{blue:02X}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Library,
    Explore,
    Monitors,
    Effects,
    Settings,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsCategory {
    #[default]
    General,
    Engine,
    Energy,
    Hud,
    Rotation,
    Appearance,
}

impl SettingsCategory {
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Engine,
        Self::Energy,
        Self::Hud,
        Self::Rotation,
        Self::Appearance,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EffectsTab {
    #[default]
    Parallax,
    Spectrum,
    Lyrics,
    Diagnostics,
}

impl EffectsTab {
    pub const ALL: [Self; 4] = [Self::Parallax, Self::Spectrum, Self::Lyrics, Self::Diagnostics];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EffectsDepthStatus {
    #[default]
    Idle,
    ModelMissing,
    Generating,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectsParallaxStatus {
    Disabled,
    Unsupported,
    NoImage,
    ModelMissing,
    Generating,
    Ready,
    Paused,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EffectsModelStatus {
    Absent,
    Downloading {
        downloaded: u64,
        total: Option<u64>,
        percent: f32,
    },
    Ready,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    #[default]
    All,
    Live,
    Static,
    Downloaded,
    Favorites,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibrarySort {
    #[default]
    Newest,
    Oldest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavMode {
    Wide,
    Rail,
    Tabs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarPopover {
    Details,
    Monitors,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum Message {
    Noop,
    SelectPage(nav_bar::Id),
    SelectSettingsCategory(SettingsCategory),
    SelectEffectsTab(EffectsTab),
    SelectLibraryFilter(LibraryFilter),
    LoadMoreLibraryWallpapers,
    ToggleFavorite(PathBuf),
    ToggleLibrarySort,
    SelectLibrarySort(LibrarySort),
    SetLanguage(crate::i18n::Language),
    SidebarHover {
        page: Page,
        hovered: bool,
    },
    SelectOutput(String),
    SelectHwdec(String),
    SelectGpuPreference(String),
    SelectBackendPreference(BackendPreference),
    ToggleParallax(bool),
    SwitchToParallax,
    DismissEffectsSwitchConfirm,
    ToggleParallaxAutoPause(bool),
    ToggleEffectsDiagnostics,
    ToggleDepthModelDetails,
    SetParallaxStrength(f32),
    DownloadDepthModel,
    CancelDepthModelDownload,
    DepthModelProgress {
        downloaded: u64,
        total: Option<u64>,
        percent: f32,
    },
    DepthModelDownloaded(Result<PathBuf, String>),
    DeleteDepthModel,
    RestartEffects,
    RestartEffectsAfterApply,
    OpenEffectsLog,
    ToggleSpectrum(bool),
    ToggleLyrics(bool),
    SwitchToLyrics,
    ToggleLyricsAutoPause(bool),
    SetLyricsSize(f32),
    SetLyricsWidth(u32),
    SetLyricsPosition { x: f32, y: f32 },
    SetLyricsOffset(i32),
    SetSpectrumBars(u32),
    SetSpectrumHeight(u32),
    SetSpectrumAlpha(f32),
    SetSpectrumColorMode(crate::config::SpectrumColorMode),
    SetSpectrumPosition(crate::config::SpectrumPosition),
    SetSpectrumStyle(crate::config::SpectrumStyle),
    SetSpectrumBarWidth(u32),
    ToggleSpectrumGlow(bool),
    ToggleSpectrumAutoPause(bool),
    ToggleSpectrumIdleAnimation(bool),
    SpectrumColor1Update(cosmic::widget::color_picker::ColorPickerUpdate),
    SpectrumColor2Update(cosmic::widget::color_picker::ColorPickerUpdate),
    EffectsSyncDue(u64),
    DepthMapGenerated {
        source: PathBuf,
        result: Result<PathBuf, String>,
    },
    ToggleRotation(bool),
    SetRotationPerMonitor(bool),
    ToggleRotationOnlyFavorites(bool),
    SelectRotationMediaFilter(RotationMediaFilter),
    StartFavoritesRotation,
    NavigateToPage(Page),
    SelectInterval(u64),
    CustomIntervalChanged(String),
    ApplyCustomInterval,
    SelectRotationOrder(String),
    TogglePauseOnBattery(bool),
    ChangeVolume(u8),
    VolumeDebounceTick,
    HideExploreSubtitle,
    ApplyWallpaper {
        video_path: PathBuf,
        output: String,
    },
    EngineApplyFinished {
        token: u64,
        video_path: PathBuf,
        output: String,
        result: Result<u32, String>,
    },
    EngineStopFinished {
        output: Option<String>,
    },
    EnginePauseFinished(bool),
    EnginePauseTargetFinished {
        target: String,
        success: bool,
        states: std::collections::HashMap<String, Option<bool>>,
    },
    PlaybackRefreshTick,
    PlaybackStatesUpdated(std::collections::HashMap<String, Option<bool>>),
    WindowGeometryChanged {
        window: cosmic::iced::window::Id,
        size: cosmic::iced::Size,
        position: Option<cosmic::iced::Point>,
    },
    WindowMoved {
        window: cosmic::iced::window::Id,
        position: cosmic::iced::Point,
    },
    WindowGeometrySave,
    ToggleBarPopover(BarPopover),
    CloseBarPopover,
    NiriOverviewChanged(bool),
    SmartPauseStateChanged {
        game: bool,
        locked: bool,
    },
    CopyNiriRule,
    CopyNiriWindowRule,
    CopyNiriShortcuts,
    CopyNiriAutostart,
    SetDmsUnderlay(bool),
    GnomeApplyFinished {
        video_path: PathBuf,
        output: String,
        token: u64,
        result: Result<(), String>,
    },
    KdeApplyFinished {
        video_path: PathBuf,
        output: String,
        token: u64,
        fresh_install: bool,
        result: Result<(), String>,
    },
    KdeRetryApply {
        video_path: PathBuf,
        output: String,
        token: u64,
    },
    OpenKdePluginPage,
    KdePluginInstalled(Result<(), String>),
    KdePauseApplied {
        output: String,
        paused: bool,
        success: bool,
    },
    HudAssetsTick,
    StopWallpaper(Option<String>),
    TogglePause,
    SetPlaybackPaused { paused: bool, output: String },
    GnomeManualPauseApplied { paused: bool, output: String, success: bool },
    GnomeRuntimeTick,
    GnomeRuntimeUpdated(Result<(), String>),
    TogglePauseTarget(String),
    SelectScaling {
        output: String,
        scaling: String,
    },
    ToggleAutostart(bool),
    ToggleAutoTheme(bool),
    ToggleAutoDark(bool),
    SelectThemeMode(crate::config::ThemeMode),
    ToggleMute(bool),
    ToggleMuteOnMedia(bool),
    CheckExternalMedia,
    ExternalMediaState(Option<bool>),
    ToggleSmartPause(bool),
    ToggleAutoPause(bool),
    SelectAutoPauseMode(crate::config::AutoPauseMode),
    ToggleKeepRunningOnClose(bool),
    RemoveFolder(String),
    RefreshLibrary,
    ThumbnailGenerated {
        video_path: PathBuf,
        thumb_path: PathBuf,
    },
    ThumbnailReadyAndApply {
        video_path: PathBuf,
        thumb_path: PathBuf,
        output: String,
    },
    SearchChanged(String),
    RotationTick,
    HotplugTick,
    SmartPauseTick,
    OcclusionTick,
    BatteryTick,
    GameModeChanged(bool),
    BatteryStateChanged(Option<bool>),
    OutputsUpdated(Vec<MonitorOutput>),
    ChooseWallpaperForOutput(String),
    IdentifyOutput(String),
    ReorderOutputs {
        from: String,
        to: String,
    },
    TopologyEngineFinished {
        outputs: usize,
        result: Result<(), String>,
    },
    EngineMaintenanceFinished(Result<(), String>),
    PlayerReconcileFinished(Result<(), String>),
    PickVideoFile,
    PickFolder,
    FileSelected(Option<PathBuf>),
    FolderSelected(Option<PathBuf>),
    FilesDropped(Vec<PathBuf>),
    OpenGitHub,
    OpenYouTube,
    OpenPayPal,
    OpenUrl(String),
    ContributorsLoaded(Result<Vec<crate::online::contributors::Contributor>, String>),
    ContributorsAvatarsLoaded(Vec<Option<crate::online::contributors::AvatarHandle>>),
    TrayAction(crate::tray::TrayAction),
    ShowMainWindow,
    WindowCloseRequested(cosmic::iced::window::Id),
    WindowClosed(cosmic::iced::window::Id),
    WindowFocused(cosmic::iced::window::Id),
    NextWallpaper,
    PrevWallpaper,
    QuitApp,
    SelectExploreSource(OnlineSource),
    FetchOnlineWallpapers(OnlineSource),
    OnlineWallpapersFetched(Result<(OnlineSource, Vec<OnlineWallpaperItem>), String>),
    LiveWallpapers4FreeFetched(Result<LiveWallpapers4FreePage, String>),
    LoadMoreOnlineWallpapers,
    OnlineMoreWallpapersFetched(Result<(OnlineSource, Vec<OnlineWallpaperItem>), String>),
    LiveWallpapers4FreeMoreFetched(Result<LiveWallpapers4FreePage, String>),
    SelectMotionbgsCategory(String),
    SelectMotionbgsResolution(String),
    MotionbgsSearchChanged(String),
    SubmitMotionbgsSearch,
    ClearMotionbgsSearch,
    LiveWallpapers4FreeCategoryChanged(usize),
    LiveWallpapers4FreeResolutionChanged(usize),
    LiveWallpapers4FreeSearchChanged(String),
    SubmitLiveWallpapers4FreeSearch,
    ClearLiveWallpapers4FreeSearch,
    SelectWallhavenCategory(String),
    SelectWallhavenSorting(String),
    SelectWallhavenResolution(String),
    WallhavenSearchChanged(String),
    SubmitWallhavenSearch,
    ClearWallhavenSearch,
    MinimalisticSearchChanged(String),
    ClearMinimalisticSearch,
    /// Unified search across every online catalogue.
    UnifiedSearchChanged(String),
    SubmitUnifiedSearch,
    ClearUnifiedSearch,
    UnifiedSearchFetched {
        token: u64,
        result: Result<crate::online::UnifiedSearchPage, String>,
    },
    UnifiedSearchPartial {
        token: u64,
        page: crate::online::UnifiedSearchPage,
        completed: usize,
        total: usize,
    },
    UnifiedMoreFetched {
        token: u64,
        page: u32,
        result: Result<crate::online::UnifiedSearchPage, String>,
    },
    UnifiedMediaChanged(MediaFilter),
    SelectUnifiedSourceFilter(Option<OnlineSource>),
    UnifiedCategoryChanged(Option<CategoryFilter>),
    UnifiedResolutionChanged(Option<ResolutionFilter>),
    DownloadOnlineWallpaper {
        item: OnlineWallpaperItem,
        auto_apply: bool,
    },
    CancelOnlineDownload(String),
    DownloadProgressUpdated {
        id: String,
        downloaded: u64,
        total: Option<u64>,
        percent: f32,
    },
    OnlineWallpaperDownloaded {
        id: String,
        path: PathBuf,
        auto_apply: bool,
    },
    OnlineWallpaperDownloadFailed {
        id: String,
        error: String,
    },
    OnlineThumbLoaded {
        id: String,
        path: PathBuf,
    },
    OnlineThumbFailed {
        id: String,
    },
    ApplyDownloadedOnlineWallpaper(PathBuf),
    RemoveWallpaperFromLibrary(PathBuf),
    DeleteDownloadedWallpaper(PathBuf),
    ExpireNotice(u64),
    DismissNotice,
    NoticeAction(Box<Message>),
    OpenWallpapersFolder,
    ShowInFileManager(PathBuf),
    CheckForUpdates {
        user_initiated: bool,
    },
    ShowUpdateDialog,
    DismissUpdateDialog,
    UpdateCheckResult {
        result: Result<crate::online::updater::ReleaseInfo, String>,
        user_initiated: bool,
    },
    PerformGuiUpdate {
        download_url: String,
        checksum_url: String,
        version: String,
    },
    GuiUpdateProgress {
        downloaded: u64,
        total: Option<u64>,
    },
    GuiUpdateResult(Result<(String, String), String>),
    RestartApp,
    OpenQuickSwitcher,
    CloseQuickSwitcher,
    ToggleQuickSwitcher,
    SwitcherPrev,
    SwitcherNext,
    SwitcherPrevCol,
    SwitcherNextCol,
    SwitcherSelect(usize),
    SwitcherApply,
    SwitcherApplyIndex(usize),
    SwitcherNoop,
    SwitcherTogglePause,
    SwitcherToggleFavorite,
    SwitcherKeyPressed {
        window: cosmic::iced::window::Id,
        key: cosmic::iced::keyboard::Key,
    },
    SwitcherUnfocused(cosmic::iced::window::Id),
    SwitcherWheelScrolled {
        window: cosmic::iced::window::Id,
        delta: cosmic::iced::mouse::ScrollDelta,
    },
    SwitcherMouseClicked(cosmic::iced::window::Id),
    SwitcherCursorMoved {
        window: cosmic::iced::window::Id,
        position: cosmic::iced::Point,
    },
    SwitcherCursorLeft(cosmic::iced::window::Id),
    SwitcherResized {
        window: cosmic::iced::window::Id,
        size: cosmic::iced::Size,
        position: Option<cosmic::iced::Point>,
    },
    SwitcherEdgeScrollTick,
    SwitcherCinematicHover(Option<i32>),
    SwitcherCinematicLeave(i32),
    SwitcherClassicHover(Option<i32>),
    SwitcherClassicLeave(i32),
    SwitcherAnimTick,
    SelectTrayClickAction(String),
    ToggleSwitcherOnlyFavorites(bool),
    SelectSwitcherPosition(String),
    SelectSwitcherStyle(crate::config::SwitcherStyle),
    CopySwitcherCommand,
    InstallGnomePlugin,
    GnomePluginInstalled(Result<(), String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available {
        latest_tag: String,
        notes: String,
        download_url: Option<String>,
        checksum_url: Option<String>,
    },
    Downloading {
        downloaded: u64,
        total: Option<u64>,
    },
    UpdatedSuccess {
        new_version: String,
    },
    Error(String),
}

fn handle_window_events(
    event: cosmic::iced::Event,
    _status: cosmic::iced::event::Status,
    window: cosmic::iced::window::Id,
) -> Option<Message> {
    match event {
        cosmic::iced::Event::Window(cosmic::iced::window::Event::FileDropped(paths)) => {
            Some(Message::FilesDropped(paths))
        }
        cosmic::iced::Event::Window(cosmic::iced::window::Event::CloseRequested) => {
            Some(Message::WindowCloseRequested(window))
        }
        cosmic::iced::Event::Window(cosmic::iced::window::Event::Closed) => {
            Some(Message::WindowClosed(window))
        }
        cosmic::iced::Event::Window(cosmic::iced::window::Event::Focused) => {
            Some(Message::WindowFocused(window))
        }
        cosmic::iced::Event::Window(cosmic::iced::window::Event::Unfocused) => {
            Some(Message::SwitcherUnfocused(window))
        }
        cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::ButtonPressed(
            cosmic::iced::mouse::Button::Left,
        )) => Some(Message::SwitcherMouseClicked(window)),
        cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::CursorMoved { position }) => {
            Some(Message::SwitcherCursorMoved { window, position })
        }
        cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::CursorLeft) => {
            Some(Message::SwitcherCursorLeft(window))
        }
        cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::WheelScrolled { delta }) => {
            Some(Message::SwitcherWheelScrolled { window, delta })
        }
        cosmic::iced::Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
            key, ..
        }) => Some(Message::SwitcherKeyPressed { window, key }),
        cosmic::iced::Event::Window(cosmic::iced::window::Event::Resized(size)) => {
            Some(Message::WindowGeometryChanged {
                window,
                size,
                position: None,
            })
        }
        cosmic::iced::Event::Window(cosmic::iced::window::Event::Moved(position)) => {
            Some(Message::WindowMoved { window, position })
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Default)]
pub struct AuraFlags {
    pub hidden: bool,
    pub action: Option<String>,
    pub args: Vec<String>,
}

impl cosmic::app::CosmicFlags for AuraFlags {
    type SubCommand = String;
    type Args = Vec<String>;

    fn action(&self) -> Option<&Self::SubCommand> {
        self.action.as_ref()
    }

    fn args(&self) -> Vec<&str> {
        self.args.iter().map(|s| s.as_str()).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EffectsSwitchConfirm {
    Parallax,
    Lyrics,
}

/// One in-app notice. Only one is ever rendered so quick actions cannot stack
/// messages on top of each other.
struct Notice {
    text: String,
    action: Option<(String, Message)>,
    /// Errors and actionable prompts are not replaced by routine feedback.
    critical: bool,
}

pub struct AuraApp {
    pub(crate) core: Core,
    pub(crate) nav: nav_bar::Model,
    pub(crate) active_page: Page,
    sidebar_hovered_page: Option<Page>,
    pub(crate) selected_settings_category: SettingsCategory,
    pub(crate) settings_scroll_id: cosmic::widget::Id,
    pub(crate) selected_effects_tab: EffectsTab,
    pub(crate) effects_scroll_id: cosmic::widget::Id,
    pub(crate) library_scroll_id: cosmic::widget::Id,
    pub(crate) explore_scroll_id: cosmic::widget::Id,
    pub(crate) config: Config,
    pub(crate) language: crate::i18n::Language,
    pub(crate) engine: Arc<Mutex<WallpaperEngine>>,
    pub(crate) engine_op_lock: Arc<tokio::sync::Mutex<()>>,
    player_reconcile_failures: u32,
    player_reconcile_after: Option<Instant>,
    player_reconcile_in_flight: bool,
    pub(crate) effects_manager: crate::effects::EffectsManager,
    pub(crate) effects_depth_status: EffectsDepthStatus,
    pub(crate) effects_model_status: EffectsModelStatus,
    pub(crate) effects_renderer_status: crate::effects::EffectsStatus,
    pub(crate) effects_parallax_paused_outputs: std::collections::HashSet<String>,
    pub(crate) effects_diagnostics_expanded: bool,
    pub(crate) effects_model_details_expanded: bool,
    pub(crate) spectrum_color1_picker: cosmic::widget::color_picker::ColorPickerModel,
    pub(crate) spectrum_color2_picker: cosmic::widget::color_picker::ColorPickerModel,
    effects_sync_token: u64,
    depth_model_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    depth_generation_pending: std::collections::HashSet<PathBuf>,
    depth_generation_failed: std::collections::HashSet<PathBuf>,
    pub(crate) outputs: Vec<MonitorOutput>,
    pub(crate) selected_output: String,
    pub(crate) videos: Vec<VideoItem>,
    pub(crate) search_query: String,
    pub(crate) autostart_active: bool,
    pub(crate) pending_volume: Option<u8>,
    pending_volume_updated_at: Option<Instant>,
    pub(crate) external_media_playing: bool,
    pub(crate) gnome_sync_in_flight: bool,
    pub(crate) gnome_apply_tokens: std::collections::HashMap<String, u64>,
    pub(crate) kde_apply_tokens: std::collections::HashMap<String, u64>,
    pub(crate) kde_plugin_installing: bool,
    notice: Option<Notice>,
    notice_token: u64,
    pub(crate) is_paused: bool,
    pub(crate) output_pause_states: std::collections::HashMap<String, Option<bool>>,
    pub(crate) manual_paused_outputs: std::collections::HashSet<String>,
    pub(crate) is_paused_by_smart: bool,
    pub(crate) is_paused_by_occlusion: std::collections::HashSet<String>,
    /// Outputs where the user manually resumed playback while auto-pause had
    /// them paused. The override lasts until the window layout changes.
    pub(crate) auto_pause_overrides: std::collections::HashSet<String>,
    pub(crate) last_occlusion_revision: u64,
    pub(crate) is_paused_by_battery: bool,
    pub(crate) is_paused_by_overview: bool,
    pub(crate) is_paused_by_locked: bool,
    pub(crate) is_manual_pause: bool,
    pub(crate) pending_applies: u32,
    pub(crate) apply_token: u64,
    pub(crate) bar_popover: Option<BarPopover>,
    pub(crate) window_width: f32,
    pub(crate) window_height: f32,
    pub(crate) last_geometry_save: Option<Instant>,
    pub(crate) integration: crate::engine::integration::IntegrationInfo,
    pub(crate) tray_controller: crate::tray::TrayController,
    pub(crate) is_window_open: bool,
    pub(crate) explore_source: OnlineSource,
    pub(crate) motionbgs_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) motionbgs_page: u32,
    pub(crate) motionbgs_category: String,
    pub(crate) motionbgs_resolution: String,
    pub(crate) motionbgs_search: String,
    pub(crate) lively_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) lively_page: u32,
    pub(crate) desktophut_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) desktophut_page: u32,
    pub(crate) moewalls_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) moewalls_page: u32,
    pub(crate) wallpaperwaifu_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) wallpaperwaifu_page: u32,
    pub(crate) unified_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) unified_page: u32,
    pub(crate) unified_visible: usize,
    pub(crate) unified_search: String,
    pub(crate) unified_has_more: bool,
    pub(crate) unified_source_filter: Option<OnlineSource>,
    pub(crate) unified_category: Option<CategoryFilter>,
    pub(crate) unified_resolution: Option<ResolutionFilter>,
    pub(crate) unified_media: MediaFilter,
    unified_request_token: u64,
    pub(crate) unified_skipped: Vec<OnlineSource>,
    pub(crate) unified_errors: Vec<String>,
    pub(crate) unified_progress: Option<(usize, usize)>,
    pub(crate) unified_subtitle_visible: bool,
    pub(crate) livewallpapers4free_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) livewallpapers4free_page: u32,
    pub(crate) livewallpapers4free_category: String,
    pub(crate) livewallpapers4free_resolution: String,
    pub(crate) livewallpapers4free_search: String,
    pub(crate) livewallpapers4free_has_more: bool,
    pub(crate) bing_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) wallhaven_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) minimalistic_all_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) minimalistic_wallpapers: Vec<OnlineWallpaperItem>,
    pub(crate) minimalistic_search: String,
    pub(crate) minimalistic_page: usize,
    pub(crate) explore_loading: bool,
    pub(crate) explore_loading_more: bool,
    pub(crate) explore_error: Option<String>,
    pub(crate) downloading_online_ids: std::collections::HashSet<String>,
    pub(crate) download_progress: std::collections::HashMap<String, (u64, Option<u64>, f32)>,
    pub(crate) download_cancels:
        std::collections::HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(crate) online_thumbs: std::collections::HashMap<String, PathBuf>,
    pub(crate) online_thumb_failures: std::collections::HashSet<String>,
    pub(crate) http_client: reqwest::Client,
    pub(crate) contributors: crate::online::contributors::ContributorsState,
    pub(crate) bing_page: u32,
    pub(crate) wallhaven_page: u32,
    pub(crate) wallhaven_category: String,
    pub(crate) wallhaven_sorting: String,
    pub(crate) wallhaven_resolution: String,
    pub(crate) wallhaven_search: String,
    pub(crate) library_filter: LibraryFilter,
    pub(crate) library_sort: LibrarySort,
    pub(crate) library_limit: usize,
    pub(crate) favorites_set: std::collections::HashSet<String>,
    pub(crate) category_counts: (usize, usize, usize, usize, usize),
    pub(crate) update_status: UpdateStatus,
    update_dialog_open: bool,
    update_dialog_shown_tag: Option<String>,
    effects_switch_confirm: Option<EffectsSwitchConfirm>,
    pub(crate) updated_binary: Option<PathBuf>,
    pub(crate) pending_auto_apply_id: Option<String>,
    pub(crate) last_update_check: Option<Instant>,
    pub(crate) switcher_window_id: Option<cosmic::iced::window::Id>,
    pub(crate) closing_switcher_window_id: Option<cosmic::iced::window::Id>,
    pub(crate) switcher_index: usize,
    pub(crate) custom_interval_input: String,
    pub(crate) switcher_scroll_accum: f32,
    pub(crate) switcher_last_scroll: Option<Instant>,
    pub(crate) switcher_last_event_time: Option<Instant>,
    pub(crate) switcher_window_width: f32,
    pub(crate) switcher_window_height: f32,
    pub(crate) switcher_cursor_position: Option<cosmic::iced::Point>,
    pub(crate) switcher_edge_scroll_dir: i8,
    pub(crate) switcher_last_edge_scroll: Option<Instant>,
    pub(crate) switcher_active_output: Option<String>,
    pub(crate) switcher_cinematic_hover: Option<i32>,
    pub(crate) switcher_cinematic_animating: bool,
    pub(crate) switcher_cinematic_scales: [f32; 7],
    pub(crate) switcher_cinematic_slide: f32,
    pub(crate) switcher_honeycomb_hover: Option<usize>,
    pub(crate) switcher_honeycomb_animating: bool,
    pub(crate) switcher_honeycomb_cam_x: Option<f32>,
    pub(crate) switcher_classic_hover: Option<i32>,
    pub(crate) switcher_classic_animating: bool,
    pub(crate) switcher_classic_scales: [f32; 5],
    pub(crate) switcher_classic_slide: f32,
}

impl AuraApp {
    pub(crate) fn backend(&self) -> Backend {
        Backend::detect(self.config.backend)
    }

    pub(crate) fn desktop_environment(&self) -> DesktopEnvironment {
        DesktopEnvironment::detect()
    }

    /// Lyrics drawn by `aura-effects` as a layer-shell surface (everywhere
    /// except GNOME, where the Shell component owns the overlay).
    fn layer_lyrics_active(&self) -> bool {
        self.config.lyrics_enabled
            && self.desktop_environment() != DesktopEnvironment::Gnome
            && crate::effects::layer_shell_supported()
    }

    /// Best image source for accent extraction: the generated thumbnail when
    /// available, otherwise the wallpaper itself for static images.
    fn wallpaper_theme_source(&self, wallpaper: &Path) -> PathBuf {
        self.videos
            .iter()
            .find(|item| item.path.as_path() == wallpaper)
            .and_then(|item| item.thumb_path.as_ref())
            .filter(|thumb| thumb.is_file())
            .cloned()
            .unwrap_or_else(|| wallpaper.to_path_buf())
    }

    fn current_wallpaper_theme_source(&self) -> Option<PathBuf> {
        self.config
            .current
            .as_ref()
            .map(|current| self.wallpaper_theme_source(Path::new(current)))
    }

    /// Styles Aura itself with the wallpaper accent. This is independent of
    /// the desktop environment and never changes system settings.
    fn app_accent_task(&self, source: &Path) -> Task<cosmic::Action<Message>> {
        if !self.config.auto_theme {
            return Task::none();
        }
        let Some(palette) = crate::theme::palette::extract_palette(source) else {
            return Task::none();
        };
        let dark = match self.config.theme_mode {
            crate::config::ThemeMode::Dark => Some(true),
            crate::config::ThemeMode::Light => Some(false),
            crate::config::ThemeMode::Auto => Some(palette.is_dark),
            crate::config::ThemeMode::Manual => None,
        };
        cosmic::command::set_theme(crate::theme::palette::app_theme_with_accent_mode(
            palette.dominant_color,
            dark,
        ))
    }

    fn reset_app_theme_task(&self) -> Task<cosmic::Action<Message>> {
        cosmic::command::set_theme(cosmic::theme::system_preference())
    }

    fn current_app_accent_task(&self) -> Task<cosmic::Action<Message>> {
        let Some(source) = self.current_wallpaper_theme_source() else {
            return Task::none();
        };
        self.app_accent_task(&source)
    }

    /// Applies wallpaper-driven appearance. The COSMIC system accent is only
    /// written on COSMIC; Aura's own theme is updated everywhere.
    fn apply_wallpaper_theme(&self, wallpaper: &Path) -> Task<cosmic::Action<Message>> {
        let source = self.wallpaper_theme_source(wallpaper);
        if self.config.auto_theme || self.config.theme_mode != crate::config::ThemeMode::Manual {
            match self.desktop_environment() {
                DesktopEnvironment::Cosmic => {
                    crate::theme::apply_cosmic_theme(
                        &source,
                        self.config.auto_theme,
                        self.config.theme_mode,
                        true,
                    );
                }
                DesktopEnvironment::Niri => {
                    crate::engine::integration::sync_dms_appearance(
                        &source,
                        self.config.auto_theme,
                        self.config.theme_mode,
                    );
                }
                DesktopEnvironment::Gnome => {
                    let dark = match self.config.theme_mode {
                        crate::config::ThemeMode::Dark => Some(true),
                        crate::config::ThemeMode::Light => Some(false),
                        crate::config::ThemeMode::Auto => {
                            crate::theme::palette::extract_palette(&source)
                                .map(|palette| palette.is_dark)
                        }
                        crate::config::ThemeMode::Manual => None,
                    };
                    if let Some(dark) = dark {
                        crate::theme::palette::apply_gnome_mode(dark);
                    }
                }
                _ => {}
            }
        }
        if self.config.auto_theme {
            self.app_accent_task(&source)
        } else {
            self.reset_app_theme_task()
        }
    }

    fn apply_current_wallpaper_theme(&self) -> Task<cosmic::Action<Message>> {
        let Some(source) = self.current_wallpaper_theme_source() else {
            return self.reset_app_theme_task();
        };
        self.apply_wallpaper_theme(&source)
    }

    /// True when wallpaper playback is owned by mpvpaper rather than by the
    /// desktop shell. Static mode on compositors without a native image API
    /// still uses mpvpaper to display a poster.
    pub(crate) fn uses_mpvpaper(&self) -> bool {
        !self
            .backend()
            .uses_desktop_shell_on(self.desktop_environment())
    }

    /// Compositors where Aura can derive window coverage instead of relying
    /// on `mpvpaper -p` frame callbacks.
    pub(crate) fn occlusion_watcher_supported(&self) -> bool {
        matches!(
            self.desktop_environment(),
            crate::engine::DesktopEnvironment::Cosmic
                | crate::engine::DesktopEnvironment::Niri
                | crate::engine::DesktopEnvironment::Kde
        )
    }

    /// Device-scale bucket for HUD assets. Plasma/COSMIC commonly report 1x on
    /// 1080p monitors and 1.5x/2x on HiDPI panels; generating a 2x master and
    /// scaling it down keeps text-free artwork crisp without forcing every
    /// monitor into a 3x cache.
    pub(crate) fn hud_scale(&self) -> u8 {
        let selected = self
            .outputs
            .iter()
            .find(|output| output.name == self.selected_output)
            .or_else(|| self.outputs.iter().find(|output| output.is_primary))
            .or_else(|| self.outputs.first());
        match selected.map(|output| output.scale_percent) {
            Some(percent) if percent >= 250 => 3,
            Some(percent) if percent >= 150 => 2,
            _ => 1,
        }
    }

    fn nav_mode(&self) -> NavMode {
        if self.window_width >= 900.0 {
            NavMode::Wide
        } else if self.window_width >= 620.0 {
            NavMode::Rail
        } else {
            NavMode::Tabs
        }
    }

    fn nav_entries(&self) -> [(&'static str, &'static str, Page); 6] {
        [
            (
                "video-x-generic-symbolic",
                self.language.nav_library(),
                Page::Library,
            ),
            (
                "web-browser-symbolic",
                self.language.nav_explore(),
                Page::Explore,
            ),
            (
                "video-display-symbolic",
                self.language.nav_monitors(),
                Page::Monitors,
            ),
            ("fire-symbolic", self.language.nav_effects(), Page::Effects),
            (
                "preferences-system-symbolic",
                self.language.nav_settings(),
                Page::Settings,
            ),
            (
                "help-about-symbolic",
                self.language.nav_about(),
                Page::About,
            ),
        ]
    }

    fn sidebar_item(&self, label: &'static str, page: Page) -> Element<'_, Message> {
        let selected = self.active_page == page;
        let hovered = self.sidebar_hovered_page == Some(page);
        let svg = match page {
            Page::Library => include_str!("../resources/icons/sidebar/library-big.svg"),
            Page::Explore => include_str!("../resources/icons/sidebar/search.svg"),
            Page::Monitors => include_str!("../resources/icons/sidebar/monitor.svg"),
            Page::Effects => include_str!("../resources/icons/sidebar/sparkles.svg"),
            Page::Settings => include_str!("../resources/icons/sidebar/settings.svg"),
            Page::About => include_str!("../resources/icons/sidebar/info.svg"),
        };
        let theme = cosmic::theme::active();
        let foreground = theme.cosmic().on_bg_color();
        let text_color =
            cosmic::iced::Color::from_rgb(foreground.red, foreground.green, foreground.blue);
        let background = theme.cosmic().bg_color();
        let muted_color = cosmic::iced::Color::from_rgb(
            foreground.red * 0.58 + background.red * 0.42,
            foreground.green * 0.58 + background.green * 0.42,
            foreground.blue * 0.58 + background.blue * 0.42,
        );
        let label_color = if selected || hovered { text_color } else { muted_color };
        let icon_color: cosmic::iced::Color = if selected {
            theme.cosmic().accent.base.into()
        } else if hovered {
            text_color
        } else {
            muted_color
        };
        let text_font = cosmic::font::Font {
            weight: if selected {
                cosmic::iced::font::Weight::Medium
            } else {
                cosmic::iced::font::Weight::Normal
            },
            ..cosmic::font::default()
        };
        let icon = widget::svg(widget::svg::Handle::from_memory(svg.as_bytes()))
            .class(cosmic::theme::Svg::custom(move |_| widget::svg::Style {
                color: Some(icon_color),
            }))
            .width(Length::Fixed(23.0))
            .height(Length::Fixed(23.0));
        let content = widget::column::with_capacity(2)
            .spacing(4)
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .push(icon)
            .push(
                widget::text::caption(label)
                    .size(12.5)
                    .font(text_font)
                    .class(cosmic::theme::Text::Color(label_color))
                    .align_x(cosmic::iced::alignment::Horizontal::Center)
                    .width(Length::Fill),
            );
        let button = widget::button::custom(content)
            .class(cosmic::theme::Button::Custom {
                active: Box::new(move |_, theme| {
                    let mut style = widget::button::Style::new();
                    if selected {
                        let accent = theme.cosmic().accent.base;
                        style.background = Some(cosmic::iced::Background::Color(
                            cosmic::iced::Color::from_rgba(
                                accent.red,
                                accent.green,
                                accent.blue,
                                0.13,
                            ),
                        ));
                    }
                    style.border_radius = cosmic::iced::border::Radius::from(
                        theme.cosmic().corner_radii.radius_m,
                    );
                    style
                }),
                disabled: Box::new(|_| widget::button::Style::new()),
                hovered: Box::new(|_, theme| {
                    let mut style = widget::button::Style::new();
                    let color = theme.cosmic().icon_button.hover;
                    style.background = Some(cosmic::iced::Background::Color(
                        cosmic::iced::Color::from_rgba(
                            color.red,
                            color.green,
                            color.blue,
                            color.alpha,
                        ),
                    ));
                    style.border_radius = cosmic::iced::border::Radius::from(
                        theme.cosmic().corner_radii.radius_m,
                    );
                    style
                }),
                pressed: Box::new(|_, theme| {
                    let mut style = widget::button::Style::new();
                    let color = theme.cosmic().icon_button.pressed;
                    style.background = Some(cosmic::iced::Background::Color(
                        cosmic::iced::Color::from_rgba(
                            color.red,
                            color.green,
                            color.blue,
                            color.alpha,
                        ),
                    ));
                    style.border_radius = cosmic::iced::border::Radius::from(
                        theme.cosmic().corner_radii.radius_m,
                    );
                    style
                }),
            })
            .width(Length::Fill)
            .on_press(Message::NavigateToPage(page));
        widget::mouse_area(button)
            .on_enter(Message::SidebarHover {
                page,
                hovered: true,
            })
            .on_exit(Message::SidebarHover {
                page,
                hovered: false,
            })
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let mut entries = widget::column::with_capacity(7)
            .spacing(8)
            .width(Length::Fill);
        for (_, label, page) in self.nav_entries() {
            if page != Page::Settings {
                entries = entries.push(self.sidebar_item(label, page));
            }
        }
        let settings = self.sidebar_item(self.language.nav_settings(), Page::Settings);
        widget::container(
            widget::column::with_capacity(2)
                .spacing(10)
                .padding(8)
                .width(Length::Fill)
                .height(Length::Fill)
                .push(
                    widget::scrollable(entries)
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .push(settings),
        )
        .class(cosmic::theme::Container::Card)
        .width(Length::Fixed(86.0))
        .height(Length::Fill)
        .into()
    }

    fn view_nav_tabs(&self) -> Element<'_, Message> {
        // Full labels need roughly 620 px after paddings. Below that, icons
        // keep seven destinations within a 360 px window without clipping.
        let show_labels = self.window_width >= 700.0;
        let mut tabs = widget::row::with_capacity(7).spacing(3).width(Length::Fill);
        for (icon, label, page) in self.nav_entries() {
            let selected = self.active_page == page;
            if show_labels {
                let button = if selected {
                    widget::button::suggested(label)
                } else {
                    widget::button::standard(label)
                }
                .leading_icon(widget::icon::from_name(icon));
                tabs = tabs.push(
                    button
                        .on_press(Message::NavigateToPage(page))
                        .width(Length::Fill),
                );
            } else {
                tabs = tabs.push(
                    widget::button::icon(widget::icon::from_name(icon))
                        .selected(selected)
                        .on_press(Message::NavigateToPage(page))
                        .width(Length::Fill),
                );
            }
        }
        widget::container(tabs)
            .class(cosmic::theme::Container::Card)
            .padding(4)
            .width(Length::Fill)
            .into()
    }

    pub(crate) fn engine_guard(&self) -> std::sync::MutexGuard<'_, WallpaperEngine> {
        self.engine
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Non-blocking variant for UI-thread checks. A wallpaper apply keeps the
    /// engine locked while mpvpaper starts and presents its first frame, so
    /// waiting here would freeze the window for seconds. `None` means "unknown
    /// right now"; callers should assume the conservative answer.
    fn engine_try_guard(&self) -> Option<std::sync::MutexGuard<'_, WallpaperEngine>> {
        match self.engine.try_lock() {
            Ok(guard) => Some(guard),
            Err(std::sync::TryLockError::WouldBlock) => None,
            Err(std::sync::TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        }
    }

    fn output_is_running_now(&self, output: &str) -> Option<bool> {
        self.engine_try_guard()
            .map(|mut engine| engine.is_output_running(output))
    }

    /// Shows a single routine notice. Any previous routine notice is replaced
    /// so a burst of settings changes or wallpaper switches never stacks
    /// messages. Errors and actionable prompts are left untouched.
    pub(crate) fn notify(&mut self, text: impl Into<String>) -> Task<cosmic::Action<Message>> {
        if self.notice.as_ref().is_some_and(|notice| notice.critical) {
            return Task::none();
        }
        self.show_notice(text.into(), None, false)
    }

    /// Shows an error or warning. It replaces routine feedback and stays on
    /// screen longer so a rapid follow-up action cannot hide it.
    pub(crate) fn notify_error(
        &mut self,
        text: impl Into<String>,
    ) -> Task<cosmic::Action<Message>> {
        self.show_notice(text.into(), None, true)
    }

    pub(crate) fn notify_with_action(
        &mut self,
        text: impl Into<String>,
        action_label: impl Into<String>,
        action_msg: Message,
    ) -> Task<cosmic::Action<Message>> {
        self.show_notice(text.into(), Some((action_label.into(), action_msg)), true)
    }

    fn show_notice(
        &mut self,
        text: String,
        action: Option<(String, Message)>,
        critical: bool,
    ) -> Task<cosmic::Action<Message>> {
        self.notice_token = self.notice_token.wrapping_add(1);
        let token = self.notice_token;
        self.notice = Some(Notice {
            text,
            action,
            critical,
        });
        let duration = if critical {
            Duration::from_secs(15)
        } else {
            Duration::from_secs(5)
        };
        Task::perform(
            async move {
                tokio::time::sleep(duration).await;
                token
            },
            |token| cosmic::Action::App(Message::ExpireNotice(token)),
        )
    }

    pub(crate) fn set_status(&mut self, text: impl Into<String>) -> Task<cosmic::Action<Message>> {
        self.notify(text)
    }

    fn retire_redundant_wildcard(&self) -> Task<cosmic::Action<Message>> {
        let outputs: Vec<String> = self
            .outputs
            .iter()
            .map(|output| output.name.clone())
            .collect();
        if !self.uses_mpvpaper() || outputs.is_empty() || outputs.iter().any(|output| output == "*")
        {
            return Task::none();
        }
        let engine = Arc::clone(&self.engine);
        let engine_op_lock = Arc::clone(&self.engine_op_lock);
        Task::perform(
            async move {
                let _operation = engine_op_lock.lock().await;
                let _ = tokio::task::spawn_blocking(move || {
                    let mut engine = engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    engine.retire_redundant_wildcard(&outputs);
                })
                .await;
            },
            |_| cosmic::Action::None,
        )
    }

    pub(crate) fn finish_wallpaper_applied(
        &mut self,
        video_path: &std::path::Path,
        output: &str,
        path_str: &str,
    ) -> Task<cosmic::Action<Message>> {
        self.finish_wallpaper_applied_with(video_path, output, path_str)
    }

    fn refresh_unified_explore(&mut self) -> Task<cosmic::Action<Message>> {
        self.unified_request_token = self.unified_request_token.wrapping_add(1);
        let token = self.unified_request_token;
        self.unified_page = 1;
        self.unified_visible = UNIFIED_INITIAL_VISIBLE;
        self.unified_has_more = false;
        self.unified_skipped.clear();
        self.unified_errors.clear();
        self.unified_progress = Some((0, 0));
        self.explore_source = OnlineSource::Unified;
        self.explore_loading = true;
        self.explore_loading_more = false;
        self.explore_error = None;
        let client = self.http_client.clone();
        let query = if self.unified_search.trim().is_empty() {
            None
        } else {
            Some(self.unified_search.clone())
        };
        let filter = self.unified_source_filter;
        let category = self.unified_category;
        let resolution = self.unified_resolution;
        let media = self.unified_media;
        let wallhaven_sorting = self.wallhaven_sorting.clone();
        let stream = cosmic::iced::stream::channel(
            32,
            move |mut output: cosmic::iced::futures::channel::mpsc::Sender<
                cosmic::Action<Message>,
            >| async move {
                use cosmic::iced::futures::SinkExt;
                let (tx, mut rx) = tokio::sync::mpsc::channel(16);
                let handle = tokio::spawn(async move {
                    crate::online::fetch_unified_wallpapers_progressive(
                        &client,
                        1,
                        query.as_deref(),
                        filter,
                        category,
                        resolution,
                        media,
                        &wallhaven_sorting,
                        move |page, completed, total| {
                            let _ = tx.try_send((page, completed, total));
                        },
                    )
                    .await
                });
                while let Some((page, completed, total)) = rx.recv().await {
                    let _ = output
                        .send(cosmic::Action::App(Message::UnifiedSearchPartial {
                            token,
                            page,
                            completed,
                            total,
                        }))
                        .await;
                }
                let result = handle
                    .await
                    .unwrap_or_else(|error| Err(format!("Catalogue task failed: {error}")));
                let _ = output
                    .send(cosmic::Action::App(Message::UnifiedSearchFetched {
                        token,
                        result,
                    }))
                    .await;
            },
        );
        Task::batch([
            self.scroll_to_top(self.explore_scroll_id.clone()),
            cosmic::task::stream(stream),
        ])
    }

    fn needs_occlusion_watcher(&self) -> bool {
        let has_wallpapers = !self.config.wallpapers.is_empty();
        self.occlusion_watcher_supported()
            && ((has_wallpapers
                && ((self.config.auto_pause
                    && (self.uses_mpvpaper() || self.backend() == Backend::Kde))
                    || (self.config.parallax_enabled && self.config.parallax_auto_pause)
                    || (self.config.spectrum_enabled && self.config.spectrum_auto_pause)))
                || (self.layer_lyrics_active() && self.config.lyrics_auto_pause))
    }

    pub(crate) fn parallax_status_for(&self, output: &str) -> EffectsParallaxStatus {
        if !self.config.parallax_enabled {
            return EffectsParallaxStatus::Disabled;
        }
        if !crate::depth::cpu_supports_avx() || !crate::effects::renderer_supported() {
            return EffectsParallaxStatus::Unsupported;
        }
        let Some(path) = self.config.wallpaper_for(output).map(Path::new) else {
            return EffectsParallaxStatus::NoImage;
        };
        if !path.is_file() || !is_static_image(path) {
            return EffectsParallaxStatus::NoImage;
        }
        if matches!(
            self.effects_renderer_status,
            crate::effects::EffectsStatus::Failed(_)
        ) || self.depth_generation_failed.contains(path)
        {
            return EffectsParallaxStatus::Failed;
        }
        if !crate::depth::depth_map_is_valid(&crate::depth::depth_map_path(path)) {
            return if self.depth_generation_pending.contains(path) {
                EffectsParallaxStatus::Generating
            } else if !crate::depth::model_present() {
                EffectsParallaxStatus::ModelMissing
            } else {
                EffectsParallaxStatus::Generating
            };
        }
        if self.effects_parallax_paused_outputs.contains(output) {
            EffectsParallaxStatus::Paused
        } else {
            EffectsParallaxStatus::Ready
        }
    }

    fn sync_effects_renderer(&mut self) {
        if self.desktop_environment() == DesktopEnvironment::Gnome {
            crate::engine::gnome::sync_policy(&self.config);
        }
        if self.needs_occlusion_watcher() {
            crate::toplevels::start();
        }
        let snapshot = crate::toplevels::snapshot()
            .filter(|snapshot| snapshot.available && crate::toplevels::watcher_alive());
        self.effects_parallax_paused_outputs = parallax_paused_outputs(
            &self.config,
            &self.outputs,
            snapshot.as_ref(),
            self.auto_pause_global_reason(),
            crate::engine::DesktopEnvironment::detect() == crate::engine::DesktopEnvironment::Kde,
        );
        if self.config.spectrum_enabled && self.config.spectrum_auto_pause {
            let global_pause = self.auto_pause_global_reason();
            let kde = crate::engine::DesktopEnvironment::detect()
                == crate::engine::DesktopEnvironment::Kde;
            for output in &self.outputs {
                if global_pause
                    || snapshot.as_ref().is_some_and(|state| {
                        if kde {
                            state.should_pause_parallax_kde(&output.name)
                        } else {
                            state.should_pause_parallax(&output.name)
                        }
                    })
                {
                    self.effects_parallax_paused_outputs
                        .insert(output.name.clone());
                }
            }
        }
        // Layer-shell lyrics have their own pause set so their coverage
        // threshold does not freeze parallax or spectrum on the same output.
        let lyrics_paused = if self.layer_lyrics_active() {
            lyrics_paused_outputs(
                &self.config,
                &self.outputs,
                snapshot.as_ref(),
                self.auto_pause_global_reason(),
            )
        } else {
            std::collections::HashSet::new()
        };
        if let Err(error) = self.effects_manager.sync(
            &self.config,
            &self.outputs,
            &self.effects_parallax_paused_outputs,
            &lyrics_paused,
        ) {
            eprintln!("[Aura] Could not sync wallpaper effects: {error}");
        }
        self.effects_renderer_status = self.effects_manager.status();
    }

    fn sync_effects(&mut self) -> Task<cosmic::Action<Message>> {
        self.sync_effects_renderer();
        if !self.config.parallax_enabled {
            self.effects_depth_status = EffectsDepthStatus::Idle;
            return Task::none();
        }
        if !crate::depth::model_present() {
            self.effects_depth_status = EffectsDepthStatus::ModelMissing;
            return Task::none();
        }

        let mut sources = std::collections::HashSet::new();
        if outputs_are_unknown(&self.outputs) {
            sources.extend(self.config.wallpapers.values().map(PathBuf::from));
        } else {
            for output in &self.outputs {
                if let Some(path) = self.config.wallpaper_for(&output.name) {
                    sources.insert(PathBuf::from(path));
                }
            }
        }

        let active_sources: Vec<PathBuf> = sources
            .into_iter()
            .filter(|source| source.is_file() && is_static_image(source))
            .collect();
        let mut tasks = Vec::new();
        for source in active_sources.iter().cloned() {
            if crate::depth::depth_map_is_valid(&crate::depth::depth_map_path(&source))
                || self.depth_generation_failed.contains(&source)
                || !self.depth_generation_pending.insert(source.clone())
            {
                continue;
            }
            let source_for_task = source.clone();
            tasks.push(Task::perform(
                async move {
                    let result = crate::depth::generate_depth_map(source_for_task.clone()).await;
                    Message::DepthMapGenerated {
                        source: source_for_task,
                        result,
                    }
                },
                cosmic::Action::App,
            ));
        }

        let has_pending_source = active_sources
            .iter()
            .any(|source| self.depth_generation_pending.contains(source));
        if has_pending_source || !tasks.is_empty() {
            self.effects_depth_status = EffectsDepthStatus::Generating;
        } else if !active_sources.is_empty()
            && active_sources.iter().all(|source| {
                crate::depth::depth_map_is_valid(&crate::depth::depth_map_path(source))
            })
        {
            self.effects_depth_status = EffectsDepthStatus::Ready;
        } else if active_sources
            .iter()
            .any(|source| self.depth_generation_failed.contains(source))
        {
            self.effects_depth_status = EffectsDepthStatus::Failed;
        } else {
            self.effects_depth_status = EffectsDepthStatus::Idle;
        }
        Task::batch(tasks)
    }

    /// Coalesces rapid slider changes into one renderer restart. Without this,
    /// dragging a slider spawns a fresh `aura-effects` + `cava` per pixel step.
    fn schedule_effects_sync(&mut self) -> Task<cosmic::Action<Message>> {
        self.effects_sync_token = self.effects_sync_token.wrapping_add(1);
        let token = self.effects_sync_token;
        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(180)).await;
                token
            },
            |token| cosmic::Action::App(Message::EffectsSyncDue(token)),
        )
    }

    fn update_spectrum_color_picker(
        &mut self,
        slot: u8,
        update: cosmic::widget::color_picker::ColorPickerUpdate,
    ) -> Task<cosmic::Action<Message>> {
        use cosmic::widget::color_picker::ColorPickerUpdate;
        let apply = matches!(
            update,
            ColorPickerUpdate::AppliedColor
                | ColorPickerUpdate::ActionFinished
                | ColorPickerUpdate::Reset
        );
        let picker = if slot == 1 {
            &mut self.spectrum_color1_picker
        } else {
            &mut self.spectrum_color2_picker
        };
        let _ = picker.update::<Message>(update);
        if !apply {
            return Task::none();
        }
        let Some(color) = picker.get_applied_color() else {
            return Task::none();
        };
        let hex = iced_color_to_hex(color);
        if slot == 1 {
            self.config.spectrum_color1 = hex;
        } else {
            self.config.spectrum_color2 = hex;
        }
        self.config.spectrum_color_mode = crate::config::SpectrumColorMode::Manual;
        let _ = self.config.save();
        self.sync_effects()
    }

    pub(crate) fn finish_wallpaper_applied_with(
        &mut self,
        video_path: &std::path::Path,
        output: &str,
        path_str: &str,
    ) -> Task<cosmic::Action<Message>> {
        self.config.record_wallpaper(output, path_str);
        let _ = self.config.save();
        if output == "*" {
            self.is_manual_pause = false;
            self.manual_paused_outputs.clear();
            for monitor in &self.outputs {
                self.output_pause_states.insert(
                    monitor.name.clone(),
                    if self.backend() == Backend::Kde {
                        None
                    } else {
                        Some(false)
                    },
                );
            }
        } else {
            self.manual_paused_outputs.remove(output);
            self.output_pause_states.insert(
                output.to_string(),
                if self.backend() == Backend::Kde {
                    None
                } else {
                    Some(false)
                },
            );
            self.is_manual_pause = !self.outputs.is_empty()
                && self
                    .outputs
                    .iter()
                    .all(|monitor| self.manual_paused_outputs.contains(&monitor.name));
        }
        // Applying a wallpaper starts that player, but the current window
        // layout may still require auto-pause. Let the occlusion reconciler
        // decide the final state instead of forcing "playing".
        self.is_paused = self.is_manual_pause || self.auto_pause_global_reason();

        let file_name = video_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Video".into());
        self.tray_controller
            .update_state(file_name.clone(), self.is_paused, true);

        if self.switcher_window_id.is_some() {
            let pool = self.switcher_pool();
            if let Some(pos) = pool.iter().position(|v| v.path == video_path) {
                self.switcher_index = pos;
            }
        }

        let theme_task = if self.config.auto_theme
            || self.config.theme_mode != crate::config::ThemeMode::Manual
        {
            self.apply_wallpaper_theme(video_path)
        } else {
            Task::none()
        };

        let retire_task = if output == "*" {
            Task::none()
        } else {
            self.retire_redundant_wildcard()
        };
        let occlusion_task = self.apply_occlusion_state();
        let effects_task = self.sync_effects();
        let mut tasks = vec![
            retire_task,
            occlusion_task,
            theme_task,
            effects_task,
        ];
        // Only compositors that stack layer-shell surfaces of the same layer
        // by creation order need the effects surfaces recreated after the
        // player. Doing it everywhere spawned a fresh wgpu + cava process at
        // the exact moment mpvpaper was loading the new wallpaper, which
        // slowed the first frame and made applies fail on slower GPUs.
        if crate::effects::restart_after_wallpaper_apply() {
            tasks.push(Task::perform(
                async {
                    tokio::time::sleep(Duration::from_millis(600)).await;
                },
                |_| cosmic::Action::App(Message::RestartEffectsAfterApply),
            ));
        }
        Task::batch(tasks)
    }

    fn auto_pause_reason_active(&self) -> bool {
        self.is_paused_by_smart
            || self.is_paused_by_battery
            || self.is_paused_by_overview
            || self.is_paused_by_locked
            || !self.effective_occluded_outputs().is_empty()
    }

    fn auto_pause_global_reason(&self) -> bool {
        self.is_paused_by_smart
            || self.is_paused_by_battery
            || self.is_paused_by_overview
            || self.is_paused_by_locked
    }

    /// Outputs controlled by Aura. Fall back to configured outputs and then
    /// the wildcard player so multi-monitor hotplug and wildcard wallpapers
    /// still reconcile correctly.
    fn pause_targets(&self) -> Vec<String> {
        let mut targets: Vec<String> = self
            .outputs
            .iter()
            .map(|output| output.name.clone())
            .collect();
        if targets.is_empty() {
            targets.extend(
                self.config
                    .wallpapers
                    .keys()
                    .filter(|output| output.as_str() != "*")
                    .cloned(),
            );
        }
        if targets.is_empty() {
            targets.push("*".into());
        }
        targets
    }

    /// Occlusion that should currently pause playback. A manual resume while
    /// auto-paused suppresses only the current window layout; any window move,
    /// resize, maximize, close or workspace change clears the override.
    pub(crate) fn effective_occluded_outputs(&self) -> std::collections::HashSet<String> {
        self.is_paused_by_occlusion
            .iter()
            .filter(|output| !self.auto_pause_overrides.contains(*output))
            .cloned()
            .collect()
    }

    fn is_manual_pause_for(&self, output: &str) -> bool {
        self.manual_paused_outputs.contains(output)
            || (output == "*" && self.is_manual_pause)
            || (self.is_manual_pause
                && self.manual_paused_outputs.is_empty()
                && self.outputs.is_empty())
    }

    fn desired_pause_for(
        &self,
        output: &str,
        global_reason: bool,
        occluded: &std::collections::HashSet<String>,
    ) -> bool {
        self.is_manual_pause_for(output) || global_reason || occluded.contains(output)
    }

    /// True when the pause state Aura believes it applied matches the state
    /// implied by the current windows, manual choices and global reasons.
    /// Every occlusion tick uses this to recover from missed events or a
    /// player that ignored an IPC command.
    fn occlusion_state_is_synced(&self) -> bool {
        let global_reason = self.auto_pause_global_reason();
        let occluded = self.effective_occluded_outputs();
        let mut any_paused = false;
        for output in self.pause_targets() {
            let desired = self.desired_pause_for(&output, global_reason, &occluded);
            any_paused |= desired;
            if self.output_pause_states.get(&output).copied().flatten() != Some(desired) {
                return false;
            }
        }
        self.is_paused == any_paused
    }

    fn sync_tray_playback_state(&self) {
        let current_title = self
            .config
            .current
            .as_ref()
            .and_then(|path| {
                std::path::Path::new(path)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
            })
            .unwrap_or_default();
        self.tray_controller.update_state(
            current_title,
            self.is_paused,
            !self.config.wallpapers.is_empty(),
        );
    }

    /// Applies the watcher result per monitor. Manual pauses and global reasons
    /// (game mode, battery, locked session) always win.
    fn apply_occlusion_state(&mut self) -> Task<cosmic::Action<Message>> {
        if self.backend() == Backend::Gnome {
            self.sync_effects_renderer();
            self.sync_tray_playback_state();
            return Task::none();
        }
        if !self.uses_mpvpaper() {
            self.sync_effects_renderer();
            if !matches!(self.backend(), Backend::Kde | Backend::Gnome) {
                return Task::none();
            }
            let global_reason = self.auto_pause_global_reason();
            let occluded = self.effective_occluded_outputs();
            let mut tasks = Vec::new();
            let mut any_paused = false;
            for output in self.pause_targets() {
                let paused = self.desired_pause_for(&output, global_reason, &occluded);
                any_paused |= paused;
                if self.output_pause_states.get(&output).copied().flatten() == Some(paused) {
                    continue;
                }
                self.output_pause_states
                    .insert(output.clone(), Some(paused));
                tasks.push(Task::perform(
                    async move {
                        let target = output.clone();
                        let success = tokio::task::spawn_blocking(move || {
                            match crate::engine::Backend::detect(crate::config::Config::load().backend) {
                                Backend::Gnome => crate::engine::gnome::set_paused(&target, paused),
                                _ => crate::engine::kde::set_paused(&target, paused),
                            }
                        })
                        .await
                        .unwrap_or(false);
                        Message::KdePauseApplied {
                            output,
                            paused,
                            success,
                        }
                    },
                    cosmic::Action::App,
                ));
            }
            self.is_paused = any_paused;
            self.sync_tray_playback_state();
            return Task::batch(tasks);
        }
        let global_reason = self.auto_pause_global_reason();
        let occluded = self.effective_occluded_outputs();
        let targets = self.pause_targets();
        let manual_targets: std::collections::HashSet<String> = targets
            .iter()
            .filter(|output| self.is_manual_pause_for(output))
            .cloned()
            .collect();

        for output in &targets {
            if manual_targets.contains(output) {
                continue;
            }
            let pause = occluded.contains(output) || global_reason;
            let previous = self.output_pause_states.get(output).copied().flatten();
            if previous != Some(pause) {
                // Traces every automatic pause change and its cause so a
                // pause right after login can be attributed in the journal.
                eprintln!(
                    "[Aura] apply pause {output}: {previous:?} -> {pause} (occluded={}, global_reason={global_reason})",
                    occluded.contains(output)
                );
            }
            self.output_pause_states.insert(output.clone(), Some(pause));
        }

        let any_paused = targets
            .iter()
            .any(|output| self.output_pause_states.get(output).copied().flatten() == Some(true));
        self.is_paused =
            global_reason || self.is_manual_pause || !manual_targets.is_empty() || any_paused;
        self.sync_tray_playback_state();
        self.sync_effects_renderer();

        let engine = Arc::clone(&self.engine);
        let engine_op_lock = Arc::clone(&self.engine_op_lock);
        let occluded_for_task = occluded;
        tokio::spawn(async move {
            let _operation = engine_op_lock.lock().await;
            let _ = tokio::task::spawn_blocking(move || {
                let mut engine = engine
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                for output in targets {
                    if manual_targets.contains(&output) {
                        continue;
                    }
                    let pause = occluded_for_task.contains(&output) || global_reason;
                    let _ = engine.set_output_paused(&output, pause);
                }
            })
            .await;
        });

        Task::none()
    }

    fn spawn_engine_pause(&self, paused: bool) {
        let engine = Arc::clone(&self.engine);
        let engine_op_lock = Arc::clone(&self.engine_op_lock);
        tokio::spawn(async move {
            let _operation = engine_op_lock.lock().await;
            let _ = tokio::task::spawn_blocking(move || {
                let mut engine = engine
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                if paused {
                    engine.pause_all();
                } else {
                    engine.resume_all();
                }
            })
            .await;
        });
    }

    fn spawn_engine_resume_except_manual(&self) {
        if self.manual_paused_outputs.is_empty() || !self.uses_mpvpaper() {
            self.spawn_engine_pause(false);
            return;
        }
        let engine = Arc::clone(&self.engine);
        let engine_op_lock = Arc::clone(&self.engine_op_lock);
        let manually_paused = self.manual_paused_outputs.clone();
        let mut outputs: Vec<String> = self
            .outputs
            .iter()
            .map(|output| output.name.clone())
            .collect();
        if outputs.is_empty() {
            outputs.extend(
                self.config
                    .wallpapers
                    .keys()
                    .filter(|output| output.as_str() != "*")
                    .cloned(),
            );
        }
        tokio::spawn(async move {
            let _operation = engine_op_lock.lock().await;
            let _ = tokio::task::spawn_blocking(move || {
                let mut engine = engine
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                for output in outputs {
                    if !manually_paused.contains(&output) {
                        let _ = engine.set_output_paused(&output, false);
                    }
                }
            })
            .await;
        });
    }

    fn pause_for_auto_reason(&mut self, _status: &str) {
        if !self.is_paused {
            self.spawn_engine_pause(true);
            self.is_paused = true;
            self.sync_tray_playback_state();
        }
        // Global auto-pause reasons also drive layer-shell lyrics, even when
        // the wallpaper player was already paused for another reason.
        self.sync_effects_renderer();
    }

    fn try_resume_after_auto_reason(&mut self, _status: &str) {
        if self.is_paused && !self.is_manual_pause && !self.auto_pause_reason_active() {
            self.spawn_engine_resume_except_manual();
            self.is_paused = false;
            self.sync_tray_playback_state();
        }
        self.sync_effects_renderer();
    }

    fn wallpaper_error_text(&self, err_text: &str) -> String {
        err_text.to_string()
    }

    pub(crate) fn handle_topology_change(
        &mut self,
        mut current_outputs: Vec<MonitorOutput>,
    ) -> Task<cosmic::Action<Message>> {
        current_outputs.sort_by_key(|output| {
            self.config
                .monitor_order
                .iter()
                .position(|name| name == &output.name)
                .unwrap_or(usize::MAX)
        });
        let old_outputs = self.outputs.clone();
        let topology_changed = current_outputs != old_outputs;
        if topology_changed {
            self.player_reconcile_failures = 0;
            self.player_reconcile_after = None;
        }
        let new_count = current_outputs.len();
        self.outputs = current_outputs.clone();
        self.sync_effects_renderer();

        let selection_changed = if self.selected_output != "*"
            && !self.outputs.iter().any(|o| o.name == self.selected_output)
        {
            self.selected_output = self
                .outputs
                .iter()
                .find(|output| output.is_primary)
                .or_else(|| self.outputs.first())
                .map(|output| output.name.clone())
                .unwrap_or_else(|| "*".into());
            self.config.output = self.selected_output.clone();
            true
        } else {
            false
        };
        if selection_changed {
            let _ = self.config.save();
        }

        // Repair stale selections even when Aura starts after a monitor was
        // disconnected and the current topology itself has not changed yet.
        // Also retry any configured player that failed to start while the
        // session was still coming up.
        if !topology_changed {
            return self.reconcile_missing_wallpapers();
        }
        if !self.uses_mpvpaper() {
            return Task::none();
        }

        let added_monitors: Vec<_> = self
            .outputs
            .iter()
            .filter(|new_o| !old_outputs.iter().any(|old_o| old_o.name == new_o.name))
            .cloned()
            .collect();

        let Some((active, wildcard_path)) = self.engine_try_guard().map(|mut engine| {
            engine.reap_dead_processes();
            engine.ensure_sockets_discovered();
            (engine.active_keys(), engine.current_path("*"))
        }) else {
            // An apply is running; the next hotplug tick reconciles again.
            return Task::none();
        };

        // Disconnected per-output overrides must be retired.
        let stale_outputs: Vec<String> = active
            .iter()
            .filter(|out| {
                out.as_str() != "*" && !self.outputs.iter().any(|monitor| monitor.name == **out)
            })
            .cloned()
            .collect();

        // mpvpaper binds its output set at startup. A new or removed monitor
        // therefore needs a new wildcard surface, not just an IPC loadfile.
        let wildcard_running = active.iter().any(|out| out == "*");
        // When every connected output already has its own wallpaper, the
        // wildcard surface is completely hidden and only duplicates work.
        let all_overrides = all_outputs_have_own_wallpaper(&self.outputs, &self.config.wallpapers);
        let stop_wildcard = wildcard_running && all_overrides;
        let configured_default = self.config.wallpapers.get("*").cloned().or(wildcard_path);
        // Restart the wildcard only when it was already the shared surface.
        // If it is not running, newly connected outputs get their own player
        // below instead of reviving a hidden wildcard over every display.
        let should_start_wildcard = !stop_wildcard && wildcard_running;
        let restart = if should_start_wildcard {
            configured_default
                .filter(|path| std::path::Path::new(path).exists())
                .map(|path| {
                    let scaling = self
                        .config
                        .scaling
                        .get("*")
                        .cloned()
                        .unwrap_or_else(|| "fill".into());
                    (path, scaling)
                })
        } else {
            None
        };
        let wildcard_will_run = (wildcard_running && !stop_wildcard) || restart.is_some();

        // When every output has its own wallpaper, make sure each one keeps a
        // running player, including after the wildcard player is retired.
        let mut new_wallpapers = Vec::new();
        if all_overrides {
            for monitor in &self.outputs {
                if active.iter().any(|out| out == &monitor.name) {
                    continue;
                }
                let Some(path) = self.config.wallpapers.get(&monitor.name) else {
                    continue;
                };
                let scaling = self
                    .config
                    .scaling
                    .get(&monitor.name)
                    .cloned()
                    .or_else(|| self.config.scaling.get("*").cloned())
                    .unwrap_or_else(|| "fill".into());
                new_wallpapers.push((monitor.name.clone(), path.clone(), scaling));
            }
        } else {
            for monitor in &added_monitors {
                let override_path = self.config.wallpapers.get(&monitor.name).cloned();
                let path_opt = if wildcard_will_run {
                    override_path
                } else {
                    override_path
                        .or_else(|| self.config.wallpapers.get("*").cloned())
                        .or_else(|| self.config.current.clone())
                };
                if let Some(path) = path_opt.filter(|path| std::path::Path::new(path).exists()) {
                    let scaling = self
                        .config
                        .scaling
                        .get(&monitor.name)
                        .cloned()
                        .or_else(|| self.config.scaling.get("*").cloned())
                        .unwrap_or_else(|| "fill".into());
                    new_wallpapers.push((monitor.name.clone(), path, scaling));
                }
            }
        }

        if stale_outputs.is_empty()
            && restart.is_none()
            && new_wallpapers.is_empty()
            && !stop_wildcard
        {
            return Task::none();
        }

        let engine = Arc::clone(&self.engine);
        let engine_op_lock = Arc::clone(&self.engine_op_lock);
        let mute = self.effective_mute();
        let volume = self.config.volume;
        let hwdec = self.config.hwdec.clone();
        let auto_pause = self.config.auto_pause;
        let gpu_preference = self.config.gpu_preference.clone();

        Task::perform(
            async move {
                let _operation = engine_op_lock.lock().await;
                let result = tokio::task::spawn_blocking(move || {
                    let mut engine = engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    for output in stale_outputs {
                        engine.stop_output(&output);
                    }
                    if let Some((path, scaling)) = restart {
                        engine
                            .restart_wildcard(
                                &path,
                                &scaling,
                                mute,
                                volume,
                                &hwdec,
                                auto_pause,
                                &gpu_preference,
                            )
                            .map_err(|error| error.to_string())?;
                    }
                    for (output, path, scaling) in new_wallpapers {
                        engine
                            .set_wallpaper(
                                &output,
                                &path,
                                &scaling,
                                mute,
                                volume,
                                &hwdec,
                                auto_pause,
                                &gpu_preference,
                            )
                            .map_err(|error| error.to_string())?;
                    }
                    if stop_wildcard {
                        engine.stop_output("*");
                    }
                    Ok(())
                })
                .await;
                let result = match result {
                    Ok(result) => result,
                    Err(error) => Err(format!("Topology engine task failed: {error}")),
                };
                Message::TopologyEngineFinished {
                    outputs: new_count,
                    result,
                }
            },
            |message| cosmic::Action::App(message),
        )
    }

    pub(crate) fn apply_minimalistic_filter(&mut self) -> Vec<OnlineWallpaperItem> {
        let query = self.minimalistic_search.trim().to_lowercase();
        let filtered: Vec<OnlineWallpaperItem> = if query.is_empty() {
            self.minimalistic_all_wallpapers.clone()
        } else {
            self.minimalistic_all_wallpapers
                .iter()
                .filter(|item| {
                    item.title.to_lowercase().contains(&query)
                        || item.author_or_copyright.to_lowercase().contains(&query)
                })
                .cloned()
                .collect()
        };

        let count_to_take = (self.minimalistic_page * 24).max(24);
        let paged: Vec<OnlineWallpaperItem> = filtered.into_iter().take(count_to_take).collect();
        self.minimalistic_wallpapers = paged.clone();
        paged
    }

    pub(crate) fn queue_thumbnails(
        &mut self,
        items: &[OnlineWallpaperItem],
    ) -> Task<cosmic::Action<Message>> {
        let mut thumb_tasks = Vec::new();
        let client = self.http_client.clone();
        for item in items {
            self.online_thumb_failures.remove(&item.id);
            let thumb_dest = item.local_thumb_path();
            let is_compact = if let Ok(m) = thumb_dest.metadata() {
                m.is_file() && m.len() > 500 && m.len() <= 400_000
            } else {
                false
            };

            if is_compact {
                self.online_thumbs.insert(item.id.clone(), thumb_dest);
            } else {
                let c = client.clone();
                let id = item.id.clone();
                let url = item.thumb_url.clone();
                let full = item.full_url.clone();
                thumb_tasks.push(Task::perform(
                    async move {
                        download_online_thumbnail(&c, &url, &full, &thumb_dest)
                            .await
                            .map(|path| (id.clone(), path))
                            .map_err(|_| id)
                    },
                    |res| match res {
                        Ok((id, path)) => {
                            cosmic::Action::App(Message::OnlineThumbLoaded { id, path })
                        }
                        Err(id) => cosmic::Action::App(Message::OnlineThumbFailed { id }),
                    },
                ));
            }
        }
        if !thumb_tasks.is_empty() {
            Task::batch(thumb_tasks)
        } else {
            Task::none()
        }
    }

    pub(crate) fn update_category_counts(&mut self) {
        let mut count_all = 0;
        let mut count_live = 0;
        let mut count_static = 0;
        let mut count_downloaded = 0;
        let mut count_favorites = 0;

        for v in &self.videos {
            count_all += 1;
            if v.is_video {
                count_live += 1;
            } else {
                count_static += 1;
            }
            if v.is_downloaded {
                count_downloaded += 1;
            }
            if self
                .favorites_set
                .contains(v.path.to_string_lossy().as_ref())
            {
                count_favorites += 1;
            }
        }

        self.category_counts = (
            count_all,
            count_live,
            count_static,
            count_downloaded,
            count_favorites,
        );
    }

    pub(crate) fn sort_videos(&mut self) {
        match self.library_sort {
            LibrarySort::Newest => {
                self.videos.sort_by(|a, b| {
                    b.recency()
                        .cmp(&a.recency())
                        .then_with(|| a.name_lower.cmp(&b.name_lower))
                });
            }
            LibrarySort::Oldest => {
                self.videos.sort_by(|a, b| {
                    a.recency()
                        .cmp(&b.recency())
                        .then_with(|| a.name_lower.cmp(&b.name_lower))
                });
            }
        }
    }

    pub(crate) fn rescan_and_update(&mut self) {
        if self.config.prune_stale_media() {
            let _ = self.config.save();
        }
        self.videos = scan_directories(
            &self.config.dirs,
            &self.config.custom_videos,
            &self.config.hidden,
            &self.config.added_at,
        );
        self.sort_videos();
        self.update_category_counts();
    }

    fn next_desktop_apply_token(
        tokens: &mut std::collections::HashMap<String, u64>,
        output: &str,
    ) -> u64 {
        // An apply for every screen supersedes all pending per-screen applies,
        // and any per-screen apply supersedes a pending "all screens" one, so a
        // late result can never overwrite a newer choice.
        if output == "*" {
            for (name, token) in tokens.iter_mut() {
                if name != "*" {
                    *token = token.wrapping_add(1);
                }
            }
        } else {
            let all = tokens.entry("*".to_string()).or_default();
            *all = all.wrapping_add(1);
        }
        let token = tokens.entry(output.to_string()).or_default();
        *token = token.wrapping_add(1);
        *token
    }

    /// Names of the real monitors (never the "*" placeholder).
    pub(crate) fn real_output_names(&self) -> Vec<String> {
        self.outputs
            .iter()
            .filter(|o| o.name != "*")
            .map(|o| o.name.clone())
            .collect()
    }

    /// One rotation step. With "different image on each screen" on and 2+
    /// monitors, every monitor gets its own image; otherwise the selected
    /// screen (or all screens together) gets a single image.
    pub(crate) fn rotate_once(&mut self) -> Task<cosmic::Action<Message>> {
        let pool = self.rotation_pool();
        if pool.is_empty() {
            return Task::none();
        }
        let outputs = self.real_output_names();
        let per_monitor = self.config.rotation_per_monitor && outputs.len() > 1;
        let targets = if per_monitor { outputs } else { vec![self.selected_output.clone()] };
        let entropy = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        // Keep one entry per target, including unknown/current wallpapers not
        // present in the rotation pool; the picker uses these for per-screen
        // no-repeat decisions and distinct assignment.
        let current_by_target: Vec<Option<usize>> = targets
            .iter()
            .map(|output| {
                self.config
                    .wallpapers
                    .get(output)
                    .or_else(|| self.config.wallpapers.get("*"))
                    .and_then(|current| {
                        pool.iter()
                            .position(|path| path.as_path() == std::path::Path::new(current))
                    })
            })
            .collect();
        let picks = if self.config.order == "random" {
            crate::rotation::pick_random_target_indices(pool.len(), &current_by_target, entropy)
        } else {
            crate::rotation::pick_sequential_indices(
                pool.len(),
                self.config.seq_index,
                &current_by_target,
            )
        };
        if let Some(last) = picks.last() {
            self.config.seq_index = *last;
            let _ = self.config.save();
        }
        let tasks: Vec<_> = targets
            .into_iter()
            .zip(picks)
            .filter_map(|(output, idx)| {
                let video_path = &pool[idx];
                let current = self
                    .config
                    .wallpapers
                    .get(&output)
                    .or_else(|| self.config.wallpapers.get("*"))
                    .map(String::as_str);
                rotation_apply_needed(current, video_path).then(|| {
                    Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                        video_path: video_path.clone(),
                        output,
                    }))
                })
            })
            .collect();
        Task::batch(tasks)
    }

    pub(crate) fn rotation_pool(&self) -> Vec<PathBuf> {
        crate::scanner::rotation_pool_paths(
            &self.videos,
            &self.favorites_set,
            self.config.rotation_only_favorites,
            self.config.rotation_media_filter,
        )
    }

    pub(crate) fn switcher_pool(&self) -> Vec<&VideoItem> {
        if self.config.switcher_only_favorites {
            let favs: Vec<&VideoItem> = self
                .videos
                .iter()
                .filter(|v| {
                    self.favorites_set
                        .contains(v.path.to_string_lossy().as_ref())
                })
                .collect();
            if !favs.is_empty() {
                return favs;
            }
        }
        self.videos.iter().collect()
    }

    pub(crate) fn prewarm_switcher_around(&self, curr_idx: usize) {
        let pool = self.switcher_pool();
        let n = pool.len();
        if n == 0 {
            return;
        }
        let accent_base = cosmic::theme::active().cosmic().accent.base;
        let accent_color: cosmic::iced::Color = accent_base.into();
        let accent_rgb: [u8; 3] = [
            (accent_color.r * 255.0).round() as u8,
            (accent_color.g * 255.0).round() as u8,
            (accent_color.b * 255.0).round() as u8,
        ];
        let scale = self.hud_scale();
        let active_path = pool.get(curr_idx).map(|item| item.path.clone());

        match self.config.switcher_style {
            crate::config::SwitcherStyle::Cinematic => {
                let mut targets = Vec::new();
                for offset in [0, -1, 1, -2, 2, -3, 3] {
                    let idx = ((curr_idx as i32 + offset).rem_euclid(n as i32)) as usize;
                    targets.push(pool[idx].path.clone());
                }
                crate::scanner::thumbs::prewarm_cinematic_thumbs(
                    &targets,
                    active_path.as_deref(),
                    accent_rgb,
                    scale,
                );
            }
            crate::config::SwitcherStyle::Honeycomb => {
                let mut targets = Vec::new();
                for offset in [0, -1, 1, -2, 2, -3, 3, -4, 4] {
                    let idx = ((curr_idx as i32 + offset).rem_euclid(n as i32)) as usize;
                    targets.push(pool[idx].path.clone());
                }
                crate::scanner::thumbs::prewarm_honeycomb_thumbs(
                    &targets,
                    active_path.as_deref(),
                    accent_rgb,
                    scale,
                );
            }
            crate::config::SwitcherStyle::Classic => {
                let mut targets = Vec::new();
                for offset in [0, -1, 1, -2, 2, -3, 3] {
                    let idx = ((curr_idx as i32 + offset).rem_euclid(n as i32)) as usize;
                    targets.push(pool[idx].path.clone());
                }
                crate::scanner::thumbs::prewarm_classic_thumbs(&targets, scale);
            }
        }
    }
}

impl cosmic::Application for AuraApp {
    type Executor = cosmic::executor::Default;
    type Flags = AuraFlags;
    type Message = Message;
    const APP_ID: &'static str = "io.github.antwny.aura";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, flags: Self::Flags) -> (Self, Task<cosmic::Action<Self::Message>>) {
        let mut config = Config::load();
        let language = crate::i18n::Language::from_code(&config.language);
        let nav = Self::build_nav(language, Page::Library);

        let mut outputs = detect_outputs();
        outputs.sort_by_key(|output| {
            config
                .monitor_order
                .iter()
                .position(|name| name == &output.name)
                .unwrap_or(usize::MAX)
        });
        // During login the compositor may not answer yet and detection falls
        // back to `*`. Keep the user's previous output selection in that case
        // instead of overwriting it before the real topology arrives.
        let outputs_unknown = outputs_are_unknown(&outputs);
        let selected_output = if config.output == "*" {
            "*".into()
        } else if outputs.iter().any(|output| output.name == config.output) {
            config.output.clone()
        } else if outputs_unknown && !config.output.is_empty() {
            config.output.clone()
        } else {
            outputs
                .iter()
                .find(|output| output.is_primary)
                .or_else(|| outputs.first())
                .map(|output| output.name.clone())
                .unwrap_or_else(|| "*".into())
        };
        if selected_output != config.output {
            config.output = selected_output.clone();
            let _ = config.save();
        }

        let autostart_active = config.autostart || crate::autostart::is_enabled();
        if autostart_active {
            // Refresh unconditionally: this repairs entries written by older
            // versions with a stale Exec path and picks the mechanism that
            // fits the current desktop.
            let _ = crate::autostart::enable();
        }

        // Cleanup any stale temporary download artifacts (.tmp / .tmp.jpg)
        let online_dir = crate::online::wallpapers_online_dir();
        if let Ok(entries) = std::fs::read_dir(&online_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let p = entry.path();
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.ends_with(".tmp") || name.ends_with(".tmp.jpg") {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
        }

        // Cleanup any oversized legacy thumbnails (> 350KB) so they are regenerated compactly
        let cache_dir = crate::scanner::thumbs::get_cache_dir();
        if let Ok(entries) = std::fs::read_dir(&cache_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() && meta.len() > 350_000 {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        }

        let videos = scan_directories(
            &config.dirs,
            &config.custom_videos,
            &config.hidden,
            &config.added_at,
        );

        // Spawn async background thumbnail generation
        let mut tasks = Vec::new();
        if flags.hidden {
            core.set_main_window_id(None);
        }

        for item in &videos {
            if item.thumb_path.is_none() {
                let v_path = item.path.clone();
                tasks.push(Task::perform(
                    async move {
                        let res = generate_thumbnail(&v_path).await;
                        (v_path, res)
                    },
                    |(video_path, res)| {
                        if let Some(thumb_path) = res {
                            cosmic::Action::App(Message::ThumbnailGenerated {
                                video_path,
                                thumb_path,
                            })
                        } else {
                            cosmic::Action::None
                        }
                    },
                ));
            }
        }

        let (tray_controller, tray) = crate::tray::TrayController::new(language);
        let current_title = if let Some(curr) = &config.current {
            std::path::Path::new(curr)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };
        tray_controller.update_state(current_title, false, !config.wallpapers.is_empty());
        tray_controller.update_mute(config.mute);
        if DesktopEnvironment::detect() != DesktopEnvironment::Gnome {
            tray_controller.spawn_service(tray);
        }

        let mut engine = WallpaperEngine::new();
        let startup_backend = Backend::detect(config.backend);
        let startup_desktop = DesktopEnvironment::detect();
        let has_initial_action = flags.action.is_some();
        if startup_backend == Backend::Gnome && !has_initial_action {
            // A new login starts playback. Avoid replacing the same video a
            // second time after Shell has already restored its background.
            for (output, path) in &config.wallpapers {
                if crate::engine::gnome::wallpaper_path(output).as_deref() == Some(path.as_str()) {
                    let _ = crate::engine::gnome::reset_startup_pause(output);
                }
            }
        }
        // A panel command may be the first Aura process in a session. Read the
        // Shell's actual playback state before handling its toggle action.
        let initial_gnome_pauses: std::collections::HashMap<String, bool> =
            if startup_backend == Backend::Gnome {
                config.wallpapers.keys().filter_map(|output| {
                    crate::engine::gnome::pause_state(output)
                        .map(|paused| (output.clone(), paused))
                }).collect()
            } else {
                std::collections::HashMap::new()
            };
        let initial_manual_paused_outputs: std::collections::HashSet<String> =
            initial_gnome_pauses.iter().filter_map(|(output, paused)|
                (*paused).then_some(output.clone())).collect();
        let initial_is_paused = initial_gnome_pauses.values().any(|paused| *paused);
        let initial_is_manual_pause = !initial_gnome_pauses.is_empty()
            && initial_gnome_pauses.values().all(|paused| *paused);
        if !has_initial_action {
            if startup_backend.uses_desktop_shell_on(startup_desktop) {
                // Re-applying the shared "*" entry would wipe every per-screen
                // choice (and the order of a map is random), so with known
                // monitors replay each one's own effective wallpaper instead.
                // (Only Plasma needs this; other desktops keep the old replay.)
                let replay: Vec<(String, String)> = if startup_desktop == DesktopEnvironment::Gnome
                    && !outputs_are_unknown(&outputs)
                {
                    outputs
                        .iter()
                        .filter(|monitor| monitor.name != "*")
                        .filter_map(|monitor| {
                            config
                                .wallpaper_for(&monitor.name)
                                .map(|path| (monitor.name.clone(), path.to_string()))
                        })
                        .collect()
                } else if startup_desktop != DesktopEnvironment::Kde
                    || outputs_are_unknown(&outputs)
                {
                    config.wallpapers.iter().map(|(o, p)| (o.clone(), p.clone())).collect()
                } else {
                    outputs
                        .iter()
                        .filter(|monitor| monitor.name != "*")
                        .filter_map(|monitor| {
                            config
                                .wallpaper_for(&monitor.name)
                                .map(|path| (monitor.name.clone(), path.to_string()))
                        })
                        .collect()
                };
                for (out, path) in &replay {
                    if std::path::Path::new(path).exists() {
                        let desired_scaling = config.scaling.get(out)
                            .or_else(|| config.scaling.get("*"))
                            .map(String::as_str).unwrap_or("fill");
                        if startup_backend == Backend::Gnome
                            && crate::engine::gnome::wallpaper_path(out).as_deref() == Some(path.as_str())
                            && crate::engine::gnome::wallpaper_scaling(out).as_deref() == Some(desired_scaling)
                        {
                            continue;
                        }
                        tasks.push(Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                            video_path: PathBuf::from(path),
                            output: out.clone(),
                        })));
                    }
                }
            } else {
                // A wildcard player is only needed to cover monitors without
                // their own wallpaper. When every connected output has one,
                // skip it entirely: it would render hidden below both.
                let all_overrides = all_outputs_have_own_wallpaper(&outputs, &config.wallpapers);
                // `detect_outputs()` uses a `*` fallback when the compositor
                // is not ready yet (common during login). Treat that as
                // "unknown" and still start the configured per-output
                // wallpapers; the hotplug reconciler will retry if mpvpaper
                // is not ready either.
                let unknown_outputs = outputs_are_unknown(&outputs);
                let mut startup_wallpapers: Vec<(String, String)> = config
                    .wallpapers
                    .iter()
                    .map(|(out, path)| (out.clone(), path.clone()))
                    .filter(|(out, _)| {
                        out == "*"
                            || unknown_outputs
                            || outputs.iter().any(|monitor| monitor.name == *out)
                    })
                    .collect();
                if all_overrides {
                    startup_wallpapers.retain(|(out, _)| out != "*");
                }
                // Start the wildcard default first when it is needed to cover
                // monitors without their own configured wallpaper.
                startup_wallpapers.sort_by_key(|(out, _)| if out == "*" { 0 } else { 1 });
                for (out, path) in startup_wallpapers {
                    let sc = config
                        .scaling
                        .get(&out)
                        .cloned()
                        .unwrap_or_else(|| "fill".into());
                    if std::path::Path::new(&path).exists() {
                        let _ = engine.set_wallpaper(
                            &out,
                            &path,
                            &sc,
                            config.mute,
                            config.volume,
                            &config.hwdec,
                            config.auto_pause,
                            &config.gpu_preference,
                        );
                    }
                }
                // Retire a wildcard player left over from a previous session
                // once every output is covered by its own surface.
                let output_names: Vec<String> =
                    outputs.iter().map(|output| output.name.clone()).collect();
                engine.retire_redundant_wildcard(&output_names);
            }
        }

        if let Some(action) = &flags.action {
            match action.as_str() {
                "apply" => {
                    if let Some(path) = flags.args.first() {
                        let path_buf = PathBuf::from(path);
                        tasks.push(Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                            video_path: path_buf,
                            output: selected_output.clone(),
                        })));
                    }
                }
                "next" => tasks.push(Task::done(cosmic::Action::App(Message::NextWallpaper))),
                "prev" => tasks.push(Task::done(cosmic::Action::App(Message::PrevWallpaper))),
                "switcher" => tasks.push(Task::done(cosmic::Action::App(
                    Message::ToggleQuickSwitcher,
                ))),
                "stop" => {
                    engine.stop_all();
                    config.wallpapers.clear();
                    config.current = None;
                    let _ = config.save();
                    std::process::exit(0);
                }
                "quit" => std::process::exit(0),
                "playback-pause" | "playback-resume" => {
                    tasks.push(Task::done(cosmic::Action::App(Message::SetPlaybackPaused {
                        paused: action == "playback-pause", output: flags.args.first().cloned().unwrap_or_else(|| "*".into()),
                    })));
                }
                "toggle-pause" | "pause" => {
                    tasks.push(Task::done(cosmic::Action::App(Message::TogglePause)));
                }
                "toggle-mute" => {
                    tasks.push(Task::done(cosmic::Action::App(Message::ToggleMute(!config.mute))));
                }
                _ => {}
            }
        }

        let is_window_open = !flags.hidden;
        let library_sort = match config.library_sort.as_str() {
            "oldest" => LibrarySort::Oldest,
            _ => LibrarySort::Newest,
        };

        let initial_interval = config.interval;
        let favorites_set: std::collections::HashSet<String> =
            config.favorites.iter().cloned().collect();

        let window_width = config.window_width.clamp(360.0, 3840.0);
        let window_height = config.window_height.clamp(420.0, 2160.0);
        let integration = crate::engine::integration::detect();
        let spectrum_color1_picker =
            spectrum_color_picker(&config.spectrum_color1, [120, 190, 255]);
        let spectrum_color2_picker =
            spectrum_color_picker(&config.spectrum_color2, [196, 120, 255]);
        let mut app = Self {
            core,
            nav,
            active_page: Page::Library,
            sidebar_hovered_page: None,
            selected_settings_category: SettingsCategory::default(),
            settings_scroll_id: cosmic::widget::Id::new("settings-category-content"),
            selected_effects_tab: EffectsTab::default(),
            effects_scroll_id: cosmic::widget::Id::new("effects-tab-content"),
            library_scroll_id: cosmic::widget::Id::new("library-wallpaper-grid"),
            explore_scroll_id: cosmic::widget::Id::new("explore-wallpaper-grid"),
            config,
            language,
            engine: Arc::new(Mutex::new(engine)),
            engine_op_lock: Arc::new(tokio::sync::Mutex::new(())),
            player_reconcile_failures: 0,
            player_reconcile_after: None,
            player_reconcile_in_flight: false,
            effects_manager: crate::effects::EffectsManager::default(),
            effects_depth_status: EffectsDepthStatus::Idle,
            effects_model_status: if crate::depth::model_present() {
                EffectsModelStatus::Ready
            } else {
                EffectsModelStatus::Absent
            },
            effects_renderer_status: crate::effects::EffectsStatus::Disabled,
            effects_parallax_paused_outputs: std::collections::HashSet::new(),
            effects_diagnostics_expanded: false,
            effects_model_details_expanded: false,
            spectrum_color1_picker,
            spectrum_color2_picker,
            effects_sync_token: 0,
            depth_model_cancel: None,
            depth_generation_pending: std::collections::HashSet::new(),
            depth_generation_failed: std::collections::HashSet::new(),
            outputs,
            selected_output,
            window_width,
            window_height,
            last_geometry_save: None,
            integration,
            bar_popover: None,
            is_paused_by_overview: false,
            is_paused_by_locked: false,
            is_manual_pause: initial_is_manual_pause,
            pending_applies: 0,
            apply_token: 0,
            videos,
            search_query: String::new(),
            autostart_active,
            pending_volume: None,
            pending_volume_updated_at: None,
            external_media_playing: false,
            gnome_sync_in_flight: false,
            gnome_apply_tokens: std::collections::HashMap::new(),
            kde_apply_tokens: std::collections::HashMap::new(),
            kde_plugin_installing: false,
            notice: None,
            notice_token: 0,
            is_paused: initial_is_paused,
            output_pause_states: initial_gnome_pauses.into_iter()
                .map(|(output, paused)| (output, Some(paused))).collect(),
            manual_paused_outputs: initial_manual_paused_outputs,
            is_paused_by_smart: false,
            is_paused_by_occlusion: std::collections::HashSet::new(),
            auto_pause_overrides: std::collections::HashSet::new(),
            last_occlusion_revision: 0,
            is_paused_by_battery: false,
            tray_controller,
            is_window_open,
            explore_source: OnlineSource::Unified,
            motionbgs_wallpapers: Vec::new(),
            motionbgs_page: 1,
            motionbgs_category: "all".into(),
            motionbgs_resolution: "4k".into(),
            motionbgs_search: String::new(),
            lively_wallpapers: Vec::new(),
            lively_page: 1,
            desktophut_wallpapers: Vec::new(),
            desktophut_page: 1,
            moewalls_wallpapers: Vec::new(),
            moewalls_page: 1,
            wallpaperwaifu_wallpapers: Vec::new(),
            wallpaperwaifu_page: 1,
            unified_wallpapers: Vec::new(),
            unified_page: 1,
            unified_visible: UNIFIED_INITIAL_VISIBLE,
            unified_search: String::new(),
            unified_has_more: true,
            unified_source_filter: None,
            unified_category: None,
            unified_resolution: None,
            unified_media: MediaFilter::All,
            unified_request_token: 0,
            unified_skipped: Vec::new(),
            unified_errors: Vec::new(),
            unified_progress: None,
            unified_subtitle_visible: true,
            livewallpapers4free_wallpapers: Vec::new(),
            livewallpapers4free_page: 1,
            livewallpapers4free_category: "all".into(),
            livewallpapers4free_resolution: "4k".into(),
            livewallpapers4free_search: String::new(),
            livewallpapers4free_has_more: true,
            bing_wallpapers: Vec::new(),
            wallhaven_wallpapers: Vec::new(),
            minimalistic_all_wallpapers: Vec::new(),
            minimalistic_wallpapers: Vec::new(),
            minimalistic_search: String::new(),
            minimalistic_page: 1,
            explore_loading: false,
            explore_loading_more: false,
            explore_error: None,
            downloading_online_ids: std::collections::HashSet::new(),
            download_progress: std::collections::HashMap::new(),
            download_cancels: std::collections::HashMap::new(),
            online_thumbs: std::collections::HashMap::new(),
            online_thumb_failures: std::collections::HashSet::new(),
            http_client: reqwest::Client::new(),
            contributors: crate::online::contributors::ContributorsState::default(),
            bing_page: 1,
            wallhaven_page: 1,
            wallhaven_category: "110".into(),
            wallhaven_sorting: "toplist".into(),
            wallhaven_resolution: "all".into(),
            wallhaven_search: String::new(),
            library_filter: LibraryFilter::All,
            library_sort,
            library_limit: 48,
            favorites_set,
            category_counts: (0, 0, 0, 0, 0),
            update_status: UpdateStatus::Idle,
            update_dialog_open: false,
            update_dialog_shown_tag: None,
            effects_switch_confirm: None,
            updated_binary: None,
            pending_auto_apply_id: None,
            last_update_check: None,
            switcher_window_id: None,
            closing_switcher_window_id: None,
            switcher_index: 0,
            custom_interval_input: initial_interval.to_string(),
            switcher_scroll_accum: 0.0,
            switcher_last_scroll: None,
            switcher_last_event_time: None,
            switcher_window_width: 1920.0,
            switcher_window_height: 1080.0,
            switcher_cursor_position: None,
            switcher_edge_scroll_dir: 0,
            switcher_last_edge_scroll: None,
            switcher_active_output: None,
            switcher_cinematic_hover: None,
            switcher_cinematic_animating: false,
            switcher_cinematic_scales: [0.0; 7],
            switcher_cinematic_slide: 0.0,
            switcher_honeycomb_hover: None,
            switcher_honeycomb_animating: false,
            switcher_honeycomb_cam_x: None,
            switcher_classic_hover: None,
            switcher_classic_animating: false,
            switcher_classic_scales: [0.0; 5],
            switcher_classic_slide: 0.0,
        };

        app.sort_videos();
        app.update_category_counts();

        if startup_desktop == DesktopEnvironment::Gnome {
            crate::engine::gnome::sync_policy(&app.config);
            tasks.push(Task::done(cosmic::Action::App(Message::GnomeRuntimeTick)));
        }
        tasks.push(app.sync_effects());

        // Restore Aura's own wallpaper accent on every desktop, without
        // rewriting system settings at startup.
        tasks.push(app.current_app_accent_task());

        // Tiling compositors leave part of the wallpaper visible, so
        // mpvpaper's frame-callback pause never triggers for tiled windows.
        // Start Aura's own occlusion watcher where one is available.
        if app.needs_occlusion_watcher() {
            crate::toplevels::start();
        }

        if !crate::online::updater::is_flatpak() {
            tasks.push(Task::done(cosmic::Action::App(Message::CheckForUpdates {
                user_initiated: false,
            })));
        }

        // Restore the remembered position on compositors that honor client
        // requests. Niri intentionally owns window placement, so this may be a
        // no-op there; the size is still restored through Settings::size.
        if let (Some(x), Some(y), Some(window_id)) = (
            app.config.window_x,
            app.config.window_y,
            app.core.main_window_id(),
        ) {
            tasks.push(
                cosmic::iced::window::move_to::<Message>(window_id, cosmic::iced::Point::new(x, y))
                    .map(|_| cosmic::Action::None),
            );
        }

        (app, Task::batch(tasks))
    }

    fn on_close_requested(&self, id: cosmic::iced::window::Id) -> Option<Self::Message> {
        Some(Message::WindowCloseRequested(id))
    }

    fn nav_model(&self) -> Option<&nav_bar::Model> {
        None
    }

    fn nav_bar(&self) -> Option<Element<'_, cosmic::Action<Self::Message>>> {
        None
    }

    fn on_nav_select(&mut self, id: nav_bar::Id) -> Task<cosmic::Action<Self::Message>> {
        self.nav.activate(id);
        if let Some(&page) = self.nav.active_data::<Page>() {
            return self.navigate_to_page(page);
        }
        Task::none()
    }

    fn dbus_activation(
        &mut self,
        msg: cosmic::dbus_activation::Message,
    ) -> Task<cosmic::Action<Self::Message>> {
        match msg.msg {
            cosmic::dbus_activation::Details::Activate => {
                Task::done(cosmic::Action::App(Message::ShowMainWindow))
            }
            cosmic::dbus_activation::Details::ActivateAction { action, args } => {
                match action.as_str() {
                    "apply" => {
                        if let Some(path) = args.first() {
                            let path_buf = PathBuf::from(path);
                            Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                                video_path: path_buf,
                                output: self.selected_output.clone(),
                            }))
                        } else {
                            Task::none()
                        }
                    }
                    "next" => Task::done(cosmic::Action::App(Message::NextWallpaper)),
                    "prev" => Task::done(cosmic::Action::App(Message::PrevWallpaper)),
                    "switcher" => Task::done(cosmic::Action::App(Message::ToggleQuickSwitcher)),
                    "stop" => Task::done(cosmic::Action::App(Message::StopWallpaper(None))),
                    "quit" => Task::done(cosmic::Action::App(Message::QuitApp)),
                    "playback-pause" | "playback-resume" => Task::done(cosmic::Action::App(Message::SetPlaybackPaused {
                        paused: action == "playback-pause", output: args.first().cloned().unwrap_or_else(|| "*".into()),
                    })),
                    "toggle-pause" | "pause" => {
                        Task::done(cosmic::Action::App(Message::TogglePause))
                    }
                    "toggle-mute" => {
                        Task::done(cosmic::Action::App(Message::ToggleMute(!self.config.mute)))
                    }
                    _ => Task::none(),
                }
            }
            cosmic::dbus_activation::Details::Open { url } => {
                if let Some(first) = url.first() {
                    if let Ok(path) = first.to_file_path() {
                        return Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                            video_path: path,
                            output: self.selected_output.clone(),
                        }));
                    }
                }
                Task::none()
            }
        }
    }

    fn view_window(&self, id: cosmic::iced::window::Id) -> Element<'_, Self::Message> {
        if self.switcher_window_id == Some(id) {
            self.view_quick_switcher()
        } else if self.core().main_window_id() == Some(id) {
            self.view()
        } else {
            widget::container(widget::Space::new())
                .width(cosmic::iced::Length::Fill)
                .height(cosmic::iced::Length::Fill)
                .class(cosmic::theme::Container::Transparent)
                .into()
        }
    }

    fn dialog(&self) -> Option<Element<'_, Self::Message>> {
        if !self.is_window_open {
            return None;
        }
        if let Some(confirm) = self.effects_switch_confirm {
            let (title, body, action_label, action_msg) = match confirm {
                EffectsSwitchConfirm::Parallax => (
                    self.language.settings_effects_parallax(),
                    self.language.settings_effects_parallax_switch_notice(),
                    self.language.settings_effects_parallax_switch_action(),
                    Message::SwitchToParallax,
                ),
                EffectsSwitchConfirm::Lyrics => (
                    self.language.settings_effects_lyrics(),
                    self.language.settings_effects_lyrics_switch_notice(),
                    self.language.settings_effects_lyrics_switch_action(),
                    Message::SwitchToLyrics,
                ),
            };
            return Some(
                widget::dialog()
                    .title(title)
                    .icon(widget::icon::from_name("dialog-warning-symbolic").size(48))
                    .body(body)
                    .max_width((self.window_width - 32.0).max(300.0))
                    .secondary_action(
                        widget::button::standard(self.language.settings_effects_model_cancel())
                            .on_press(Message::DismissEffectsSwitchConfirm),
                    )
                    .primary_action(
                        widget::button::suggested(action_label).on_press(action_msg),
                    )
                    .into(),
            );
        }
        if !self.update_dialog_open {
            return None;
        }
        let UpdateStatus::Available {
            latest_tag,
            notes,
            download_url,
            checksum_url,
        } = &self.update_status else {
            return None;
        };
        let notes = if notes.trim().is_empty() {
            self.language.about_update_no_notes()
        } else {
            notes.trim()
        };
        let body = format!(
            "{} v{}\n{} {}\n\n{}\n{}",
            self.language.about_update_current_version(),
            env!("CARGO_PKG_VERSION"),
            self.language.about_update_new_version(),
            latest_tag,
            self.language.about_update_release_notes(),
            notes,
        );
        let action: Element<'_, Message> = if let (Some(url), Some(checksum_url)) =
            (download_url, checksum_url)
        {
            widget::button::suggested(format!(
                "{} {}",
                self.language.about_update_now_btn(),
                latest_tag
            ))
            .on_press(Message::PerformGuiUpdate {
                download_url: url.clone(),
                checksum_url: checksum_url.clone(),
                version: latest_tag.clone(),
            })
            .into()
        } else {
            widget::button::suggested(self.language.about_github_btn())
                .on_press(Message::OpenGitHub)
                .into()
        };
        Some(
            widget::dialog()
                .title(self.language.about_update_available())
                .icon(widget::icon::from_name("software-update-available-symbolic").size(48))
                .body(body)
                .max_width((self.window_width - 32.0).max(300.0))
                .secondary_action(
                    widget::button::standard(self.language.about_update_later())
                        .on_press(Message::DismissUpdateDialog),
                )
                .primary_action(action)
                .into(),
        )
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        if self.switcher_window_id.is_some() || self.closing_switcher_window_id.is_some() {
            let theme = cosmic::theme::active();
            return Some(cosmic::iced::theme::Style {
                background_color: cosmic::iced::Color::TRANSPARENT,
                icon_color: theme.cosmic().on_bg_color().into(),
                text_color: theme.cosmic().on_bg_color().into(),
            });
        }
        None
    }

    fn header_start(&self) -> Vec<Element<'_, Self::Message>> {
        let app_icon = widget::icon::from_svg_bytes(include_bytes!(
            "../resources/icons/hicolor/scalable/apps/io.github.antwny.aura.svg"
        ))
        .icon()
        .size(24);
        let title = widget::row::with_capacity(2)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(app_icon)
            .push(widget::text::title3("Aura"));
        let mut items = vec![Element::from(title)];
        if self.window_width >= 420.0 {
            items.push(Element::from(widget::text::body(
                self.language.header_wallpapers_count(self.videos.len()),
            )));
        }
        items
    }

    fn header_end(&self) -> Vec<Element<'_, Self::Message>> {
        let compact = self.window_width < 620.0;
        let mut items = Vec::with_capacity(3);

        if compact {
            items.push(Element::from(
                widget::button::icon(widget::icon::from_name("list-add-symbolic"))
                    .tooltip(self.language.header_add_video())
                    .on_press(Message::PickVideoFile),
            ));
            items.push(Element::from(
                widget::button::icon(widget::icon::from_name("folder-symbolic"))
                    .tooltip(self.language.header_add_folder())
                    .on_press(Message::PickFolder),
            ));
        } else {
            items.push(Element::from(
                widget::button::suggested(self.language.header_add_video())
                    .leading_icon(widget::icon::from_name("list-add-symbolic"))
                    .on_press(Message::PickVideoFile),
            ));
            items.push(Element::from(
                widget::button::standard(self.language.header_add_folder())
                    .leading_icon(widget::icon::from_name("folder-symbolic"))
                    .on_press(Message::PickFolder),
            ));
        }

        items
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        let mut subs = Vec::new();

        subs.push(cosmic::iced::event::listen_with(handle_window_events));

        if self.switcher_window_id.is_some() {
            // HUD artwork is generated lazily off the UI thread. A low-frequency
            // tick redraws the switcher when an asset lands; it also avoids
            // generating accent variants for cards the user never sees.
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(300))
                    .map(|_| Message::HudAssetsTick),
            );
        }

        if self.switcher_window_id.is_some() && self.switcher_edge_scroll_dir != 0 {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(180))
                    .map(|_| Message::SwitcherEdgeScrollTick),
            );
        }

        let cinematic_animating =
            self.switcher_cinematic_animating || self.switcher_cinematic_slide.abs() > 0.5;
        if self.switcher_window_id.is_some()
            && self.config.switcher_style == crate::config::SwitcherStyle::Cinematic
            && cinematic_animating
        {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(16))
                    .map(|_| Message::SwitcherAnimTick),
            );
        }

        let honeycomb_animating = self.switcher_honeycomb_animating;
        if self.switcher_window_id.is_some()
            && self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb
            && honeycomb_animating
        {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(16))
                    .map(|_| Message::SwitcherAnimTick),
            );
        }

        let classic_animating =
            self.switcher_classic_animating || self.switcher_classic_slide.abs() > 0.5;
        if self.switcher_window_id.is_some()
            && self.config.switcher_style == crate::config::SwitcherStyle::Classic
            && classic_animating
        {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(16))
                    .map(|_| Message::SwitcherAnimTick),
            );
        }

        if self.pending_volume.is_some() {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(250))
                    .map(|_| Message::VolumeDebounceTick),
            );
        }

        if self.uses_mpvpaper()
            && self
                .config
                .wallpapers
                .values()
                .any(|path| !is_static_image(Path::new(path)))
        {
            subs.push(
                cosmic::iced::time::every(Duration::from_secs(1))
                    .map(|_| Message::PlaybackRefreshTick),
            );
        }

        if self.config.mute_when_media_playing && !self.config.wallpapers.is_empty() {
            subs.push(
                cosmic::iced::time::every(Duration::from_secs(2))
                    .map(|_| Message::CheckExternalMedia),
            );
        }

        fn tray_stream() -> impl cosmic::iced::futures::Stream<Item = Message> {
            cosmic::iced::stream::channel(
                10,
                |mut output: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
                    use cosmic::iced::futures::SinkExt;
                    if let Some(rx) = crate::tray::get_tray_rx() {
                        let mut rx = rx.lock().await;
                        while let Some(action) = rx.recv().await {
                            let _ = output.send(Message::TrayAction(action)).await;
                        }
                    }
                },
            )
        }
        subs.push(Subscription::run(tray_stream));

        if self.integration.niri {
            fn niri_event_stream() -> impl cosmic::iced::futures::Stream<Item = Message> {
                cosmic::iced::stream::channel(
                    16,
                    |mut output: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
                        use cosmic::iced::futures::SinkExt;
                        use tokio::io::AsyncBufReadExt;

                        loop {
                            if output.is_closed() {
                                break;
                            }
                            let mut command = tokio::process::Command::new("niri");
                            command
                                .args(["msg", "--json", "event-stream"])
                                .stdin(std::process::Stdio::null())
                                .stdout(std::process::Stdio::piped())
                                .stderr(std::process::Stdio::null());
                            #[cfg(unix)]
                            {
                                // Keep the compositor client tied to Aura's
                                // lifetime so a restart does not leak it.
                                unsafe {
                                    command.pre_exec(|| {
                                        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                                        Ok(())
                                    });
                                }
                            }
                            let Ok(mut child) = command.spawn() else {
                                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                                continue;
                            };
                            let Some(stdout) = child.stdout.take() else {
                                let _ = child.kill().await;
                                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                                continue;
                            };
                            let reader = tokio::io::BufReader::new(stdout);
                            let mut lines = reader.lines();
                            while let Ok(Some(line)) = lines.next_line().await {
                                let Ok(value) = serde_json::from_str::<serde_json::Value>(&line)
                                else {
                                    continue;
                                };
                                if let Some(overview) = value.get("OverviewOpenedOrClosed") {
                                    let is_open = overview
                                        .get("is_open")
                                        .and_then(|v| v.as_bool())
                                        .unwrap_or(false);
                                    let _ =
                                        output.send(Message::NiriOverviewChanged(is_open)).await;
                                }
                            }
                            let _ = child.kill().await;
                            let _ = child.wait().await;
                            // Niri may be restarting. Reconnect so overview pause
                            // keeps working for the rest of the session.
                            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                        }
                    },
                )
            }
            subs.push(Subscription::run(niri_event_stream));
        }

        if self.config.rotation && self.config.interval > 0 {
            subs.push(
                cosmic::iced::time::every(Duration::from_secs(self.config.interval * 60))
                    .map(|_| Message::RotationTick),
            );
        }

        let hotplug_interval = if self.config.wallpapers.is_empty() && !self.is_window_open {
            15
        } else {
            3
        };
        subs.push(
            cosmic::iced::time::every(Duration::from_secs(hotplug_interval))
                .map(|_| Message::HotplugTick),
        );

        if self.desktop_environment() == DesktopEnvironment::Gnome {
            subs.push(cosmic::iced::time::every(Duration::from_secs(3)).map(|_| Message::GnomeRuntimeTick));
        }
        let has_pause_target = !self.config.wallpapers.is_empty() || self.layer_lyrics_active();
        if self.desktop_environment() != DesktopEnvironment::Gnome
            && self.config.smart_pause
            && has_pause_target
        {
            subs.push(
                cosmic::iced::time::every(Duration::from_secs(3)).map(|_| Message::SmartPauseTick),
            );
        }

        if self.needs_occlusion_watcher() {
            let interval = if (self.config.parallax_enabled && self.config.parallax_auto_pause)
                || (self.config.spectrum_enabled && self.config.spectrum_auto_pause)
                || (self.config.lyrics_enabled && self.config.lyrics_auto_pause)
                || (self.config.auto_pause && self.uses_mpvpaper())
            {
                250
            } else {
                700
            };
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(interval))
                    .map(|_| Message::OcclusionTick),
            );
        }

        if self.config.pause_on_battery && has_pause_target {
            subs.push(
                cosmic::iced::time::every(Duration::from_secs(4)).map(|_| Message::BatteryTick),
            );
        }

        if !crate::online::updater::is_flatpak() {
            subs.push(
                cosmic::iced::time::every(Duration::from_secs(4 * 3600)).map(|_| {
                    Message::CheckForUpdates {
                        user_initiated: false,
                    }
                }),
            );
        }

        Subscription::batch(subs)
    }

    fn update(&mut self, message: Self::Message) -> Task<cosmic::Action<Self::Message>> {
        match message {
            Message::Noop => {}

            Message::HudAssetsTick => {}

            Message::SelectPage(id) => {
                self.nav.activate(id);
                if let Some(&page) = self.nav.active_data::<Page>() {
                    return self.navigate_to_page(page);
                }
            }

            Message::WindowGeometryChanged {
                window,
                size,
                position,
            } => {
                if self.switcher_window_id == Some(window) {
                    return Task::done(cosmic::Action::App(Message::SwitcherResized {
                        window,
                        size,
                        position,
                    }));
                }
                let Some(main_id) = self.core.main_window_id() else {
                    return Task::none();
                };
                if window != main_id {
                    return Task::none();
                }
                self.window_width = size.width.clamp(360.0, 3840.0);
                self.window_height = size.height.clamp(420.0, 2160.0);
                self.sidebar_hovered_page = None;
                self.config.window_width = self.window_width;
                self.config.window_height = self.window_height;
                if let Some(position) = position {
                    self.config.window_x = Some(position.x);
                    self.config.window_y = Some(position.y);
                }
                let now = Instant::now();
                let should_schedule = self
                    .last_geometry_save
                    .map(|last| now.duration_since(last) >= Duration::from_millis(700))
                    .unwrap_or(true);
                if should_schedule {
                    self.last_geometry_save = Some(now);
                    return Task::perform(
                        async {
                            tokio::time::sleep(Duration::from_millis(550)).await;
                        },
                        |_| cosmic::Action::App(Message::WindowGeometrySave),
                    );
                }
            }

            Message::WindowMoved { window, position } => {
                if self.switcher_window_id == Some(window) {
                    return Task::done(cosmic::Action::App(Message::SwitcherResized {
                        window,
                        size: cosmic::iced::Size::new(
                            self.switcher_window_width,
                            self.switcher_window_height,
                        ),
                        position: Some(position),
                    }));
                }
                let Some(main_id) = self.core.main_window_id() else {
                    return Task::none();
                };
                if window != main_id {
                    return Task::none();
                }
                // Niri may ignore this, but COSMIC and other compositors can
                // honor it. Persist the attempt instead of losing the position.
                self.config.window_x = Some(position.x);
                self.config.window_y = Some(position.y);
                let now = Instant::now();
                let should_schedule = self
                    .last_geometry_save
                    .map(|last| now.duration_since(last) >= Duration::from_millis(700))
                    .unwrap_or(true);
                if should_schedule {
                    self.last_geometry_save = Some(now);
                    return Task::perform(
                        async {
                            tokio::time::sleep(Duration::from_millis(550)).await;
                        },
                        |_| cosmic::Action::App(Message::WindowGeometrySave),
                    );
                }
            }

            Message::WindowGeometrySave => {
                let _ = self.config.save();
            }

            Message::ToggleBarPopover(panel) => {
                self.bar_popover = if self.bar_popover == Some(panel) {
                    None
                } else {
                    Some(panel)
                };
            }

            Message::CloseBarPopover => {
                self.bar_popover = None;
            }

            Message::SetDmsUnderlay(enabled) => {
                self.config.dms_underlay_sync = enabled;
                let _ = self.config.save();
            }

            Message::CopyNiriRule => {
                return Task::batch([
                    cosmic::iced::clipboard::write(
                        crate::engine::integration::niri_layer_rule().to_string(),
                    ),
                    self.notify("Niri layer-rule copiada al portapapeles"),
                ]);
            }

            Message::CopyNiriWindowRule => {
                return Task::batch([
                    cosmic::iced::clipboard::write(
                        crate::engine::integration::niri_window_rule().to_string(),
                    ),
                    self.notify("Niri window-rule de Aura copiada al portapapeles"),
                ]);
            }

            Message::CopyNiriShortcuts => {
                return Task::batch([
                    cosmic::iced::clipboard::write(
                        crate::engine::integration::niri_shortcuts().to_string(),
                    ),
                    self.notify("Atajos de Niri copiados al portapapeles"),
                ]);
            }

            Message::CopyNiriAutostart => {
                return Task::batch([
                    cosmic::iced::clipboard::write(
                        crate::engine::integration::niri_autostart().to_string(),
                    ),
                    self.notify("Autostart de Niri copiado al portapapeles"),
                ]);
            }

            Message::SelectOutput(out) => {
                self.selected_output = out.clone();
                self.config.output = out.clone();
                self.bar_popover = None;
                let _ = self.config.save();
                return Task::batch([
                    self.set_status(self.language.status_output_selected(&out)),
                    Task::done(cosmic::Action::App(Message::PlaybackRefreshTick)),
                ]);
            }

            Message::ChooseWallpaperForOutput(output) => {
                self.selected_output = output.clone();
                self.config.output = output.clone();
                self.bar_popover = None;
                let _ = self.config.save();
                let status = match self.language {
                    crate::i18n::Language::Es => format!(
                        "Destino: {}. Elige un fondo en Biblioteca.",
                        if output == "*" {
                            "todos los monitores".to_string()
                        } else {
                            output
                        }
                    ),
                    crate::i18n::Language::En => format!(
                        "Target: {}. Choose a wallpaper in Library.",
                        if output == "*" {
                            "all monitors".to_string()
                        } else {
                            output
                        }
                    ),
                    crate::i18n::Language::Fr => format!(
                        "Cible : {}. Choisissez un fond dans Bibliothèque.",
                        if output == "*" {
                            "tous les écrans".to_string()
                        } else {
                            output
                        }
                    ),
                };
                return Task::batch([
                    self.navigate_to_page(Page::Library),
                    self.set_status(status),
                ]);
            }

            Message::IdentifyOutput(output) => {
                let target = output.clone();
                let details = self
                    .outputs
                    .iter()
                    .find(|monitor| monitor.name == output)
                    .map(|monitor| {
                        format!(
                            "{} · {} · {}x{} @ {}% · {}° · x={} y={}",
                            self.language.monitors_screen_name(&monitor.name),
                            monitor.resolution,
                            monitor.width,
                            monitor.height,
                            monitor.scale_percent,
                            monitor.rotation,
                            monitor.x,
                            monitor.y
                        )
                    })
                    .unwrap_or(output);
                self.selected_output = target;
                return self.notify(details);
            }

            Message::ReorderOutputs { from, to } => {
                if from == to {
                    return Task::none();
                }
                let Some(from_index) = self.outputs.iter().position(|o| o.name == from) else {
                    return Task::none();
                };
                let Some(to_index) = self.outputs.iter().position(|o| o.name == to) else {
                    return Task::none();
                };
                if from_index == to_index {
                    return Task::none();
                }
                let monitor = self.outputs.remove(from_index);
                self.outputs.insert(to_index, monitor);
                self.config.monitor_order = self
                    .outputs
                    .iter()
                    .map(|monitor| monitor.name.clone())
                    .collect();
                let _ = self.config.save();
                let status = match self.language {
                    crate::i18n::Language::Es => "Orden de monitores actualizado",
                    crate::i18n::Language::En => "Monitor order updated",
                    crate::i18n::Language::Fr => "Ordre des écrans mis à jour",
                };
                return self.set_status(status);
            }

            Message::SelectHwdec(hwdec) => {
                self.config.hwdec = hwdec.clone();
                let _ = self.config.save();
                return Task::batch([
                    self.reapply_all_wallpapers(),
                    self.set_status(self.language.status_hwdec_selected(&hwdec)),
                ]);
            }

            Message::SelectGpuPreference(gpu_pref) => {
                self.config.gpu_preference = gpu_pref.clone();
                let _ = self.config.save();
                return Task::batch([
                    self.reapply_all_wallpapers(),
                    self.set_status(self.language.status_gpu_selected(&gpu_pref)),
                ]);
            }

            Message::SelectBackendPreference(preference) => {
                let previous_backend = self.backend();
                self.config.backend = preference;
                let _ = self.config.save();
                let next_backend = self.backend();
                if previous_backend != next_backend {
                    // Tear down the old process before replaying wallpapers. Without
                    // this, switching to Static keeps the already-running video in
                    // place because the ApplyWallpaper idempotence guard sees the
                    // same configured path.
                    self.engine_guard().stop_all();
                }
                let status = self.language.status_backend_selected(preference.as_str());
                return Task::batch([self.reapply_all_wallpapers(), self.set_status(status)]);
            }

            Message::ToggleParallax(enabled) => {
                return self.toggle_parallax(enabled, false);
            }

            Message::SwitchToParallax => {
                self.effects_switch_confirm = None;
                return self.toggle_parallax(true, true);
            }

            Message::DismissEffectsSwitchConfirm => {
                self.effects_switch_confirm = None;
            }

            Message::ToggleParallaxAutoPause(enabled) => {
                self.config.parallax_auto_pause = enabled;
                let _ = self.config.save();
                self.sync_effects_renderer();
            }

            Message::ToggleEffectsDiagnostics => {
                self.effects_diagnostics_expanded = !self.effects_diagnostics_expanded;
            }

            Message::ToggleDepthModelDetails => {
                self.effects_model_details_expanded = !self.effects_model_details_expanded;
            }

            Message::SetParallaxStrength(strength) => {
                self.config.parallax_strength = strength.clamp(0.1, 1.0);
                return self.schedule_effects_sync();
            }

            Message::ToggleSpectrum(enabled) => {
                if enabled && !crate::effects::cava_available() {
                    return self.notify_error(
                        self.language.settings_effects_enable_cava_required(),
                    );
                }
                self.config.spectrum_enabled = enabled;
                let _ = self.config.save();
                return self.sync_effects();
            }

            Message::ToggleLyrics(enabled) => {
                return self.toggle_lyrics(enabled, false);
            }

            Message::SwitchToLyrics => {
                self.effects_switch_confirm = None;
                return self.toggle_lyrics(true, true);
            }

            Message::ToggleLyricsAutoPause(enabled) => {
                self.config.lyrics_auto_pause = enabled;
                let _ = self.config.save();
                self.sync_effects_renderer();
            }

            Message::SetLyricsSize(size) => {
                self.config.lyrics_size = crate::config::clamp_lyrics_size(size);
                return self.schedule_effects_sync();
            }

            Message::SetLyricsWidth(width) => {
                self.config.lyrics_width_pct = crate::config::clamp_lyrics_width(width);
                return self.schedule_effects_sync();
            }

            Message::SetLyricsPosition { x, y } => {
                self.config.lyrics_position_x = crate::config::clamp_lyrics_position_x(x);
                self.config.lyrics_position = crate::config::clamp_lyrics_position(y);
                return self.schedule_effects_sync();
            }

            Message::SetLyricsOffset(offset) => {
                self.config.lyrics_offset_ms = crate::config::clamp_lyrics_offset(offset);
                return self.schedule_effects_sync();
            }

            Message::SetSpectrumBars(bars) => {
                self.config.spectrum_bars = bars.clamp(8, 64) & !1;
                return self.schedule_effects_sync();
            }

            Message::SetSpectrumHeight(height) => {
                self.config.spectrum_height_pct = height.clamp(4, 60);
                return self.schedule_effects_sync();
            }

            Message::SetSpectrumAlpha(alpha) => {
                self.config.spectrum_alpha = alpha.clamp(0.1, 1.0);
                return self.schedule_effects_sync();
            }

            Message::EffectsSyncDue(token) => {
                if token == self.effects_sync_token {
                    let _ = self.config.save();
                    return self.sync_effects();
                }
            }

            Message::SetSpectrumColorMode(mode) => {
                self.config.spectrum_color_mode = mode;
                let _ = self.config.save();
                return self.sync_effects();
            }

            Message::SetSpectrumPosition(position) => {
                self.config.spectrum_position = position;
                let _ = self.config.save();
                return self.sync_effects();
            }

            Message::SetSpectrumStyle(style) => {
                self.config.spectrum_style = style;
                let _ = self.config.save();
                return self.sync_effects();
            }

            Message::SetSpectrumBarWidth(width) => {
                self.config.spectrum_bar_width_pct = width.clamp(10, 100);
                return self.schedule_effects_sync();
            }

            Message::ToggleSpectrumGlow(enabled) => {
                self.config.spectrum_glow = enabled;
                let _ = self.config.save();
                return self.sync_effects();
            }
            Message::ToggleSpectrumAutoPause(enabled) => {
                self.config.spectrum_auto_pause = enabled;
                let _ = self.config.save();
                return self.sync_effects();
            }
            Message::ToggleSpectrumIdleAnimation(enabled) => {
                self.config.spectrum_idle_animation = enabled;
                let _ = self.config.save();
                return self.sync_effects();
            }

            Message::SpectrumColor1Update(update) => {
                return self.update_spectrum_color_picker(1, update);
            }

            Message::SpectrumColor2Update(update) => {
                return self.update_spectrum_color_picker(2, update);
            }

            Message::DownloadDepthModel => {
                if matches!(
                    self.effects_model_status,
                    EffectsModelStatus::Downloading { .. } | EffectsModelStatus::Ready
                ) {
                    return Task::none();
                }
                if crate::depth::model_present() {
                    self.effects_model_status = EffectsModelStatus::Ready;
                    return self.sync_effects();
                }
                self.effects_model_status = EffectsModelStatus::Downloading {
                    downloaded: 0,
                    total: None,
                    percent: 0.0,
                };
                let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                self.depth_model_cancel = Some(cancel.clone());
                let stream = cosmic::iced::stream::channel(
                    50,
                    move |mut output: cosmic::iced::futures::channel::mpsc::Sender<
                        cosmic::Action<Message>,
                    >| {
                        async move {
                            use cosmic::iced::futures::SinkExt;
                            let (tx, mut rx) =
                                tokio::sync::mpsc::channel::<(u64, Option<u64>, f32)>(30);
                            let handle = tokio::spawn(async move {
                                crate::depth::download_model(
                                    Some(cancel),
                                    move |downloaded, total, percent| {
                                        let _ = tx.try_send((downloaded, total, percent));
                                    },
                                )
                                .await
                            });
                            while let Some((downloaded, total, percent)) = rx.recv().await {
                                let _ = output
                                    .send(cosmic::Action::App(Message::DepthModelProgress {
                                        downloaded,
                                        total,
                                        percent,
                                    }))
                                    .await;
                            }
                            let result = handle.await.unwrap_or_else(|error| {
                                Err(format!("Depth model task error: {error}"))
                            });
                            let _ = output
                                .send(cosmic::Action::App(Message::DepthModelDownloaded(result)))
                                .await;
                        }
                    },
                );
                return cosmic::task::stream(stream);
            }

            Message::CancelDepthModelDownload => {
                if let Some(flag) = self.depth_model_cancel.take() {
                    flag.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                self.effects_model_status = if crate::depth::model_present() {
                    EffectsModelStatus::Ready
                } else {
                    EffectsModelStatus::Absent
                };
            }

            Message::DepthModelProgress {
                downloaded,
                total,
                percent,
            } => {
                self.effects_model_status = EffectsModelStatus::Downloading {
                    downloaded,
                    total,
                    percent,
                };
            }

            Message::DepthModelDownloaded(result) => {
                self.depth_model_cancel = None;
                match result {
                    Ok(_) => {
                        self.effects_model_status = EffectsModelStatus::Ready;
                        self.depth_generation_failed.clear();
                        return self.sync_effects();
                    }
                    Err(error) => {
                        if error.to_lowercase().contains("cancel") {
                            self.effects_model_status = if crate::depth::model_present() {
                                EffectsModelStatus::Ready
                            } else {
                                EffectsModelStatus::Absent
                            };
                        } else {
                            self.effects_model_status = EffectsModelStatus::Failed(error);
                        }
                    }
                }
            }

            Message::DeleteDepthModel => {
                self.depth_model_cancel = None;
                if let Err(error) = crate::depth::remove_model() {
                    return self.notify_error(format!("No se pudo eliminar el modelo: {error}"));
                }
                self.effects_model_status = EffectsModelStatus::Absent;
                self.effects_depth_status = EffectsDepthStatus::Idle;
                self.effects_manager.stop();
                self.effects_renderer_status = crate::effects::EffectsStatus::Disabled;
                return self.sync_effects();
            }

            Message::RestartEffects => {
                self.effects_manager.restart();
                self.effects_renderer_status = self.effects_manager.status();
            }

            Message::RestartEffectsAfterApply => {
                self.effects_manager
                    .restart_after_apply_if_stale(Duration::from_millis(900));
                self.effects_renderer_status = self.effects_manager.status();
            }

            Message::OpenEffectsLog => {
                let path = crate::effects::log_path();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if !path.exists() {
                    let _ = std::fs::write(&path, b"");
                }
                if open::that_detached(&path).is_err() {
                    return self.notify_error("No se pudo abrir el registro de efectos.");
                }
            }

            Message::DepthMapGenerated { source, result } => {
                self.depth_generation_pending.remove(&source);
                let source_is_active = self
                    .config
                    .wallpapers
                    .values()
                    .any(|path| Path::new(path) == source);
                match result {
                    Ok(_) => {
                        self.depth_generation_failed.remove(&source);
                        return self.sync_effects();
                    }
                    Err(error) => {
                        eprintln!("[Aura] Depth map failed for {}: {error}", source.display());
                        if source_is_active && self.config.parallax_enabled {
                            self.depth_generation_failed.insert(source);
                            self.effects_depth_status = EffectsDepthStatus::Failed;
                            self.sync_effects_renderer();
                            return Task::none();
                        }
                        return self.sync_effects();
                    }
                }
            }

            Message::SetRotationPerMonitor(on) => {
                self.config.rotation_per_monitor = on;
                let _ = self.config.save();
                return self.set_status(self.language.status_rotation_per_monitor(on));
            }

            Message::ToggleRotation(active) => {
                self.config.rotation = active;
                let _ = self.config.save();
                let status_msg = if active {
                    self.language.status_rotation_enabled()
                } else {
                    self.language.status_rotation_disabled()
                };
                return self.set_status(status_msg);
            }

            Message::ToggleRotationOnlyFavorites(active) => {
                self.config.rotation_only_favorites = active;
                let _ = self.config.save();
                let status_msg = if active {
                    self.language.status_rotation_source_favs()
                } else {
                    self.language.status_rotation_source_all()
                };
                return self.set_status(status_msg);
            }

            Message::SelectRotationMediaFilter(filter) => {
                self.config.rotation_media_filter = filter;
                let _ = self.config.save();
                return self
                    .set_status(self.language.status_rotation_media_filter(filter.as_str()));
            }

            Message::StartFavoritesRotation => {
                self.config.rotation = true;
                self.config.rotation_only_favorites = true;
                if self.config.interval == 0 {
                    self.config.interval = 15;
                }
                let _ = self.config.save();

                let pool = self.rotation_pool();
                if pool.is_empty() {
                    return self.set_status(self.language.settings_rotation_pool_empty());
                }
                let mut tasks = Vec::new();
                if let Some(first_path) = pool.first() {
                    let path_str = first_path.to_string_lossy();
                    let current_is_fav = self
                        .config
                        .current
                        .as_deref()
                        .map(|c| c == path_str)
                        .unwrap_or(false);
                    if !current_is_fav {
                        let output = self.selected_output.clone();
                        tasks.push(Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                            video_path: first_path.clone(),
                            output,
                        })));
                    }
                }
                let status_msg = self
                    .language
                    .status_favs_rotation_started(self.config.interval);
                tasks.push(self.set_status(status_msg));
                return Task::batch(tasks);
            }

            Message::SidebarHover { page, hovered } => {
                if hovered {
                    self.sidebar_hovered_page = Some(page);
                } else if self.sidebar_hovered_page == Some(page) {
                    self.sidebar_hovered_page = None;
                }
            }

            Message::NavigateToPage(page) => {
                return self.navigate_to_page(page);
            }
            Message::SelectSettingsCategory(category) => {
                if self.selected_settings_category != category {
                    self.selected_settings_category = category;
                    return self.scroll_to_top(self.settings_scroll_id.clone());
                }
            }
            Message::SelectEffectsTab(tab) => {
                if self.selected_effects_tab != tab {
                    self.selected_effects_tab = tab;
                    return self.scroll_to_top(self.effects_scroll_id.clone());
                }
            }

            Message::SelectInterval(interval) => {
                self.config.interval = interval;
                self.custom_interval_input = interval.to_string();
                let _ = self.config.save();
                return self.set_status(self.language.status_interval_selected(interval));
            }

            Message::CustomIntervalChanged(text) => {
                self.custom_interval_input = sanitize_interval_input(&text);
                return Task::none();
            }

            Message::ApplyCustomInterval => {
                if let Some(val) = parse_custom_interval(&self.custom_interval_input) {
                    self.config.interval = val;
                    self.custom_interval_input = val.to_string();
                    let _ = self.config.save();
                    return self.set_status(self.language.status_interval_selected(val));
                }
                self.custom_interval_input = self.config.interval.to_string();
                let warn_msg = self.language.status_interval_invalid().to_string();
                return self.notify_error(warn_msg);
            }

            Message::SelectRotationOrder(order) => {
                self.config.order = order.clone();
                let _ = self.config.save();
                return self.set_status(self.language.status_rotation_order_selected(&order));
            }

            Message::TogglePauseOnBattery(active) => {
                self.config.pause_on_battery = active;
                self.is_paused_by_battery = false;
                let _ = self.config.save();
                if self.desktop_environment() == DesktopEnvironment::Gnome {
                    crate::engine::gnome::sync_policy(&self.config);
                    return Task::none();
                }
                if !active {
                    self.try_resume_after_auto_reason(self.language.status_battery_resumed());
                }
                return self.set_status(if active {
                    self.language.status_pause_battery_enabled()
                } else {
                    self.language.status_pause_battery_disabled()
                });
            }

            Message::ChangeVolume(vol) => {
                self.config.volume = vol;
                self.pending_volume = Some(vol);
                self.pending_volume_updated_at = Some(Instant::now());
            }

            Message::VolumeDebounceTick => {
                if self
                    .pending_volume_updated_at
                    .is_some_and(|last| last.elapsed() < Duration::from_millis(250))
                {
                    return Task::none();
                }
                if let Some(vol) = self.pending_volume.take() {
                    self.pending_volume_updated_at = None;
                    let _ = self.config.save();
                    return self.apply_wallpaper_volume(vol);
                }
            }

            Message::HideExploreSubtitle => {
                self.unified_subtitle_visible = false;
            }

            Message::ExpireNotice(token) => {
                if token == self.notice_token {
                    self.notice = None;
                }
            }

            Message::DismissNotice => {
                self.notice = None;
                self.notice_token = self.notice_token.wrapping_add(1);
            }

            Message::NoticeAction(action) => {
                self.notice = None;
                self.notice_token = self.notice_token.wrapping_add(1);
                return self.update(*action);
            }

            Message::OpenWallpapersFolder => {
                let dir = crate::online::wallpapers_online_dir();
                let _ = std::fs::create_dir_all(&dir);
                if open::that_detached(&dir).is_err() {
                    return self.notify_error(self.language.toast_folder_open_failed());
                }
            }

            Message::ShowInFileManager(path) => {
                let target = if path.is_file() {
                    path.parent().map(|p| p.to_path_buf()).unwrap_or(path)
                } else {
                    path
                };
                if open::that_detached(&target).is_err() {
                    return self.notify_error(self.language.toast_folder_open_failed());
                }
            }

            Message::TrayAction(action) => match action {
                crate::tray::TrayAction::Activate => {
                    if self.config.tray_click_action == "main_window" {
                        return Task::done(cosmic::Action::App(Message::ShowMainWindow));
                    } else {
                        return Task::done(cosmic::Action::App(Message::ToggleQuickSwitcher));
                    }
                }
                crate::tray::TrayAction::OpenSwitcher => {
                    return Task::done(cosmic::Action::App(Message::OpenQuickSwitcher));
                }
                crate::tray::TrayAction::ShowApp => {
                    return Task::done(cosmic::Action::App(Message::ShowMainWindow));
                }
                crate::tray::TrayAction::TogglePause => {
                    return Task::done(cosmic::Action::App(Message::TogglePause));
                }
                crate::tray::TrayAction::ToggleMute => {
                    return Task::done(cosmic::Action::App(Message::ToggleMute(!self.config.mute)));
                }
                crate::tray::TrayAction::NextWallpaper => {
                    return Task::done(cosmic::Action::App(Message::NextWallpaper));
                }
                crate::tray::TrayAction::StopWallpaper => {
                    return Task::done(cosmic::Action::App(Message::StopWallpaper(None)));
                }
                crate::tray::TrayAction::QuitApp => {
                    return Task::done(cosmic::Action::App(Message::QuitApp));
                }
            },

            Message::ShowMainWindow => {
                let mut tasks = Vec::new();

                if !self.is_window_open || self.core().main_window_id().is_none() {
                    let mut win_settings = cosmic::iced::window::Settings::default();
                    win_settings.size = cosmic::iced::Size::new(
                        self.window_width.clamp(360.0, 3840.0),
                        self.window_height.clamp(420.0, 2160.0),
                    );
                    win_settings.min_size = Some(cosmic::iced::Size::new(360.0, 420.0));
                    win_settings.exit_on_close_request = false;
                    win_settings.decorations = false;
                    win_settings.transparent = true;
                    win_settings.resizable = true;
                    win_settings.resize_border = 8;
                    #[cfg(target_os = "linux")]
                    {
                        win_settings.platform_specific.application_id = Self::APP_ID.to_string();
                    }

                    let (new_id, open_task) = cosmic::iced::window::open(win_settings);
                    self.is_window_open = true;
                    self.core_mut().set_main_window_id(Some(new_id));
                    tasks.push(open_task.discard());
                    tasks.push(cosmic::iced::window::gain_focus(new_id));
                } else if let Some(id) = self.core().main_window_id() {
                    tasks.push(cosmic::iced::window::minimize(id, false));
                    tasks.push(cosmic::iced::window::gain_focus(id));
                }

                if !crate::online::updater::is_flatpak() {
                    if let UpdateStatus::Available {
                        ref latest_tag,
                        ..
                    } = self.update_status
                    {
                        if self.update_dialog_shown_tag.as_ref() != Some(latest_tag) {
                            self.update_dialog_open = true;
                            self.update_dialog_shown_tag = Some(latest_tag.clone());
                        }
                    } else {
                        let should_check = match self.last_update_check {
                            Some(last) => last.elapsed() > Duration::from_secs(45 * 60),
                            None => true,
                        };
                        if should_check
                            && !matches!(
                                self.update_status,
                                UpdateStatus::Checking | UpdateStatus::Downloading { .. }
                            )
                        {
                            tasks.push(Task::done(cosmic::Action::App(Message::CheckForUpdates {
                                user_initiated: false,
                            })));
                        }
                    }
                }

                return Task::batch(tasks);
            }

            Message::OpenQuickSwitcher => {
                let (curr_idx, pool_len) = {
                    let pool = self.switcher_pool();
                    let idx = if let Some(curr) = &self.config.current {
                        pool.iter()
                            .position(|v| v.path.to_string_lossy() == *curr)
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    (idx, pool.len())
                };
                self.switcher_index = curr_idx;
                self.switcher_scroll_accum = 0.0;
                self.switcher_last_scroll = None;
                self.switcher_last_event_time = None;
                self.switcher_active_output = crate::engine::outputs::focused_output_name()
                    .filter(|name| self.outputs.iter().any(|output| output.name == *name))
                    .or_else(|| (self.selected_output != "*").then(|| self.selected_output.clone()))
                    .or_else(|| {
                        self.outputs
                            .iter()
                            .find(|output| output.is_primary)
                            .map(|output| output.name.clone())
                    })
                    .or_else(|| self.outputs.first().map(|output| output.name.clone()));
                let (def_w, def_h) = self
                    .outputs
                    .iter()
                    .find(|o| Some(&o.name) == self.switcher_active_output.as_ref())
                    .map(|o| (o.width as f32, o.height as f32))
                    .unwrap_or_else(|| {
                        self.outputs
                            .first()
                            .map(|o| (o.width as f32, o.height as f32))
                            .unwrap_or((1920.0, 1080.0))
                    });
                self.switcher_window_width = def_w;
                self.switcher_window_height = def_h;
                self.switcher_cursor_position = None;
                self.switcher_edge_scroll_dir = 0;
                self.switcher_last_edge_scroll = None;
                self.switcher_cinematic_hover = None;
                self.switcher_cinematic_animating = false;
                self.switcher_cinematic_scales = [0.0; 7];
                self.switcher_cinematic_slide = 0.0;
                self.switcher_honeycomb_hover = None;
                self.switcher_honeycomb_animating = false;
                let init_layout =
                    crate::ui::switcher::HoneycombLayout::new(def_w, def_h, pool_len, curr_idx);
                self.switcher_honeycomb_cam_x = Some(init_layout.camera_x);
                self.switcher_classic_hover = None;
                self.switcher_classic_scales = [0.0; 5];
                self.switcher_classic_slide = 0.0;
                self.switcher_classic_animating = false;
                self.prewarm_switcher_around(curr_idx);

                if let Some(id) = self.switcher_window_id {
                    return cosmic::iced::window::gain_focus(id);
                }

                self.closing_switcher_window_id = None;

                if !self.uses_mpvpaper() {
                    let mut win_settings = cosmic::iced::window::Settings::default();
                    win_settings.size = cosmic::iced::Size::new(def_w, def_h);
                    win_settings.decorations = false;
                    win_settings.transparent = true;
                    win_settings.resizable = false;
                    win_settings.fullscreen = true;
                    win_settings.exit_on_close_request = false;
                    win_settings.level = cosmic::iced::window::Level::AlwaysOnTop;
                    #[cfg(target_os = "linux")]
                    {
                        win_settings.platform_specific.application_id =
                            "io.github.antwny.aura".to_string();
                    }

                    let (new_id, open_task) = cosmic::iced::window::open(win_settings);
                    self.switcher_window_id = Some(new_id);
                    return Task::batch(vec![
                        open_task.discard(),
                        cosmic::iced::window::gain_focus(new_id),
                    ]);
                }

                let id = cosmic::iced::window::Id::unique();
                self.switcher_window_id = Some(id);

                let is_fullscreen_overlay = matches!(
                    self.config.switcher_style,
                    crate::config::SwitcherStyle::Cinematic
                        | crate::config::SwitcherStyle::Honeycomb
                );
                let surface_action = app_layer_shell(
                    move |_app: &AuraApp| LiveSettings {
                        blur: Some(is_fullscreen_overlay),
                        ..Default::default()
                    },
                    move |_app: &mut AuraApp| {
                        let mut settings = SctkLayerSurfaceSettings {
                            id,
                            layer: Layer::Overlay,
                            keyboard_interactivity: KeyboardInteractivity::Exclusive,
                            anchor: Anchor::TOP
                                .union(Anchor::BOTTOM)
                                .union(Anchor::LEFT)
                                .union(Anchor::RIGHT),
                            margin: IcedMargin::default(),
                            size: None,
                            namespace: "aura-switcher".to_string(),
                            ..Default::default()
                        };
                        if is_fullscreen_overlay {
                            settings.exclusive_zone = -1;
                            settings.size_limits = cosmic::iced::Limits::NONE
                                .min_width(1.0)
                                .min_height(1.0)
                                .max_width(f32::INFINITY)
                                .max_height(f32::INFINITY);
                        }
                        settings
                    },
                    None,
                );

                return Task::done(cosmic::Action::Cosmic(cosmic::app::Action::Surface(
                    surface_action,
                )));
            }

            Message::CloseQuickSwitcher => {
                self.switcher_scroll_accum = 0.0;
                self.switcher_last_scroll = None;
                self.switcher_last_event_time = None;
                self.switcher_cursor_position = None;
                self.switcher_edge_scroll_dir = 0;
                self.switcher_last_edge_scroll = None;
                self.switcher_active_output = None;
                self.switcher_cinematic_hover = None;
                self.switcher_cinematic_animating = false;
                self.switcher_cinematic_scales = [0.0; 7];
                self.switcher_cinematic_slide = 0.0;
                self.switcher_honeycomb_hover = None;
                self.switcher_honeycomb_animating = false;
                self.switcher_honeycomb_cam_x = None;
                self.switcher_classic_hover = None;
                self.switcher_classic_scales = [0.0; 5];
                self.switcher_classic_slide = 0.0;
                self.switcher_classic_animating = false;
                crate::scanner::thumbs::trim_memory();
                if let Some(id) = self.switcher_window_id.take() {
                    self.closing_switcher_window_id = Some(id);
                    if !self.uses_mpvpaper() {
                        return cosmic::iced::window::close(id);
                    } else {
                        return Task::done(cosmic::Action::Cosmic(cosmic::app::Action::Surface(
                            destroy_layer_shell(id),
                        )));
                    }
                }
            }

            Message::ToggleQuickSwitcher => {
                if self.switcher_window_id.is_some() {
                    return Task::done(cosmic::Action::App(Message::CloseQuickSwitcher));
                } else {
                    return Task::done(cosmic::Action::App(Message::OpenQuickSwitcher));
                }
            }

            Message::SwitcherPrev => {
                let n = self.switcher_pool().len();
                if n > 0 {
                    self.switcher_index = (self.switcher_index + n - 1) % n;
                    self.switcher_cinematic_hover = None;
                    self.switcher_cinematic_animating = true;
                    self.switcher_cinematic_scales = [0.0; 7];
                    self.switcher_cinematic_slide =
                        (self.switcher_cinematic_slide - 200.0).clamp(-240.0, 240.0);
                    self.prewarm_switcher_around(self.switcher_index);
                    if self.config.switcher_style == crate::config::SwitcherStyle::Cinematic {
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    } else if self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb
                    {
                        self.switcher_honeycomb_animating = true;
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    } else if self.config.switcher_style == crate::config::SwitcherStyle::Classic {
                        self.switcher_classic_animating = true;
                        self.switcher_classic_slide =
                            (self.switcher_classic_slide - 32.0).clamp(-40.0, 40.0);
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    }
                }
            }

            Message::SwitcherNext => {
                let n = self.switcher_pool().len();
                if n > 0 {
                    self.switcher_index = (self.switcher_index + 1) % n;
                    self.switcher_cinematic_hover = None;
                    self.switcher_cinematic_animating = true;
                    self.switcher_cinematic_scales = [0.0; 7];
                    self.switcher_cinematic_slide =
                        (self.switcher_cinematic_slide + 200.0).clamp(-240.0, 240.0);
                    self.prewarm_switcher_around(self.switcher_index);
                    if self.config.switcher_style == crate::config::SwitcherStyle::Cinematic {
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    } else if self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb
                    {
                        self.switcher_honeycomb_animating = true;
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    } else if self.config.switcher_style == crate::config::SwitcherStyle::Classic {
                        self.switcher_classic_animating = true;
                        self.switcher_classic_slide =
                            (self.switcher_classic_slide + 32.0).clamp(-40.0, 40.0);
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    }
                }
            }

            Message::SwitcherPrevCol => {
                let n = self.switcher_pool().len();
                if n > 0 {
                    let rows = crate::ui::switcher::HoneycombLayout::ROWS_PER_COL;
                    let step = rows.min(n);
                    self.switcher_index = self.switcher_index.saturating_sub(step);
                    self.prewarm_switcher_around(self.switcher_index);
                    if self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb {
                        self.switcher_honeycomb_animating = true;
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    }
                }
            }

            Message::SwitcherNextCol => {
                let n = self.switcher_pool().len();
                if n > 0 {
                    let rows = crate::ui::switcher::HoneycombLayout::ROWS_PER_COL;
                    let step = rows.min(n);
                    self.switcher_index = (self.switcher_index + step).min(n - 1);
                    self.prewarm_switcher_around(self.switcher_index);
                    if self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb {
                        self.switcher_honeycomb_animating = true;
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    }
                }
            }

            Message::SwitcherSelect(idx) => {
                let pool = self.switcher_pool();
                if idx < pool.len() {
                    self.switcher_index = idx;
                    self.prewarm_switcher_around(self.switcher_index);
                    if self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb {
                        self.switcher_honeycomb_animating = true;
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    } else if self.config.switcher_style == crate::config::SwitcherStyle::Classic {
                        self.switcher_classic_animating = true;
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    }
                }
            }

            Message::SwitcherApplyIndex(idx) => {
                let mut tasks = Vec::new();
                let pool = self.switcher_pool();
                if let Some(video) = pool.get(idx) {
                    tasks.push(Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                        video_path: video.path.clone(),
                        output: self.selected_output.clone(),
                    })));
                }
                if let Some(id) = self.switcher_window_id.take() {
                    self.closing_switcher_window_id = Some(id);
                    self.switcher_active_output = None;
                    if !self.uses_mpvpaper() {
                        tasks.push(cosmic::iced::window::close(id));
                    } else {
                        tasks.push(Task::done(cosmic::Action::Cosmic(
                            cosmic::app::Action::Surface(destroy_layer_shell(id)),
                        )));
                    }
                }
                crate::scanner::thumbs::trim_memory();
                return Task::batch(tasks);
            }

            Message::SwitcherApply => {
                return Task::done(cosmic::Action::App(Message::SwitcherApplyIndex(
                    self.switcher_index,
                )));
            }

            Message::SwitcherNoop => {
                return Task::none();
            }

            Message::SwitcherTogglePause => {
                let now_paused = self.engine_guard().toggle_pause();
                self.is_paused = now_paused;
                let current_title = self
                    .config
                    .current
                    .as_ref()
                    .and_then(|c| {
                        std::path::Path::new(c)
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                    })
                    .unwrap_or_else(|| "Video".into());
                self.tray_controller.update_state(
                    current_title,
                    now_paused,
                    self.config.current.is_some(),
                );
            }

            Message::SwitcherToggleFavorite => {
                let pool = self.switcher_pool();
                if let Some(video) = pool.get(self.switcher_index) {
                    let path = video.path.clone();
                    return Task::done(cosmic::Action::App(Message::ToggleFavorite(path)));
                }
            }

            Message::SwitcherKeyPressed { window, key } => {
                if self.switcher_window_id == Some(window) {
                    let is_honeycomb =
                        self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb;
                    match key {
                        cosmic::iced::keyboard::Key::Named(
                            cosmic::iced::keyboard::key::Named::ArrowLeft,
                        ) => {
                            if is_honeycomb {
                                return Task::done(cosmic::Action::App(Message::SwitcherPrevCol));
                            } else {
                                return Task::done(cosmic::Action::App(Message::SwitcherPrev));
                            }
                        }
                        cosmic::iced::keyboard::Key::Named(
                            cosmic::iced::keyboard::key::Named::ArrowRight,
                        ) => {
                            if is_honeycomb {
                                return Task::done(cosmic::Action::App(Message::SwitcherNextCol));
                            } else {
                                return Task::done(cosmic::Action::App(Message::SwitcherNext));
                            }
                        }
                        cosmic::iced::keyboard::Key::Named(
                            cosmic::iced::keyboard::key::Named::ArrowUp,
                        ) => {
                            return Task::done(cosmic::Action::App(Message::SwitcherPrev));
                        }
                        cosmic::iced::keyboard::Key::Named(
                            cosmic::iced::keyboard::key::Named::ArrowDown,
                        ) => {
                            return Task::done(cosmic::Action::App(Message::SwitcherNext));
                        }
                        cosmic::iced::keyboard::Key::Named(
                            cosmic::iced::keyboard::key::Named::Enter,
                        ) => {
                            return Task::done(cosmic::Action::App(Message::SwitcherApply));
                        }
                        cosmic::iced::keyboard::Key::Named(
                            cosmic::iced::keyboard::key::Named::Escape,
                        ) => {
                            return Task::done(cosmic::Action::App(Message::CloseQuickSwitcher));
                        }
                        cosmic::iced::keyboard::Key::Character(ref c) if c == " " => {
                            return Task::done(cosmic::Action::App(Message::SwitcherTogglePause));
                        }
                        cosmic::iced::keyboard::Key::Character(ref c)
                            if c.eq_ignore_ascii_case("f") =>
                        {
                            return Task::done(cosmic::Action::App(
                                Message::SwitcherToggleFavorite,
                            ));
                        }
                        cosmic::iced::keyboard::Key::Character(ref c)
                            if c.eq_ignore_ascii_case("a") =>
                        {
                            if is_honeycomb {
                                return Task::done(cosmic::Action::App(Message::SwitcherPrevCol));
                            } else {
                                return Task::done(cosmic::Action::App(Message::SwitcherPrev));
                            }
                        }
                        cosmic::iced::keyboard::Key::Character(ref c)
                            if c.eq_ignore_ascii_case("d") =>
                        {
                            if is_honeycomb {
                                return Task::done(cosmic::Action::App(Message::SwitcherNextCol));
                            } else {
                                return Task::done(cosmic::Action::App(Message::SwitcherNext));
                            }
                        }
                        cosmic::iced::keyboard::Key::Character(ref c)
                            if c.eq_ignore_ascii_case("w") =>
                        {
                            return Task::done(cosmic::Action::App(Message::SwitcherPrev));
                        }
                        cosmic::iced::keyboard::Key::Character(ref c)
                            if c.eq_ignore_ascii_case("s") =>
                        {
                            return Task::done(cosmic::Action::App(Message::SwitcherNext));
                        }
                        _ => {}
                    }
                }
            }

            Message::SwitcherUnfocused(id) => {
                if self.switcher_window_id == Some(id) {
                    return Task::done(cosmic::Action::App(Message::CloseQuickSwitcher));
                }
                if self.core.main_window_id() == Some(id) {
                    self.sidebar_hovered_page = None;
                }
            }

            Message::SwitcherWheelScrolled { window, delta } => {
                if self.switcher_window_id == Some(window) {
                    const SCROLL_COOLDOWN: std::time::Duration =
                        std::time::Duration::from_millis(130);
                    const GESTURE_TIMEOUT: std::time::Duration =
                        std::time::Duration::from_millis(220);

                    let now = Instant::now();
                    if let Some(last_event) = self.switcher_last_event_time {
                        if now.duration_since(last_event) > GESTURE_TIMEOUT {
                            self.switcher_scroll_accum = 0.0;
                        }
                    }
                    self.switcher_last_event_time = Some(now);

                    let is_vertical =
                        matches!(self.config.switcher_position.as_str(), "left" | "right");

                    let increment = match delta {
                        cosmic::iced::mouse::ScrollDelta::Lines { x, y } => {
                            let dir = if is_vertical {
                                if y.abs() >= x.abs() {
                                    -y
                                } else {
                                    x
                                }
                            } else {
                                if x.abs() >= y.abs() {
                                    x
                                } else {
                                    -y
                                }
                            };
                            dir * SWITCHER_SCROLL_THRESHOLD
                        }
                        cosmic::iced::mouse::ScrollDelta::Pixels { x, y } => {
                            if is_vertical {
                                if y.abs() >= x.abs() {
                                    -y
                                } else {
                                    x
                                }
                            } else {
                                if x.abs() >= y.abs() {
                                    x
                                } else {
                                    -y
                                }
                            }
                        }
                    };

                    self.switcher_scroll_accum =
                        accumulate_switcher_scroll(self.switcher_scroll_accum, increment);

                    let can_step = match self.switcher_last_scroll {
                        Some(last) => now.duration_since(last) >= SCROLL_COOLDOWN,
                        None => true,
                    };

                    if can_step {
                        let step = switcher_scroll_step(self.switcher_scroll_accum);
                        if step != 0 {
                            self.switcher_scroll_accum = 0.0;
                            self.switcher_last_scroll = Some(now);
                            if self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb
                            {
                                return Task::done(cosmic::Action::App(if step > 0 {
                                    Message::SwitcherNextCol
                                } else {
                                    Message::SwitcherPrevCol
                                }));
                            } else {
                                return Task::done(cosmic::Action::App(if step > 0 {
                                    Message::SwitcherNext
                                } else {
                                    Message::SwitcherPrev
                                }));
                            }
                        }
                    }
                }
            }

            Message::SwitcherMouseClicked(window) => {
                if self.switcher_window_id == Some(window)
                    && self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb
                {
                    let pool = self.switcher_pool();
                    let n = pool.len();
                    if let Some(pos) = self.switcher_cursor_position {
                        let stored_w = f32::from_bits(
                            crate::ui::switcher::SWITCHER_LOGICAL_WIDTH
                                .load(std::sync::atomic::Ordering::Relaxed),
                        );
                        let stored_h = f32::from_bits(
                            crate::ui::switcher::SWITCHER_LOGICAL_HEIGHT
                                .load(std::sync::atomic::Ordering::Relaxed),
                        );
                        let width = if stored_w > 100.0 {
                            stored_w
                        } else if self.switcher_window_width > 100.0 {
                            self.switcher_window_width
                        } else {
                            1366.0
                        };
                        let height = if stored_h > 100.0 {
                            stored_h
                        } else if self.switcher_window_height > 100.0 {
                            self.switcher_window_height
                        } else {
                            768.0
                        };
                        let mut layout = crate::ui::switcher::HoneycombLayout::new(
                            width,
                            height,
                            n,
                            self.switcher_index,
                        );
                        if let Some(cam_x) = self.switcher_honeycomb_cam_x {
                            layout = layout.with_camera_x(cam_x);
                        }
                        if let Some(idx) = layout.hit_test_with_hover(
                            n,
                            pos.x,
                            pos.y,
                            self.switcher_honeycomb_hover,
                        ) {
                            return Task::done(cosmic::Action::App(Message::SwitcherApplyIndex(
                                idx,
                            )));
                        } else {
                            return Task::done(cosmic::Action::App(Message::CloseQuickSwitcher));
                        }
                    } else {
                        return Task::done(cosmic::Action::App(Message::CloseQuickSwitcher));
                    }
                }
            }

            Message::SwitcherCursorMoved { window, position } => {
                if self.switcher_window_id == Some(window) {
                    self.switcher_cursor_position = Some(position);
                    if self.config.switcher_style == crate::config::SwitcherStyle::Cinematic {
                        let pool_len = self.switcher_pool().len();
                        let stored_w = f32::from_bits(
                            crate::ui::switcher::SWITCHER_LOGICAL_WIDTH
                                .load(std::sync::atomic::Ordering::Relaxed),
                        );
                        let stored_h = f32::from_bits(
                            crate::ui::switcher::SWITCHER_LOGICAL_HEIGHT
                                .load(std::sync::atomic::Ordering::Relaxed),
                        );
                        let win_w = if stored_w > 100.0 {
                            stored_w
                        } else if self.switcher_window_width > 100.0 {
                            self.switcher_window_width
                        } else {
                            1366.0
                        };
                        let win_h = if stored_h > 100.0 {
                            stored_h
                        } else if self.switcher_window_height > 100.0 {
                            self.switcher_window_height
                        } else {
                            768.0
                        };
                        let new_hover = crate::ui::switcher::cinematic_hit_test(
                            win_w,
                            win_h,
                            position.x,
                            position.y,
                            self.switcher_cinematic_slide,
                            &self.switcher_cinematic_scales,
                            pool_len,
                        );
                        if self.switcher_cinematic_hover != new_hover {
                            self.switcher_cinematic_hover = new_hover;
                            self.switcher_cinematic_animating = true;
                            // Dispatch an immediate tick to bootstrap the animation loop.
                            // Without this, animating=true only registers the 60 FPS subscription
                            // on the NEXT render cycle — the first lerp frame is never executed
                            // and the cards appear frozen until some other event fires.
                            return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                        }
                    } else if self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb
                    {
                        let pool_len = self.switcher_pool().len();
                        let stored_w = f32::from_bits(
                            crate::ui::switcher::SWITCHER_LOGICAL_WIDTH
                                .load(std::sync::atomic::Ordering::Relaxed),
                        );
                        let stored_h = f32::from_bits(
                            crate::ui::switcher::SWITCHER_LOGICAL_HEIGHT
                                .load(std::sync::atomic::Ordering::Relaxed),
                        );
                        let width = if stored_w > 100.0 {
                            stored_w
                        } else if self.switcher_window_width > 100.0 {
                            self.switcher_window_width
                        } else {
                            1366.0
                        };
                        let height = if stored_h > 100.0 {
                            stored_h
                        } else if self.switcher_window_height > 100.0 {
                            self.switcher_window_height
                        } else {
                            768.0
                        };

                        let mut layout = crate::ui::switcher::HoneycombLayout::new(
                            width,
                            height,
                            pool_len,
                            self.switcher_index,
                        );
                        if let Some(cam_x) = self.switcher_honeycomb_cam_x {
                            layout = layout.with_camera_x(cam_x);
                        }
                        let new_hover = layout.hit_test_with_hover(
                            pool_len,
                            position.x,
                            position.y,
                            self.switcher_honeycomb_hover,
                        );
                        if self.switcher_honeycomb_hover != new_hover {
                            self.switcher_honeycomb_hover = new_hover;
                        }

                        let prev_dir = self.switcher_edge_scroll_dir;
                        let new_dir = switcher_edge_direction(width, position.x);
                        self.switcher_edge_scroll_dir = new_dir;

                        if new_dir != 0 && prev_dir == 0 {
                            let now = Instant::now();
                            let should_step = self
                                .switcher_last_edge_scroll
                                .map(|last| now.duration_since(last) > Duration::from_millis(180))
                                .unwrap_or(true);
                            if should_step {
                                let rows = crate::ui::switcher::HoneycombLayout::ROWS_PER_COL;
                                let total_cols = (pool_len + rows - 1) / rows;
                                let sel_col = self.switcher_index / rows;
                                if new_dir > 0 && sel_col + 1 < total_cols {
                                    self.switcher_last_edge_scroll = Some(now);
                                    return Task::done(cosmic::Action::App(
                                        Message::SwitcherNextCol,
                                    ));
                                } else if new_dir < 0 && sel_col > 0 {
                                    self.switcher_last_edge_scroll = Some(now);
                                    return Task::done(cosmic::Action::App(
                                        Message::SwitcherPrevCol,
                                    ));
                                }
                            }
                        }
                    }
                }
            }

            Message::SwitcherCursorLeft(window) => {
                if self.core.main_window_id() == Some(window) {
                    self.sidebar_hovered_page = None;
                }
                if self.switcher_window_id == Some(window) {
                    self.switcher_cursor_position = None;
                    self.switcher_edge_scroll_dir = 0;
                    if self.switcher_cinematic_hover.is_some() {
                        self.switcher_cinematic_hover = None;
                        self.switcher_cinematic_animating = true;
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    }
                    if self.switcher_honeycomb_hover.is_some() {
                        self.switcher_honeycomb_hover = None;
                    }
                    if self.switcher_classic_hover.is_some() {
                        self.switcher_classic_hover = None;
                        self.switcher_classic_animating = true;
                        return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                    }
                }
            }

            Message::SwitcherCinematicHover(offset) => {
                if self.switcher_cinematic_hover != offset {
                    self.switcher_cinematic_hover = offset;
                    self.switcher_cinematic_animating = true;
                }
            }

            Message::SwitcherCinematicLeave(offset) => {
                if self.switcher_cinematic_hover == Some(offset) {
                    self.switcher_cinematic_hover = None;
                    self.switcher_cinematic_animating = true;
                }
            }

            Message::SwitcherClassicHover(offset) => {
                if self.switcher_classic_hover != offset {
                    self.switcher_classic_hover = offset;
                    self.switcher_classic_animating = true;
                    return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                }
            }

            Message::SwitcherClassicLeave(offset) => {
                if self.switcher_classic_hover == Some(offset) {
                    self.switcher_classic_hover = None;
                    self.switcher_classic_animating = true;
                    return Task::done(cosmic::Action::App(Message::SwitcherAnimTick));
                }
            }

            Message::SwitcherAnimTick => {
                if self.switcher_window_id.is_some() {
                    if self.config.switcher_style == crate::config::SwitcherStyle::Cinematic {
                        let mut any_animating = false;

                        // 1. Decay slide offset smoothly towards 0.0 with crisp, natural momentum
                        if self.switcher_cinematic_slide.abs() > 1.0 {
                            self.switcher_cinematic_slide *= 0.68;
                            if self.switcher_cinematic_slide.abs() <= 1.0 {
                                self.switcher_cinematic_slide = 0.0;
                            }
                            any_animating = true;
                        } else if self.switcher_cinematic_slide != 0.0 {
                            self.switcher_cinematic_slide = 0.0;
                            any_animating = true;
                        }

                        // 2. Re-evaluate hit test if cursor is on window
                        if let Some(pos) = self.switcher_cursor_position {
                            let pool_len = self.switcher_pool().len();
                            let stored_w = f32::from_bits(
                                crate::ui::switcher::SWITCHER_LOGICAL_WIDTH
                                    .load(std::sync::atomic::Ordering::Relaxed),
                            );
                            let stored_h = f32::from_bits(
                                crate::ui::switcher::SWITCHER_LOGICAL_HEIGHT
                                    .load(std::sync::atomic::Ordering::Relaxed),
                            );
                            let win_w = if stored_w > 100.0 {
                                stored_w
                            } else if self.switcher_window_width > 100.0 {
                                self.switcher_window_width
                            } else {
                                1366.0
                            };
                            let win_h = if stored_h > 100.0 {
                                stored_h
                            } else if self.switcher_window_height > 100.0 {
                                self.switcher_window_height
                            } else {
                                768.0
                            };
                            let new_hover = crate::ui::switcher::cinematic_hit_test(
                                win_w,
                                win_h,
                                pos.x,
                                pos.y,
                                self.switcher_cinematic_slide,
                                &self.switcher_cinematic_scales,
                                pool_len,
                            );
                            if self.switcher_cinematic_hover != new_hover {
                                self.switcher_cinematic_hover = new_hover;
                                any_animating = true;
                            }
                        }

                        // 3. Lerp scales towards hover targets
                        for (i, current) in self.switcher_cinematic_scales.iter_mut().enumerate() {
                            let offset = (i as i32) - 3;
                            let target = if self.switcher_cinematic_hover == Some(offset) {
                                1.0
                            } else {
                                0.0
                            };
                            let (next, animating) =
                                crate::ui::switcher::cinematic_lerp_step(*current, target);
                            *current = next;
                            if animating {
                                any_animating = true;
                            }
                        }

                        self.switcher_cinematic_animating = any_animating;
                    } else if self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb
                    {
                        let pool_len = self.switcher_pool().len();
                        if pool_len > 0 {
                            let stored_w = f32::from_bits(
                                crate::ui::switcher::SWITCHER_LOGICAL_WIDTH
                                    .load(std::sync::atomic::Ordering::Relaxed),
                            );
                            let stored_h = f32::from_bits(
                                crate::ui::switcher::SWITCHER_LOGICAL_HEIGHT
                                    .load(std::sync::atomic::Ordering::Relaxed),
                            );
                            let win_w = if stored_w > 100.0 {
                                stored_w
                            } else if self.switcher_window_width > 100.0 {
                                self.switcher_window_width
                            } else {
                                1366.0
                            };
                            let win_h = if stored_h > 100.0 {
                                stored_h
                            } else if self.switcher_window_height > 100.0 {
                                self.switcher_window_height
                            } else {
                                768.0
                            };

                            let layout = crate::ui::switcher::HoneycombLayout::new(
                                win_w,
                                win_h,
                                pool_len,
                                self.switcher_index,
                            );
                            let target_cam_x = layout.camera_x;
                            let current_cam_x =
                                self.switcher_honeycomb_cam_x.unwrap_or(target_cam_x);

                            let diff = target_cam_x - current_cam_x;
                            if diff.abs() > 0.5 {
                                self.switcher_honeycomb_cam_x = Some(current_cam_x + diff * 0.22);
                                self.switcher_honeycomb_animating = true;
                            } else {
                                self.switcher_honeycomb_cam_x = Some(target_cam_x);
                                self.switcher_honeycomb_animating = false;
                            }

                            if let Some(pos) = self.switcher_cursor_position {
                                let active_layout =
                                    if let Some(cam_x) = self.switcher_honeycomb_cam_x {
                                        layout.with_camera_x(cam_x)
                                    } else {
                                        layout
                                    };
                                let new_hover = active_layout.hit_test_with_hover(
                                    pool_len,
                                    pos.x,
                                    pos.y,
                                    self.switcher_honeycomb_hover,
                                );
                                if self.switcher_honeycomb_hover != new_hover {
                                    self.switcher_honeycomb_hover = new_hover;
                                }
                            }
                        } else {
                            self.switcher_honeycomb_animating = false;
                        }
                    } else if self.config.switcher_style == crate::config::SwitcherStyle::Classic {
                        let mut any_animating = false;

                        // 1. Decay slide momentum smoothly towards 0.0
                        if self.switcher_classic_slide.abs() > 1.0 {
                            self.switcher_classic_slide *= 0.70;
                            if self.switcher_classic_slide.abs() <= 1.0 {
                                self.switcher_classic_slide = 0.0;
                            }
                            any_animating = true;
                        } else if self.switcher_classic_slide != 0.0 {
                            self.switcher_classic_slide = 0.0;
                            any_animating = true;
                        }

                        // 2. Lerp hover scales for 5 slots
                        for (i, current) in self.switcher_classic_scales.iter_mut().enumerate() {
                            let offset = (i as i32) - 2;
                            let target = if self.switcher_classic_hover == Some(offset) {
                                1.0
                            } else {
                                0.0
                            };
                            let (next, animating) =
                                crate::ui::switcher::classic_lerp_step(*current, target);
                            *current = next;
                            if animating {
                                any_animating = true;
                            }
                        }

                        self.switcher_classic_animating = any_animating;
                    }
                } else {
                    self.switcher_cinematic_animating = false;
                    self.switcher_honeycomb_animating = false;
                    self.switcher_classic_animating = false;
                }
            }

            Message::SwitcherEdgeScrollTick => {
                if self.switcher_window_id.is_some()
                    && self.config.switcher_style == crate::config::SwitcherStyle::Honeycomb
                {
                    let pool_len = self.switcher_pool().len();
                    let rows = crate::ui::switcher::HoneycombLayout::ROWS_PER_COL;
                    let total_cols = (pool_len + rows - 1) / rows;
                    let sel_col = self.switcher_index / rows;
                    let now = Instant::now();
                    if self.switcher_edge_scroll_dir > 0 && sel_col + 1 < total_cols {
                        self.switcher_last_edge_scroll = Some(now);
                        return Task::done(cosmic::Action::App(Message::SwitcherNextCol));
                    } else if self.switcher_edge_scroll_dir < 0 && sel_col > 0 {
                        self.switcher_last_edge_scroll = Some(now);
                        return Task::done(cosmic::Action::App(Message::SwitcherPrevCol));
                    }
                }
            }

            Message::SwitcherResized {
                window,
                size,
                position,
            } => {
                if self.switcher_window_id == Some(window) {
                    self.switcher_window_width = size.width;
                    self.switcher_window_height = size.height;
                    if let Some(position) = position {
                        let center_x = position.x + size.width / 2.0;
                        let center_y = position.y + size.height / 2.0;
                        let matched = self
                            .outputs
                            .iter()
                            .find(|output| {
                                center_x >= output.x as f32
                                    && center_x < output.x as f32 + output.width as f32
                                    && center_y >= output.y as f32
                                    && center_y < output.y as f32 + output.height as f32
                            })
                            .or_else(|| {
                                self.outputs.iter().min_by(|a, b| {
                                    let distance = |output: &MonitorOutput| {
                                        let x = output.x as f32 + output.width as f32 / 2.0;
                                        let y = output.y as f32 + output.height as f32 / 2.0;
                                        (x - center_x).powi(2) + (y - center_y).powi(2)
                                    };
                                    distance(a).total_cmp(&distance(b))
                                })
                            });
                        if let Some(matched) = matched {
                            self.switcher_active_output = Some(matched.name.clone());
                        }
                    }
                }
            }

            Message::SelectTrayClickAction(action) => {
                self.config.tray_click_action = action;
                let _ = self.config.save();
            }

            Message::ToggleSwitcherOnlyFavorites(only_favs) => {
                self.config.switcher_only_favorites = only_favs;
                let _ = self.config.save();
            }

            Message::SelectSwitcherPosition(pos) => {
                self.config.switcher_position = pos;
                let _ = self.config.save();
            }

            Message::SelectSwitcherStyle(style) => {
                self.config.switcher_style = style;
                let _ = self.config.save();
            }

            Message::CopySwitcherCommand => {
                let msg = self.language.settings_switcher_copied().to_string();
                let command = crate::appimage::switcher_command();
                return Task::batch([
                    cosmic::iced::clipboard::write(command),
                    self.notify(msg),
                ]);
            }

            Message::WindowCloseRequested(id) => {
                if self.switcher_window_id == Some(id)
                    || self.closing_switcher_window_id == Some(id)
                {
                    self.switcher_window_id = None;
                    self.closing_switcher_window_id = Some(id);
                    self.switcher_cursor_position = None;
                    self.switcher_edge_scroll_dir = 0;
                    self.switcher_last_edge_scroll = None;
                    self.switcher_active_output = None;
                    crate::scanner::thumbs::trim_memory();
                    if !self.uses_mpvpaper() {
                        return cosmic::iced::window::close(id);
                    } else {
                        return Task::done(cosmic::Action::Cosmic(cosmic::app::Action::Surface(
                            destroy_layer_shell(id),
                        )));
                    }
                }
                if self.core().main_window_id() == Some(id) {
                    self.is_window_open = false;
                    self.core_mut().set_main_window_id(None);
                    self.core_mut().window.is_maximized = false;
                    self.core_mut().window.sharp_corners = false;
                    crate::scanner::thumbs::trim_memory();
                    if self.config.keep_running_on_close {
                        return cosmic::iced::window::close(id);
                    } else {
                        if self.pending_volume.take().is_some() {
                            let _ = self.config.save();
                        }
                        self.effects_manager.stop();
                        std::process::exit(0);
                    }
                }
                crate::scanner::thumbs::trim_memory();
                return cosmic::iced::window::close(id);
            }

            Message::WindowClosed(id) => {
                if self.switcher_window_id == Some(id) {
                    self.switcher_window_id = None;
                    self.switcher_cursor_position = None;
                    self.switcher_edge_scroll_dir = 0;
                    self.switcher_last_edge_scroll = None;
                }
                if self.closing_switcher_window_id == Some(id) {
                    self.closing_switcher_window_id = None;
                }
                if self.core().main_window_id() == Some(id) {
                    self.is_window_open = false;
                    self.core_mut().set_main_window_id(None);
                    self.core_mut().window.is_maximized = false;
                    self.core_mut().window.sharp_corners = false;
                }
                crate::scanner::thumbs::trim_memory();
                return Task::none();
            }

            Message::WindowFocused(id) => {
                // Files can be deleted or moved outside Aura while the window
                // is hidden in the tray. Refresh the library when the user
                // comes back to it.
                if self.core.main_window_id() == Some(id) && self.active_page == Page::Library {
                    self.rescan_and_update();
                }
                return Task::none();
            }

            Message::NextWallpaper => {
                return self.rotate_once();
            }

            Message::PrevWallpaper => {
                let pool = self.rotation_pool();
                if !pool.is_empty() {
                    let prev_idx =
                        if self.config.seq_index == 0 || self.config.seq_index >= pool.len() {
                            pool.len() - 1
                        } else {
                            self.config.seq_index - 1
                        };
                    let video_path = pool[prev_idx].clone();
                    self.config.seq_index = prev_idx;
                    let _ = self.config.save();
                    let output = self.selected_output.clone();
                    return Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                        video_path,
                        output,
                    }));
                }
            }

            Message::SetLanguage(lang) => {
                self.language = lang;
                self.config.language = lang.code().to_string();
                let _ = self.config.save();
                self.nav = Self::build_nav(self.language, self.active_page);
                self.tray_controller.set_language(lang);
                return self.set_status(lang.status_lang_changed());
            }

            Message::QuitApp => {
                if self.pending_volume.take().is_some() {
                    let _ = self.config.save();
                }
                self.engine_guard().stop_all();
                self.effects_manager.stop();
                std::process::exit(0);
            }

            Message::OpenGitHub => {
                let _ = open::that_detached("https://github.com/antwny/aura");
            }

            Message::OpenYouTube => {
                let _ = open::that_detached("https://www.youtube.com/@antwny");
            }

            Message::OpenPayPal => {
                let _ = open::that_detached("https://www.paypal.com/donate/?business=antwnyab@gmail.com&no_recurring=0&currency_code=USD");
            }

            Message::OpenUrl(url) => {
                let _ = open::that_detached(url);
            }

            Message::ContributorsLoaded(result) => {
                match result {
                    Ok(people) if people.is_empty() => {
                        self.contributors =
                            crate::online::contributors::ContributorsState::Empty;
                    }
                    Ok(people) => {
                        let urls = crate::online::contributors::avatar_urls(&people);
                        self.contributors =
                            crate::online::contributors::ContributorsState::Loaded(people);
                        if !urls.is_empty() {
                            let client = self.http_client.clone();
                            return Task::perform(
                                async move {
                                    crate::online::contributors::load_avatars(&client, urls)
                                        .await
                                },
                                |avatars| {
                                    cosmic::Action::App(Message::ContributorsAvatarsLoaded(avatars))
                                },
                            );
                        }
                    }
                    Err(error) => {
                        eprintln!("[Aura] No se pudieron cargar los colaboradores: {error}");
                        self.contributors =
                            crate::online::contributors::ContributorsState::Failed;
                    }
                }
            }

            Message::ContributorsAvatarsLoaded(avatars) => {
                if let crate::online::contributors::ContributorsState::Loaded(people) =
                    &mut self.contributors
                {
                    for (person, avatar) in people.iter_mut().zip(avatars) {
                        if person.avatar.is_none() {
                            person.avatar = avatar;
                        }
                    }
                }
            }

            Message::InstallGnomePlugin => {
                return Task::perform(async move {
                    tokio::task::spawn_blocking(crate::engine::gnome::install_plugin)
                        .await.unwrap_or_else(|error| Err(error.to_string()))
                }, |result| cosmic::Action::App(Message::GnomePluginInstalled(result)));
            }
            Message::GnomePluginInstalled(result) => match result {
                Ok(()) => return self.notify(if crate::engine::gnome::plugin_enabled() {
                    "Aura GNOME component installed"
                } else {
                    "Aura GNOME component installed. Log out and back in to activate it."
                }),
                Err(error) => return self.notify_error(error),
            },

            Message::CheckForUpdates { user_initiated } => {
                if matches!(self.update_status, UpdateStatus::Downloading { .. }) {
                    return Task::none();
                }
                self.last_update_check = Some(Instant::now());
                self.update_status = UpdateStatus::Checking;
                self.update_dialog_open = false;
                let client = self.http_client.clone();
                return Task::perform(
                    async move { crate::online::updater::check_latest_release(&client).await },
                    move |res| {
                        cosmic::Action::App(Message::UpdateCheckResult {
                            result: res,
                            user_initiated,
                        })
                    },
                );
            }

            Message::UpdateCheckResult {
                result,
                user_initiated,
            } => match result {
                Ok(release) => {
                    let clean_latest = release.tag.trim_start_matches('v');
                    let current_version = env!("CARGO_PKG_VERSION");
                    if crate::online::updater::is_newer_version(clean_latest, current_version) {
                        self.update_status = UpdateStatus::Available {
                            latest_tag: release.tag.clone(),
                            notes: release.body,
                            download_url: release.download_url.clone(),
                            checksum_url: release.checksum_url.clone(),
                        };
                        if self.is_window_open
                            && (user_initiated
                                || self.update_dialog_shown_tag.as_deref()
                                    != Some(release.tag.as_str()))
                        {
                            self.update_dialog_open = true;
                            self.update_dialog_shown_tag = Some(release.tag);
                        }
                    } else {
                        self.update_status = UpdateStatus::UpToDate;
                        if user_initiated {
                            return self.notify(self.language.about_up_to_date());
                        }
                    }
                }
                Err(e) => {
                    self.update_status = UpdateStatus::Error(e.clone());
                    if user_initiated {
                        return self.notify_error(e);
                    }
                }
            },

            Message::ShowUpdateDialog => {
                if matches!(self.update_status, UpdateStatus::Available { .. }) {
                    self.update_dialog_open = true;
                }
            }
            Message::DismissUpdateDialog => self.update_dialog_open = false,

            Message::PerformGuiUpdate {
                download_url,
                checksum_url,
                version,
            } => {
                self.updated_binary = None;
                if matches!(self.update_status, UpdateStatus::Downloading { .. }) {
                    return Task::none();
                }
                self.update_status = UpdateStatus::Downloading {
                    downloaded: 0,
                    total: None,
                };
                self.update_dialog_open = false;
                self.notice_token = self.notice_token.wrapping_add(1);
                self.notice = Some(Notice {
                    text: self.language.about_updating().into(),
                    action: None,
                    critical: true,
                });
                let client = self.http_client.clone();
                let stream = cosmic::iced::stream::channel(
                    32,
                    move |mut output: cosmic::iced::futures::channel::mpsc::Sender<
                        cosmic::Action<Message>,
                    >| async move {
                        use cosmic::iced::futures::SinkExt;
                        let (tx, mut rx) = tokio::sync::mpsc::channel(16);
                        let handle = tokio::spawn(async move {
                            crate::online::updater::perform_update_with_progress(
                                &client,
                                &download_url,
                                &checksum_url,
                                move |downloaded, total| {
                                    let _ = tx.try_send((downloaded, total));
                                },
                            )
                            .await
                            .map(|path| (version, path))
                        });
                        while let Some((downloaded, total)) = rx.recv().await {
                            let _ = output
                                .send(cosmic::Action::App(Message::GuiUpdateProgress {
                                    downloaded,
                                    total,
                                }))
                                .await;
                        }
                        let result = handle
                            .await
                            .unwrap_or_else(|error| Err(format!("Update task failed: {error}")));
                        let _ = output
                            .send(cosmic::Action::App(Message::GuiUpdateResult(result)))
                            .await;
                    },
                );
                return cosmic::task::stream(stream);
            }

            Message::GuiUpdateProgress { downloaded, total } => {
                if matches!(self.update_status, UpdateStatus::Downloading { .. }) {
                    self.update_status = UpdateStatus::Downloading { downloaded, total };
                    if let Some(notice) = self.notice.as_mut() {
                        let progress = total
                            .filter(|size| *size > 0)
                            .map(|size| {
                                format!("{}%", (downloaded.saturating_mul(100) / size).min(100))
                            })
                            .unwrap_or_else(|| format!("{} MiB", downloaded / (1024 * 1024)));
                        notice.text = format!("{} — {}", self.language.about_updating(), progress);
                    }
                }
            }

            Message::GuiUpdateResult(res) => match res {
                Ok((ver, path)) => {
                    self.updated_binary = Some(PathBuf::from(path));
                    self.update_status = UpdateStatus::UpdatedSuccess {
                        new_version: ver.clone(),
                    };
                    return self.notify_with_action(
                        self.language.about_updated_toast(&ver),
                        self.language.toast_restart_action(),
                        Message::RestartApp,
                    );
                }
                Err(e) => {
                    self.update_status = UpdateStatus::Error(e.clone());
                    return self.notify_error(e);
                }
            },

            Message::RestartApp => {
                let Some(target) = self.updated_binary.as_ref() else {
                    return self
                        .notify_error("No updated Aura executable is available for restart.");
                };
                match crate::restart::schedule(target, !self.is_window_open) {
                    Ok(guard) => {
                        // Keep the pipe open until this process exits. The helper then
                        // starts Aura after D-Bus releases the single-instance name.
                        std::mem::forget(guard);
                        std::process::exit(0);
                    }
                    Err(error) => return self.notify_error(error),
                }
            }

            Message::ApplyWallpaper { video_path, output } => {
                let path_str = video_path.to_string_lossy().to_string();
                eprintln!(
                    "[Aura] apply request output={output} paused={} path={path_str}",
                    self.is_paused
                );

                // If this wallpaper is already running on this output and not paused, do nothing to avoid redundant respawns and toast spam.
                // Desktop-native backends have no mpvpaper process to inspect, so always let them confirm the current wallpaper.
                // Never block the UI thread waiting for the engine: an apply
                // in flight holds that mutex while mpvpaper is starting.
                if self.uses_mpvpaper()
                    && self.backend() != Backend::Static
                    && self.config.wallpapers.get(&output).map(|s| s.as_str()) == Some(&path_str)
                    && !self.is_paused
                    && self.output_is_running_now(&output) != Some(false)
                {
                    eprintln!("[Aura] apply skipped: {output} already shows {path_str}");
                    return Task::none();
                }

                let scaling = self
                    .config
                    .scaling
                    .get(&output)
                    .or_else(|| self.config.scaling.get("*"))
                    .cloned()
                    .unwrap_or_else(|| "fill".into());
                let mute = self.effective_mute();
                let volume = self.config.volume;
                let hwdec = self.config.hwdec.clone();

                // Select the GNOME backend before dispatching the wallpaper worker.
                let is_video = video_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|ext| {
                        crate::scanner::VIDEO_EXTENSIONS.contains(&ext.to_lowercase().as_str())
                    })
                    .unwrap_or(false);
                let backend = self.backend();
                let desktop = self.desktop_environment();
                let kde_desktop = desktop == DesktopEnvironment::Kde;
                let gnome_backend = backend == Backend::Gnome
                    || (backend == Backend::Static && desktop == DesktopEnvironment::Gnome);

                if backend == Backend::Kde || (backend == Backend::Static && kde_desktop) {
                    let token = Self::next_desktop_apply_token(&mut self.kde_apply_tokens, &output);
                    let task_path = video_path.clone();
                    let message_path = video_path.clone();
                    let task_output = output.clone();
                    let message_output = output.clone();
                    let task_scaling = scaling.clone();
                    let auto_pause = self.config.auto_pause;
                    let auto_pause_mode = self.config.auto_pause_mode;
                    let force_static = backend == Backend::Static;
                    let static_fallback = is_video && force_static;
                    let fresh_install = is_video && !force_static && !crate::engine::kde::plugin_current();
                    self.kde_plugin_installing = fresh_install;
                    let install_notice = fresh_install.then(|| self.notify(self.language.kde_plugin_installing_toast()));
                    let plugin_hint = crate::engine::kde::plugin_install_hint();
                    let apply_task = Task::perform(
                        async move {
                            let result = tokio::task::spawn_blocking(move || {
                                if static_fallback {
                                    let poster =
                                        crate::scanner::thumbs::poster_for_media(&task_path)
                                            .ok_or(plugin_hint)?;
                                    crate::engine::kde::set_image_on_output(
                                        &task_output,
                                        &poster,
                                        &task_scaling,
                                    )
                                } else if is_video {
                                    crate::engine::kde::set_video_on_output(
                                        &task_output,
                                        &task_path,
                                        &task_scaling,
                                        mute,
                                        volume,
                                        auto_pause,
                                        auto_pause_mode,
                                    )
                                } else {
                                    crate::engine::kde::set_image_on_output(
                                        &task_output,
                                        &task_path,
                                        &task_scaling,
                                    )
                                }
                            })
                            .await;
                            let result = match result {
                                Ok(result) => result,
                                Err(e) => Err(format!("KDE apply task failed: {}", e)),
                            };
                            Message::KdeApplyFinished {
                                video_path: message_path,
                                output: message_output,
                                token,
                                fresh_install,
                                result,
                            }
                        },
                        move |msg| cosmic::Action::App(msg),
                    );
                    return match install_notice {
                        Some(notice) => Task::batch(vec![notice, apply_task]),
                        None => apply_task,
                    };
                }

                if gnome_backend {
                    let request = crate::engine::gnome::begin_request(&output);
                    let token = Self::next_desktop_apply_token(&mut self.gnome_apply_tokens, &output);
                    let task_path = video_path.clone();
                    let message_path = video_path.clone();
                    let task_output = output.clone();
                    let task_scaling = scaling.clone();
                    let force_static = self.backend() == Backend::Static;
                    return Task::perform(
                        async move {
                            let engine_output = task_output.clone();
                            let result = tokio::task::spawn_blocking(move || {
                                let is_image = task_path
                                    .extension()
                                    .and_then(|e| e.to_str())
                                    .map(|ext| {
                                        crate::scanner::IMAGE_EXTENSIONS
                                            .contains(&ext.to_lowercase().as_str())
                                    })
                                    .unwrap_or(false);
                                if is_image {
                                    crate::engine::gnome::apply(&engine_output, &task_path, &task_scaling, false, true, 0, request)
                                } else if force_static {
                                    let poster =
                                        crate::scanner::thumbs::poster_for_media(&task_path)
                                            .ok_or_else(|| {
                                                "Could not generate a still poster for this video."
                                                    .to_string()
                                            })?;
                                    crate::engine::gnome::apply(&engine_output, &poster, &task_scaling, false, true, 0, request)?;
                                    return crate::engine::gnome::wait_ready(&engine_output, &poster, request);
                                } else {
                                    crate::engine::gnome::apply(
                                        &engine_output,
                                        &task_path,
                                        &task_scaling,
                                        true, mute, volume, request,
                                    )
                                 }?;
                                crate::engine::gnome::wait_ready(&engine_output, &task_path, request)
                            })
                            .await;
                            let result = match result {
                                Ok(result) => result,
                                Err(e) => Err(format!("GNOME apply task failed: {}", e)),
                            };
                            Message::GnomeApplyFinished {
                                video_path: message_path,
                                output: task_output,
                                token,
                                result,
                            }
                        },
                        move |msg| cosmic::Action::App(msg),
                    );
                }

                // Long mpvpaper operations run on the engine worker. The UI
                // thread never waits for an IPC socket, a process spawn or a
                // first-frame barrier.
                let auto_pause = self.config.auto_pause;
                let gpu_preference = self.config.gpu_preference.clone();
                let force_static = backend == Backend::Static;
                let engine = Arc::clone(&self.engine);
                let engine_op_lock = Arc::clone(&self.engine_op_lock);
                let output_for_engine = output.clone();
                let path_for_engine = path_str.clone();
                let path_for_message = video_path.clone();
                let output_for_message = output.clone();
                self.apply_token = self.apply_token.wrapping_add(1);
                let token = self.apply_token;
                self.pending_applies = self.pending_applies.saturating_add(1);

                return Task::perform(
                    async move {
                        let _operation = engine_op_lock.lock().await;
                        let result = tokio::task::spawn_blocking(move || {
                            let engine_path = if force_static {
                                crate::scanner::thumbs::poster_for_media(std::path::Path::new(
                                    &path_for_engine,
                                ))
                                .map(|poster| poster.to_string_lossy().to_string())
                                .unwrap_or_else(|| path_for_engine.clone())
                            } else {
                                path_for_engine.clone()
                            };
                            let mut engine = engine
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                            engine
                                .set_wallpaper(
                                    &output_for_engine,
                                    &engine_path,
                                    &scaling,
                                    mute,
                                    volume,
                                    &hwdec,
                                    auto_pause,
                                    &gpu_preference,
                                )
                                .map_err(|e| e.to_string())
                        })
                        .await;
                        let result = match result {
                            Ok(result) => result,
                            Err(e) => Err(format!("engine worker failed: {}", e)),
                        };
                        Message::EngineApplyFinished {
                            token,
                            video_path: path_for_message,
                            output: output_for_message,
                            result,
                        }
                    },
                    cosmic::Action::App,
                );
            }

            Message::GnomeApplyFinished {
                video_path,
                output,
                token,
                result,
            } => {
                if self.gnome_apply_tokens.get(&output) != Some(&token) {
                    return Task::none();
                }
                match result {
                    Ok(()) => {
                        self.player_reconcile_in_flight = false;
                        let path_str = video_path.to_string_lossy().to_string();
                        return self.finish_wallpaper_applied(&video_path, &output, &path_str);
                    }
                    Err(err_text) => {
                        eprintln!("[Aura] Fallo al aplicar fondo en GNOME: {}", err_text);
                        if err_text == crate::engine::gnome::SESSION_RESTART_REQUIRED {
                            return self.notify(self.language.settings_engine_gnome_status_wait());
                        }
                        let display_msg = self.wallpaper_error_text(&err_text);
                        return self.notify_error(display_msg);
                    }
                }
            }

            Message::KdeApplyFinished {
                video_path,
                output,
                token,
                fresh_install,
                result,
            } => {
                if self.kde_apply_tokens.get(&output) != Some(&token) {
                    return Task::none();
                }
                self.kde_plugin_installing = false;
                match result {
                    Ok(()) => {
                        let path_str = video_path.to_string_lossy().to_string();
                        let task = self.finish_wallpaper_applied(&video_path, &output, &path_str);
                        if fresh_install {
                            let retry_path = video_path.clone();
                            let retry_output = output.clone();
                            return Task::batch(vec![
                                task,
                                Task::perform(
                                    async move {
                                        tokio::time::sleep(Duration::from_secs(4)).await;
                                        Message::KdeRetryApply {
                                            video_path: retry_path,
                                            output: retry_output,
                                            token,
                                        }
                                    },
                                    cosmic::Action::App,
                                ),
                            ]);
                        }
                        return task;
                    }
                    Err(err_text) => {
                        eprintln!("[Aura] Fallo al aplicar fondo en KDE Plasma: {}", err_text);
                        let display_msg = format!("KDE Plasma: {}", err_text);
                        if err_text.contains("Plasma wallpaper component") {
                            return self.notify_with_action(
                                display_msg,
                                self.language.kde_plugin_install_action(),
                                Message::OpenKdePluginPage,
                            );
                        }
                        return self.notify_error(display_msg);
                    }
                }
            }

            Message::KdeRetryApply { video_path, output, token } => {
                if self.kde_apply_tokens.get(&output) == Some(&token)
                    && self.config.wallpapers.get(&output).is_some_and(|path| Path::new(path) == video_path)
                {
                    return Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                        video_path,
                        output,
                    }));
                }
            }

            Message::OpenKdePluginPage => {
                if self.kde_plugin_installing {
                    return Task::none();
                }
                self.kde_plugin_installing = true;
                return Task::perform(crate::engine::kde::install_plugin(), |result| {
                    cosmic::Action::App(Message::KdePluginInstalled(result))
                });
            }

            Message::KdePluginInstalled(result) => {
                self.kde_plugin_installing = false;
                return match result {
                    Ok(()) => {
                        let mut tasks = vec![self.notify(self.language.settings_kde_plugin_ok())];
                        for (output, path) in &self.config.wallpapers {
                            if !is_static_image(Path::new(path)) {
                                tasks.push(Task::done(cosmic::Action::App(
                                    Message::ApplyWallpaper {
                                        video_path: PathBuf::from(path),
                                        output: output.clone(),
                                    },
                                )));
                            }
                        }
                        Task::batch(tasks)
                    }
                    Err(error) => self.notify_error(format!("KDE Plasma: {error}")),
                };
            }

            Message::KdePauseApplied {
                output,
                paused,
                success,
            } => {
                if self.backend() != Backend::Kde {
                    return Task::none();
                }
                let desired = self.desired_pause_for(
                    &output,
                    self.auto_pause_global_reason(),
                    &self.effective_occluded_outputs(),
                );
                if success && paused != desired {
                    // An older asynchronous D-Bus write can finish after a
                    // newer resume. Reassert the current state in that case.
                    self.output_pause_states.insert(output, None);
                    return self.apply_occlusion_state();
                }
                if !success
                    && self.output_pause_states.get(&output).copied().flatten() == Some(paused)
                {
                    self.output_pause_states.insert(output, None);
                }
            }

            Message::EngineApplyFinished {
                token,
                video_path,
                output,
                result,
            } => {
                self.pending_applies = self.pending_applies.saturating_sub(1);
                match result {
                    Ok(_) => {
                        let path_str = video_path.to_string_lossy().to_string();
                        eprintln!("[Aura] apply finished output={output} path={path_str}");
                        return self.finish_wallpaper_applied_with(
                            &video_path,
                            &output,
                            &path_str,
                        );
                    }
                    Err(err_text) => {
                        eprintln!("[Aura] Fallo al aplicar fondo: {}", err_text);
                        if token == self.apply_token {
                            let display_msg = self.wallpaper_error_text(&err_text);
                            return self.notify_error(display_msg);
                        }
                    }
                }
            }

            Message::EngineStopFinished { output } => {
                let msg = match output.as_ref() {
                    Some(out) => self.language.status_stopped_output(out),
                    None => self.language.status_stopped_all().to_string(),
                };
                return self.set_status(msg);
            }

            Message::EnginePauseFinished(now_paused) => {
                self.is_paused = now_paused;
                self.is_manual_pause = now_paused;
                self.manual_paused_outputs.clear();
                self.auto_pause_overrides.clear();
                if now_paused {
                    self.manual_paused_outputs
                        .extend(self.outputs.iter().map(|output| output.name.clone()));
                } else if !self.is_paused_by_occlusion.is_empty() {
                    // Resuming while auto-paused is an explicit override for
                    // the current window layout, not a no-op that re-pauses
                    // 700 ms later.
                    for output in self.pause_targets() {
                        if self.is_paused_by_occlusion.contains(&output) {
                            self.auto_pause_overrides.insert(output);
                        }
                    }
                }
                for output in &self.outputs {
                    self.output_pause_states
                        .insert(output.name.clone(), Some(now_paused));
                }
                self.output_pause_states
                    .insert("*".into(), Some(now_paused));
                let current_title = self
                    .config
                    .current
                    .as_ref()
                    .and_then(|c| {
                        std::path::Path::new(c)
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                    })
                    .unwrap_or_default();
                self.tray_controller.update_state(
                    current_title,
                    now_paused,
                    !self.config.wallpapers.is_empty(),
                );
                let msg = if now_paused {
                    self.language.status_paused()
                } else {
                    self.language.status_resumed()
                };
                let effects_task = self.sync_effects();
                return Task::batch([self.set_status(msg), effects_task]);
            }

            Message::PlaybackRefreshTick => {
                if self.desktop_environment() == DesktopEnvironment::Gnome {
                    return self.update(Message::GnomeRuntimeTick);
                }
                let engine = Arc::clone(&self.engine);
                let engine_op_lock = Arc::clone(&self.engine_op_lock);
                let mut outputs: Vec<String> =
                    self.outputs.iter().map(|o| o.name.clone()).collect();
                if outputs.is_empty() {
                    outputs.push("*".into());
                }
                return Task::perform(
                    async move {
                        let _operation = engine_op_lock.lock().await;
                        tokio::task::spawn_blocking(move || {
                            let mut engine = engine
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                            engine.pause_states_for_outputs(&outputs)
                        })
                        .await
                        .unwrap_or_default()
                    },
                    |states| cosmic::Action::App(Message::PlaybackStatesUpdated(states)),
                );
            }

            Message::PlaybackStatesUpdated(states) => {
                // The one-second IPC refresh is advisory. Auto-pause, manual
                // pause and global reasons are authoritative; otherwise a
                // player that has not finished starting (or briefly fails to
                // answer IPC) overwrites the state and makes the bar icon
                // alternate between play and pause every second.
                let global_reason = self.auto_pause_global_reason();
                let occluded = self.effective_occluded_outputs();
                let mut needs_reconcile = false;
                for (output, observed) in states {
                    let desired = self.desired_pause_for(&output, global_reason, &occluded);
                    match observed {
                        Some(actual) if actual != desired => {
                            // Keep showing the intended state and retry the
                            // actual player state below.
                            self.output_pause_states.insert(output, Some(desired));
                            needs_reconcile = true;
                        }
                        Some(actual) => {
                            self.output_pause_states.insert(output, Some(actual));
                        }
                        None if desired => {
                            self.output_pause_states.insert(output, Some(true));
                        }
                        None => {
                            // Missing IPC is not proof that playback resumed.
                            // Keep the last known state until it is known.
                            self.output_pause_states.entry(output).or_insert(None);
                        }
                    }
                }
                if needs_reconcile {
                    return self.apply_occlusion_state();
                }
            }

            Message::SetPlaybackPaused { paused, output } => {
                if self.backend() != Backend::Gnome {
                    if paused != self.is_paused { return Task::done(cosmic::Action::App(Message::TogglePause)); }
                    return Task::none();
                }
                return Task::perform(async move {
                    let target = output.clone();
                    let success = tokio::task::spawn_blocking(move || crate::engine::gnome::set_paused(&target, paused)).await.unwrap_or(false);
                    Message::GnomeManualPauseApplied { paused, output, success }
                }, cosmic::Action::App);
            }
            Message::GnomeManualPauseApplied { paused, output, success } => {
                if !success { return self.notify_error("GNOME no pudo cambiar la reproducción."); }
                let targets = if output == "*" { self.pause_targets() } else { vec![output] };
                for target in targets {
                    if paused { self.manual_paused_outputs.insert(target.clone()); }
                    else { self.manual_paused_outputs.remove(&target); }
                    self.output_pause_states.insert(target, Some(paused));
                }
                self.is_manual_pause = !self.manual_paused_outputs.is_empty();
                self.is_paused = paused;
                self.sync_tray_playback_state();
                return Task::done(cosmic::Action::App(Message::GnomeRuntimeTick));
            }
            Message::GnomeRuntimeTick => {
                if self.gnome_sync_in_flight { return Task::none(); }
                self.gnome_sync_in_flight = true;
                // Enqueue policy/lyrics from the UI thread with the current config so a
                // slider change made while the async tick is running cannot be overwritten
                // by a stale snapshot when the blocking task finishes.
                crate::engine::gnome::sync_policy(&self.config);
                let config = self.config.clone();
                return Task::perform(async move {
                    let pids = if config.smart_pause { crate::system::game_processes().await } else { Vec::new() };
                    let battery = crate::system::check_on_battery().await.unwrap_or(false);
                    tokio::task::spawn_blocking(move || {
                        crate::engine::gnome::install_plugin()?;
                        crate::engine::gnome::set_game_pids(pids);
                        crate::engine::gnome::set_on_battery(battery);
                        crate::engine::gnome::refresh_runtime()
                    }).await.unwrap_or_else(|e| Err(e.to_string()))
                }, |result| cosmic::Action::App(Message::GnomeRuntimeUpdated(result)));
            }
            Message::GnomeRuntimeUpdated(result) => {
                self.gnome_sync_in_flight = false;
                if let Err(error) = result { eprintln!("[Aura GNOME] {error}"); }
                let runtime = crate::engine::gnome::runtime();
                if let Some(outputs) = runtime["outputs"].as_object() {
                    self.is_paused = outputs.values().any(|v| v["reasons"].as_array().is_some_and(|r| !r.is_empty()));
                    for (name, value) in outputs {
                        self.output_pause_states.insert(name.clone(), Some(value["reasons"].as_array().is_some_and(|r| !r.is_empty())));
                    }
                    self.sync_tray_playback_state();
                }
                self.effects_renderer_status = self.effects_manager.status();
            }

            Message::TogglePause => {
                if self.backend() == Backend::Gnome {
                    let runtime = crate::engine::gnome::runtime();
                    let paused = runtime["outputs"].as_object().is_some_and(|outputs|
                        outputs.values().any(|value| value["reasons"].as_array().is_some_and(|r| !r.is_empty())));
                    return Task::done(cosmic::Action::App(Message::SetPlaybackPaused { paused: !paused, output: "*".into() }));
                }
                if matches!(self.backend(), Backend::Kde | Backend::Gnome) {
                    self.is_manual_pause = !self.is_manual_pause;
                    if self.is_manual_pause {
                        self.manual_paused_outputs
                            .extend(self.outputs.iter().map(|output| output.name.clone()));
                    } else {
                        self.manual_paused_outputs.clear();
                        self.auto_pause_overrides
                            .extend(self.is_paused_by_occlusion.iter().cloned());
                    }
                    return self.apply_occlusion_state();
                }
                if !self.uses_mpvpaper() {
                    return self.set_status(self.language.status_pause_desktop_managed());
                }
                let engine = Arc::clone(&self.engine);
                let engine_op_lock = Arc::clone(&self.engine_op_lock);
                return Task::perform(
                    async move {
                        let _operation = engine_op_lock.lock().await;
                        let paused = tokio::task::spawn_blocking(move || {
                            let mut engine = engine
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                            engine.toggle_pause()
                        })
                        .await
                        .unwrap_or(false);
                        Message::EnginePauseFinished(paused)
                    },
                    cosmic::Action::App,
                );
            }

            Message::TogglePauseTarget(target) => {
                if self.backend() == Backend::Gnome {
                    let runtime = crate::engine::gnome::runtime();
                    let paused = runtime["outputs"][&target]["reasons"].as_array().is_some_and(|r| !r.is_empty());
                    return Task::done(cosmic::Action::App(Message::SetPlaybackPaused { paused: !paused, output: target }));
                }
                if matches!(self.backend(), Backend::Kde | Backend::Gnome) {
                    if !self.manual_paused_outputs.remove(&target) {
                        self.manual_paused_outputs.insert(target);
                    }
                    return self.apply_occlusion_state();
                }
                if !self.uses_mpvpaper() {
                    return self.set_status(self.language.status_pause_desktop_managed());
                }
                let engine = Arc::clone(&self.engine);
                let engine_op_lock = Arc::clone(&self.engine_op_lock);
                let mut output_names: Vec<String> =
                    self.outputs.iter().map(|o| o.name.clone()).collect();
                if target != "*" && !output_names.iter().any(|output| output == &target) {
                    output_names.push(target.clone());
                }
                let wallpapers = self.config.wallpapers.clone();
                let scaling = self.config.scaling.clone();
                let mute = self.effective_mute();
                let volume = self.config.volume;
                let hwdec = self.config.hwdec.clone();
                let auto_pause = self.config.auto_pause;
                let gpu_preference = self.config.gpu_preference.clone();
                let target_for_work = target.clone();
                return Task::perform(
                    async move {
                        let _operation = engine_op_lock.lock().await;
                        tokio::task::spawn_blocking(move || {
                            let mut engine = engine
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                            let current_states = engine.pause_states_for_outputs(&output_names);
                            let pause = if target_for_work == "*" {
                                let any_paused = if output_names.is_empty() {
                                    current_states.get("*").copied().flatten() == Some(true)
                                } else {
                                    output_names.iter().any(|output| {
                                        current_states.get(output).copied().flatten() == Some(true)
                                    })
                                };
                                !any_paused
                            } else {
                                engine.output_pause_state(&target_for_work) != Some(true)
                            };
                            let mut success = true;
                            if target_for_work != "*" && engine.has_wildcard_player() {
                                // A wildcard mpvpaper process is shared by all
                                // displays. Promote its effective wallpaper to
                                // per-output players before pausing one display.
                                for output in &output_names {
                                    if engine.has_output_player(output) {
                                        continue;
                                    }
                                    let was_paused =
                                        engine.output_pause_state(output).unwrap_or(false);
                                    let path =
                                        wallpapers.get(output).or_else(|| wallpapers.get("*"));
                                    let Some(path) = path else {
                                        continue;
                                    };
                                    let fit = scaling
                                        .get(output)
                                        .or_else(|| scaling.get("*"))
                                        .map(String::as_str)
                                        .unwrap_or("fill");
                                    if engine
                                        .set_wallpaper(
                                            output,
                                            path,
                                            fit,
                                            mute,
                                            volume,
                                            &hwdec,
                                            auto_pause,
                                            &gpu_preference,
                                        )
                                        .is_err()
                                    {
                                        success = false;
                                        break;
                                    }
                                    if was_paused {
                                        let _ = engine.set_output_paused(output, true);
                                    }
                                }
                                if success
                                    && output_names
                                        .iter()
                                        .all(|output| engine.has_output_player(output))
                                {
                                    engine.stop_output("*");
                                } else if success {
                                    success = false;
                                }
                            }
                            if success {
                                success = if target_for_work == "*" {
                                    engine.set_all_paused(pause)
                                } else {
                                    engine.set_output_paused(&target_for_work, pause)
                                };
                            }
                            let states = engine.pause_states_for_outputs(&output_names);
                            (success, states)
                        })
                        .await
                        .unwrap_or_else(|_| (false, std::collections::HashMap::new()))
                    },
                    move |(success, states)| {
                        cosmic::Action::App(Message::EnginePauseTargetFinished {
                            target,
                            success,
                            states,
                        })
                    },
                );
            }

            Message::EnginePauseTargetFinished {
                target,
                success,
                states,
            } => {
                self.output_pause_states = states;
                if success {
                    let paused = if target == "*" {
                        !self
                            .output_pause_states
                            .values()
                            .any(|state| *state == Some(false))
                    } else {
                        self.output_pause_states.get(&target).copied().flatten() == Some(true)
                    };
                    if target == "*" || !self.uses_mpvpaper() {
                        self.manual_paused_outputs.clear();
                        if paused {
                            self.manual_paused_outputs
                                .extend(self.outputs.iter().map(|output| output.name.clone()));
                        }
                        self.is_manual_pause = paused;
                    } else if paused {
                        self.manual_paused_outputs.insert(target.clone());
                    } else {
                        self.manual_paused_outputs.remove(&target);
                    }
                    if paused {
                        if target == "*" {
                            self.auto_pause_overrides.clear();
                        } else {
                            self.auto_pause_overrides.remove(&target);
                        }
                    } else if target == "*" {
                        // Keep an explicit resume for every monitor that was
                        // being auto-paused until the window layout changes.
                        for output in self.pause_targets() {
                            if self.is_paused_by_occlusion.contains(&output) {
                                self.auto_pause_overrides.insert(output);
                            }
                        }
                    } else if self.is_paused_by_occlusion.contains(&target) {
                        self.auto_pause_overrides.insert(target.clone());
                    }
                    if target != "*" {
                        self.is_paused = self.is_manual_pause
                            || self.outputs.iter().any(|output| {
                                self.output_pause_states
                                    .get(&output.name)
                                    .copied()
                                    .flatten()
                                    == Some(true)
                            });
                        if self.uses_mpvpaper() {
                            self.is_manual_pause = !self.manual_paused_outputs.is_empty()
                                && self.outputs.iter().all(|output| {
                                    self.manual_paused_outputs.contains(&output.name)
                                });
                        }
                    }
                }
                if target == "*" && success {
                    self.is_paused = !self
                        .output_pause_states
                        .values()
                        .any(|state| *state == Some(false));
                    self.is_manual_pause = self.is_paused;
                }
                if success {
                    self.sync_tray_playback_state();
                }
                let status = if !success {
                    match self.language {
                        crate::i18n::Language::Es => {
                            "No se pudo cambiar la reproducción en esa pantalla."
                        }
                        crate::i18n::Language::En => "Could not change playback on that display.",
                        crate::i18n::Language::Fr => {
                            "Impossible de modifier la lecture sur cet écran."
                        }
                    }
                } else if target == "*"
                    && self
                        .output_pause_states
                        .values()
                        .any(|state| *state == Some(false))
                {
                    match self.language {
                        crate::i18n::Language::Es => "Todos los fondos reanudados.",
                        crate::i18n::Language::En => "All wallpapers resumed.",
                        crate::i18n::Language::Fr => "Tous les fonds ont repris.",
                    }
                } else if target == "*"
                    || self.output_pause_states.get(&target).copied().flatten() == Some(true)
                {
                    self.language.status_paused()
                } else {
                    self.language.status_resumed()
                };
                let effects_task = self.sync_effects();
                return Task::batch([self.set_status(status), effects_task]);
            }

            Message::StopWallpaper(output) => {
                if self.desktop_environment() == DesktopEnvironment::Gnome {
                    crate::engine::gnome::begin_request(output.as_deref().unwrap_or("*"));
                }
                self.bar_popover = None;
                Self::next_desktop_apply_token(
                    &mut self.gnome_apply_tokens,
                    output.as_deref().unwrap_or("*"),
                );
                for token in self.kde_apply_tokens.values_mut() {
                    *token = token.wrapping_add(1);
                }
                let previous_path = self.config.current.clone();
                let stop_all = output.is_none() || output.as_deref() == Some("*");
                if stop_all {
                    self.config.wallpapers.clear();
                    self.config.current = None;
                } else if let Some(out) = output.as_ref() {
                    self.config.wallpapers.remove(out);
                    self.config.current = self
                        .config
                        .wallpapers
                        .get("*")
                        .cloned()
                        .or_else(|| self.config.wallpapers.values().next().cloned());
                }
                self.is_paused = false;
                self.is_manual_pause = false;
                self.is_paused_by_smart = false;
                self.is_paused_by_battery = false;
                self.is_paused_by_overview = false;
                self.is_paused_by_locked = false;
                self.is_paused_by_occlusion.clear();
                self.auto_pause_overrides.clear();
                if stop_all {
                    self.manual_paused_outputs.clear();
                    self.output_pause_states.clear();
                } else if let Some(out) = output.as_ref() {
                    self.manual_paused_outputs.remove(out);
                    self.output_pause_states.remove(out);
                }
                let _ = self.config.save();
                let effects_task = self.sync_effects();

                let current_title = self
                    .config
                    .current
                    .as_ref()
                    .and_then(|c| {
                        std::path::Path::new(c)
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                    })
                    .unwrap_or_default();
                self.tray_controller.update_state(
                    current_title,
                    false,
                    !self.config.wallpapers.is_empty(),
                );

                if !self.uses_mpvpaper() {
                    let backend = self.backend();
                    let target_output = output.clone().unwrap_or_else(|| "*".into());
                    let scaling = self
                        .config
                        .scaling
                        .get(&target_output)
                        .cloned()
                        .unwrap_or_else(|| "fill".into());
                    let _ = tokio::task::spawn_blocking(move || match backend {
                        Backend::Gnome => crate::engine::gnome::stop(Some(&target_output)),
                        Backend::Kde => {
                            if let Some(path) = previous_path {
                                if let Some(poster) = crate::scanner::thumbs::poster_for_media(
                                    std::path::Path::new(&path),
                                ) {
                                    let _ = crate::engine::kde::set_image_on_output(
                                        &target_output,
                                        &poster,
                                        &scaling,
                                    );
                                }
                            }
                        }
                        _ => {}
                    });
                    return Task::batch([
                        self.set_status(self.language.status_stopped_all()),
                        effects_task,
                    ]);
                }

                let engine = Arc::clone(&self.engine);
                let engine_op_lock = Arc::clone(&self.engine_op_lock);
                let output_for_task = output.clone();
                let stop_task = Task::perform(
                    async move {
                        let _operation = engine_op_lock.lock().await;
                        let output_for_worker = output_for_task.clone();
                        let _ = tokio::task::spawn_blocking(move || {
                            let mut engine = engine
                                .lock()
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                            if let Some(out) = output_for_worker.as_ref() {
                                if out == "*" {
                                    engine.stop_all();
                                } else {
                                    engine.stop_output(out);
                                }
                            } else {
                                engine.stop_all();
                            }
                        })
                        .await;
                        Message::EngineStopFinished {
                            output: output_for_task,
                        }
                    },
                    cosmic::Action::App,
                );
                return Task::batch([stop_task, effects_task]);
            }

            Message::SelectScaling { output, scaling } => {
                self.config.scaling.insert(output.clone(), scaling.clone());
                let _ = self.config.save();
                if self.uses_mpvpaper() {
                    if let Some(path) = self.config.wallpapers.get(&output).cloned() {
                        let engine = Arc::clone(&self.engine);
                        let engine_op_lock = Arc::clone(&self.engine_op_lock);
                        let mute = self.effective_mute();
                        let volume = self.config.volume;
                        let hwdec = self.config.hwdec.clone();
                        let auto_pause = self.config.auto_pause;
                        let gpu_preference = self.config.gpu_preference.clone();
                        let scaling_for_task = scaling.clone();
                        let output_for_task = output.clone();
                        return Task::batch([
                            Task::perform(
                                async move {
                                    let _operation = engine_op_lock.lock().await;
                                    let result = tokio::task::spawn_blocking(move || {
                                        let mut engine = engine
                                            .lock()
                                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                                        if !engine.set_scaling(&output_for_task, &scaling_for_task)
                                        {
                                            engine
                                                .set_wallpaper(
                                                    &output_for_task,
                                                    &path,
                                                    &scaling_for_task,
                                                    mute,
                                                    volume,
                                                    &hwdec,
                                                    auto_pause,
                                                    &gpu_preference,
                                                )
                                                .map_err(|error| error.to_string())?;
                                        }
                                        Ok(())
                                    })
                                    .await;
                                    let result = match result {
                                        Ok(result) => result,
                                        Err(error) => {
                                            Err(format!("Scaling engine task failed: {error}"))
                                        }
                                    };
                                    Message::EngineMaintenanceFinished(result)
                                },
                                cosmic::Action::App,
                            ),
                            self.set_status(
                                self.language.status_scaling_changed(&output, &scaling),
                            ),
                        ]);
                    }
                }
                return self.set_status(self.language.status_scaling_changed(&output, &scaling));
            }

            Message::ToggleAutostart(active) => {
                self.autostart_active = active;
                self.config.autostart = active;
                let status = if active {
                    let _ = crate::autostart::enable();
                    match self.language {
                        crate::i18n::Language::Es => "Inicio automático activado",
                        crate::i18n::Language::En => "Autostart enabled",
                        crate::i18n::Language::Fr => "Démarrage automatique activé",
                    }
                } else {
                    let _ = crate::autostart::disable();
                    match self.language {
                        crate::i18n::Language::Es => "Inicio automático desactivado",
                        crate::i18n::Language::En => "Autostart disabled",
                        crate::i18n::Language::Fr => "Démarrage automatique désactivé",
                    }
                };
                let _ = self.config.save();
                return self.set_status(status);
            }

            Message::ToggleAutoTheme(active) => {
                self.config.auto_theme = active;
                let _ = self.config.save();
                return self.apply_current_wallpaper_theme();
            }

            Message::SelectThemeMode(mode) => {
                self.config.theme_mode = mode;
                self.config.auto_dark = mode == crate::config::ThemeMode::Auto;
                let _ = self.config.save();

                let status = match mode {
                    crate::config::ThemeMode::Dark => self.language.status_theme_mode_dark(),
                    crate::config::ThemeMode::Light => self.language.status_theme_mode_light(),
                    crate::config::ThemeMode::Auto => self.language.status_theme_mode_auto(),
                    crate::config::ThemeMode::Manual => self.language.status_theme_mode_manual(),
                };
                let apply = self.apply_current_wallpaper_theme();
                let toast = self.set_status(status);
                return Task::batch([toast, apply]);
            }

            Message::ToggleAutoDark(active) => {
                let mode = if active {
                    crate::config::ThemeMode::Auto
                } else {
                    crate::config::ThemeMode::Manual
                };
                return self.update(Message::SelectThemeMode(mode));
            }

            Message::ToggleSmartPause(active) => {
                self.config.smart_pause = active;
                if self.desktop_environment() == DesktopEnvironment::Gnome {
                    let _ = self.config.save();
                    crate::engine::gnome::sync_policy(&self.config);
                    return Task::none();
                }
                if !active {
                    // Disabling smart pause must also release pauses that were
                    // triggered by game, overview or lock detection. Otherwise
                    // the wallpaper stays paused with no active reason.
                    self.is_paused_by_smart = false;
                    self.is_paused_by_overview = false;
                    self.is_paused_by_locked = false;
                }
                let _ = self.config.save();
                if !active {
                    self.try_resume_after_auto_reason(self.language.status_resumed());
                }
            }

            Message::ToggleAutoPause(active) => {
                self.config.auto_pause = active;
                self.auto_pause_overrides.clear();
                self.last_occlusion_revision = 0;
                let _ = self.config.save();
                if self.desktop_environment() == DesktopEnvironment::Gnome {
                    crate::engine::gnome::sync_policy(&self.config);
                    return Task::none();
                }
                if active && self.uses_mpvpaper() && self.occlusion_watcher_supported() {
                    crate::toplevels::start();
                } else {
                    self.is_paused_by_occlusion.clear();
                }
                let reapply = self.reapply_all_wallpapers();
                if active {
                    return reapply;
                }
                return Task::batch([reapply, self.apply_occlusion_state()]);
            }

            Message::ToggleKeepRunningOnClose(active) => {
                self.config.keep_running_on_close = active;
                let _ = self.config.save();
            }

            Message::ToggleMute(mute) => {
                self.config.mute = mute;
                let _ = self.config.save();
                self.tray_controller.update_mute(mute);
                let audio_task = self.apply_effective_mute();
                let status = if mute {
                    self.language.status_muted()
                } else {
                    self.language.status_unmuted()
                };
                return Task::batch([self.set_status(status), audio_task]);
            }

            Message::ToggleMuteOnMedia(enabled) => {
                self.config.mute_when_media_playing = enabled;
                if !enabled {
                    self.external_media_playing = false;
                }
                let _ = self.config.save();
                if enabled {
                    return Task::done(cosmic::Action::App(Message::CheckExternalMedia));
                }
                return self.apply_effective_mute();
            }

            Message::CheckExternalMedia => {
                if !self.config.mute_when_media_playing {
                    return Task::none();
                }
                return Task::perform(crate::media::external_media_playing(), |state| {
                    cosmic::Action::App(Message::ExternalMediaState(state))
                });
            }

            Message::ExternalMediaState(Some(playing)) => {
                if self.config.mute_when_media_playing && self.external_media_playing != playing {
                    self.external_media_playing = playing;
                    return self.apply_effective_mute();
                }
            }

            Message::ExternalMediaState(None) => {
                if self.external_media_playing {
                    self.external_media_playing = false;
                    return self.apply_effective_mute();
                }
            }

            Message::RemoveFolder(folder) => {
                self.config.dirs.retain(|d| d != &folder);
                let _ = self.config.save();
                self.rescan_and_update();
                return self.set_status(self.language.status_folder_removed(&folder));
            }

            Message::RefreshLibrary => {
                self.rescan_and_update();
                return self.set_status(self.language.status_library_refreshed());
            }

            Message::ThumbnailGenerated {
                video_path,
                thumb_path,
            } => {
                let is_current = self
                    .config
                    .current
                    .as_ref()
                    .is_some_and(|current| Path::new(current) == video_path);
                if let Some(item) = self.videos.iter_mut().find(|v| v.path == video_path) {
                    item.thumb_path = Some(thumb_path.clone());
                }
                if is_current {
                    return self.app_accent_task(&thumb_path);
                }
            }

            Message::ThumbnailReadyAndApply {
                video_path,
                thumb_path,
                output,
            } => {
                if let Some(item) = self.videos.iter_mut().find(|v| v.path == video_path) {
                    item.thumb_path = Some(thumb_path);
                }
                return Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                    video_path,
                    output,
                }));
            }

            Message::SearchChanged(q) => {
                self.search_query = q;
                self.library_limit = 48;
            }

            Message::PickVideoFile => {
                let title = self.language.dialog_pick_video();
                return Task::perform(
                    async move {
                        let file = rfd::AsyncFileDialog::new()
                            .set_title(title)
                            .add_filter(
                                "Supported Media",
                                &[
                                    "mp4", "webm", "mkv", "avi", "mov", "jpg", "jpeg", "png",
                                    "webp",
                                ],
                            )
                            .add_filter("Videos", &["mp4", "webm", "mkv", "avi", "mov"])
                            .add_filter("Images", &["jpg", "jpeg", "png", "webp"])
                            .pick_file()
                            .await;
                        file.map(|f| f.path().to_path_buf())
                    },
                    |res| cosmic::Action::App(Message::FileSelected(res)),
                );
            }

            Message::FileSelected(Some(path)) => {
                self.config.register_custom_video(&path);
                let _ = self.config.save();
                self.rescan_and_update();

                let output = self.selected_output.clone();
                let is_image = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|ext| {
                        crate::scanner::IMAGE_EXTENSIONS.contains(&ext.to_lowercase().as_str())
                    })
                    .unwrap_or(false);

                if is_image {
                    let thumbnail_path = path.clone();
                    return Task::batch(vec![
                        Task::perform(
                            async move {
                                let thumbnail = generate_thumbnail(&thumbnail_path).await;
                                (thumbnail_path, thumbnail)
                            },
                            |(video_path, thumbnail)| match thumbnail {
                                Some(thumb_path) => cosmic::Action::App(
                                    Message::ThumbnailGenerated { video_path, thumb_path },
                                ),
                                None => cosmic::Action::None,
                            },
                        ),
                        Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                            video_path: path,
                            output,
                        })),
                    ]);
                }

                let v_path = path.clone();
                return Task::perform(
                    async move {
                        let thumb = generate_thumbnail(&v_path).await;
                        (v_path, thumb)
                    },
                    move |(v_path, thumb)| {
                        if let Some(thumb_path) = thumb {
                            cosmic::Action::App(Message::ThumbnailReadyAndApply {
                                video_path: v_path,
                                thumb_path,
                                output,
                            })
                        } else {
                            cosmic::Action::App(Message::ApplyWallpaper {
                                video_path: v_path,
                                output,
                            })
                        }
                    },
                );
            }
            Message::FileSelected(None) => {}

            Message::PickFolder => {
                let title = self.language.dialog_pick_folder();
                return Task::perform(
                    async move {
                        let folder = rfd::AsyncFileDialog::new()
                            .set_title(title)
                            .pick_folder()
                            .await;
                        folder.map(|f| f.path().to_path_buf())
                    },
                    |res| cosmic::Action::App(Message::FolderSelected(res)),
                );
            }

            Message::FolderSelected(Some(path)) => {
                let folder_str = path.to_string_lossy().to_string();
                if !self.config.dirs.contains(&folder_str) {
                    self.config.dirs.push(folder_str.clone());
                    let _ = self.config.save();
                }
                self.rescan_and_update();
                let mut tasks =
                    vec![self.set_status(self.language.status_folder_added(&folder_str))];
                for item in &self.videos {
                    if item.thumb_path.is_none() {
                        let vp = item.path.clone();
                        tasks.push(Task::perform(
                            async move { (vp.clone(), generate_thumbnail(&vp).await) },
                            |(vp, t)| {
                                if let Some(thumb_path) = t {
                                    cosmic::Action::App(Message::ThumbnailGenerated {
                                        video_path: vp,
                                        thumb_path,
                                    })
                                } else {
                                    cosmic::Action::None
                                }
                            },
                        ));
                    }
                }
                return Task::batch(tasks);
            }
            Message::FolderSelected(None) => {}

            Message::FilesDropped(paths) => {
                let mut added_any = false;
                let mut apply_last: Option<PathBuf> = None;

                for p in paths {
                    if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                        if crate::scanner::is_supported_wallpaper_ext(ext) {
                            self.config.register_custom_video(&p);
                            added_any = true;
                            apply_last = Some(p.clone());
                        }
                    }
                }

                if added_any {
                    let _ = self.config.save();
                    self.rescan_and_update();

                    if let Some(media_to_apply) = apply_last {
                        let out = self.selected_output.clone();
                        let is_img = media_to_apply
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|ext| {
                                crate::scanner::IMAGE_EXTENSIONS
                                    .contains(&ext.to_lowercase().as_str())
                            })
                            .unwrap_or(false);

                        if is_img {
                            let thumbnail_path = media_to_apply.clone();
                            return Task::batch(vec![
                                Task::perform(
                                    async move {
                                        let thumbnail = generate_thumbnail(&thumbnail_path).await;
                                        (thumbnail_path, thumbnail)
                                    },
                                    |(video_path, thumbnail)| match thumbnail {
                                        Some(thumb_path) => cosmic::Action::App(
                                            Message::ThumbnailGenerated { video_path, thumb_path },
                                        ),
                                        None => cosmic::Action::None,
                                    },
                                ),
                                Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                                    video_path: media_to_apply,
                                    output: out,
                                })),
                            ]);
                        } else {
                            let vp = media_to_apply.clone();
                            return Task::perform(
                                async move { (vp.clone(), generate_thumbnail(&vp).await) },
                                move |(vp, t)| {
                                    if let Some(thumb_path) = t {
                                        cosmic::Action::App(Message::ThumbnailReadyAndApply {
                                            video_path: vp,
                                            thumb_path,
                                            output: out,
                                        })
                                    } else {
                                        cosmic::Action::App(Message::ApplyWallpaper {
                                            video_path: vp,
                                            output: out,
                                        })
                                    }
                                },
                            );
                        }
                    }
                }
            }

            Message::HotplugTick => {
                if self.desktop_environment() == DesktopEnvironment::Gnome {
                    return Task::perform(async { tokio::task::spawn_blocking(detect_outputs).await.unwrap_or_default() },
                        |outputs| cosmic::Action::App(Message::OutputsUpdated(outputs)));
                }
                // Never wait on the engine from the UI thread: a wallpaper
                // apply holds it for the whole transactional spawn. Skip this
                // tick and try again on the next one instead of freezing.
                let engine_state = self.engine_try_guard().map(|mut engine| {
                    let dead = engine.reap_dead_processes();
                    (dead, engine.processes_keys().is_empty())
                });
                let Some((dead, no_players)) = engine_state else {
                    return Task::none();
                };
                if !dead.is_empty() && no_players {
                    self.is_paused = false;
                    self.tray_controller
                        .update_state(String::new(), false, false);
                }
                let current_outputs = detect_outputs();
                return self.handle_topology_change(current_outputs);
            }

            Message::OutputsUpdated(new_outs) => {
                return self.handle_topology_change(new_outs);
            }

            Message::TopologyEngineFinished { outputs, result } => match result {
                Ok(()) => {
                    return self.set_status(self.language.status_topology_updated(outputs));
                }
                Err(error) => {
                    self.player_reconcile_in_flight = false;
                    let message = match self.language {
                        crate::i18n::Language::Es => {
                            format!("No se pudo actualizar la disposición de monitores: {error}")
                        }
                        crate::i18n::Language::En => {
                            format!("Could not update the monitor layout: {error}")
                        }
                        crate::i18n::Language::Fr => {
                            format!(
                                "Impossible de mettre à jour la disposition des écrans : {error}"
                            )
                        }
                    };
                    return self.notify_error(message);
                }
            },

            Message::EngineMaintenanceFinished(result) => {
                if let Err(error) = result {
                    let message = match self.language {
                        crate::i18n::Language::Es => {
                            format!("No se pudo actualizar el fondo: {error}")
                        }
                        crate::i18n::Language::En => {
                            format!("Could not update the wallpaper: {error}")
                        }
                        crate::i18n::Language::Fr => {
                            format!("Impossible de mettre à jour le fond : {error}")
                        }
                    };
                    return self.notify_error(message);
                }
            }

            Message::PlayerReconcileFinished(result) => {
                // Startup reconciliation runs repeatedly until the compositor
                // and mpvpaper are ready. Failures are expected during that
                // window, so log them instead of spamming notifications.
                match result {
                    Ok(()) => {
                        self.player_reconcile_failures = 0;
                        self.player_reconcile_after = None;
                    }
                    Err(error) => {
                        self.player_reconcile_failures =
                            self.player_reconcile_failures.saturating_add(1);
                        let delay = if self.player_reconcile_failures <= 3 {
                            Duration::from_secs(3)
                        } else {
                            let exponent = self.player_reconcile_failures.saturating_sub(4).min(4);
                            Duration::from_secs((60_u64 << exponent).min(600))
                        };
                        self.player_reconcile_after = Some(Instant::now() + delay);
                        eprintln!("[Aura] Reintento de fondo en {}s: {error}", delay.as_secs());
                    }
                }
            }

            Message::SmartPauseTick => {
                if self.desktop_environment() == DesktopEnvironment::Gnome { return Task::none(); }
                if self.config.smart_pause
                    && (!self.config.wallpapers.is_empty() || self.layer_lyrics_active())
                {
                    return Task::perform(
                        async {
                            tokio::join!(
                                crate::system::check_if_fullscreen_game_active(),
                                crate::system::check_session_locked()
                            )
                        },
                        |(game, locked)| {
                            cosmic::Action::App(Message::SmartPauseStateChanged { game, locked })
                        },
                    );
                }
            }

            Message::SmartPauseStateChanged { game, locked } => {
                let changed = self.is_paused_by_smart != game || self.is_paused_by_locked != locked;
                self.is_paused_by_smart = game;
                self.is_paused_by_locked = locked;
                if changed {
                    eprintln!("[Aura] smart pause state: game={game} locked={locked}");
                }
                if game || locked {
                    let status = if locked {
                        self.language.status_session_locked_paused()
                    } else {
                        self.language.status_game_paused()
                    };
                    self.pause_for_auto_reason(status);
                } else {
                    self.try_resume_after_auto_reason(self.language.status_game_resumed());
                }
            }

            Message::OcclusionTick => {
                if !self.needs_occlusion_watcher() {
                    return Task::none();
                }
                self.sync_effects_renderer();
                if !self.config.auto_pause
                    || (!self.uses_mpvpaper() && self.backend() != Backend::Kde)
                {
                    return Task::none();
                }
                let Some(snapshot) = crate::toplevels::snapshot() else {
                    return Task::none();
                };
                if !snapshot.available || !crate::toplevels::watcher_alive() {
                    // The compositor watcher went away (compositor restart,
                    // stalled IPC). Its last layout is no longer valid; clear
                    // the pause instead of leaving the wallpaper stuck.
                    if !self.is_paused_by_occlusion.is_empty() {
                        eprintln!("[Aura] occlusion watcher unavailable; releasing auto-pause");
                        self.is_paused_by_occlusion.clear();
                        self.auto_pause_overrides.clear();
                        return self.apply_occlusion_state();
                    }
                    return Task::none();
                }

                let previous = self.is_paused_by_occlusion.clone();
                let revision_changed = snapshot.revision != self.last_occlusion_revision;
                if revision_changed {
                    // The compositor published a new window layout. A manual
                    // resume only applies to the layout where it was made.
                    self.last_occlusion_revision = snapshot.revision;
                    self.auto_pause_overrides.clear();
                }

                let mut occluded = std::collections::HashSet::new();
                for output in &self.outputs {
                    if snapshot.should_pause(self.config.auto_pause_mode, &output.name) {
                        occluded.insert(output.name.clone());
                    }
                }

                let occlusion_changed = occluded != previous;
                if occlusion_changed {
                    // Kept in the journal so a pause right after login can be
                    // traced to the window layout that caused it.
                    let coverage: Vec<_> = self
                        .outputs
                        .iter()
                        .map(|output| (output.name.clone(), snapshot.coverage_for(&output.name)))
                        .collect();
                    eprintln!(
                        "[Aura] occlusion pause outputs: {previous:?} -> {occluded:?} coverage={coverage:?}"
                    );
                }
                self.is_paused_by_occlusion = occluded;

                // Reapply not only when the layout changes but also when the
                // state we last applied no longer matches the player. This
                // covers missed compositor events, manual overrides and IPC
                // commands that failed silently.
                if !occlusion_changed && !revision_changed && self.occlusion_state_is_synced() {
                    return Task::none();
                }
                return self.apply_occlusion_state();
            }

            Message::SelectAutoPauseMode(mode) => {
                self.config.auto_pause_mode = mode;
                let _ = self.config.save();
                if self.desktop_environment() == DesktopEnvironment::Gnome {
                    crate::engine::gnome::sync_policy(&self.config);
                    return Task::none();
                }
                self.is_paused_by_occlusion.clear();
                self.auto_pause_overrides.clear();
                self.last_occlusion_revision = 0;
                if self.config.auto_pause
                    && self.uses_mpvpaper()
                    && self.occlusion_watcher_supported()
                {
                    crate::toplevels::start();
                }
                return self.reapply_all_wallpapers();
            }

            Message::NiriOverviewChanged(is_open) => {
                if self.config.smart_pause {
                    eprintln!("[Aura] niri overview: is_open={is_open}");
                    self.is_paused_by_overview = is_open;
                    if is_open {
                        self.pause_for_auto_reason(self.language.status_overview_paused());
                    } else {
                        self.try_resume_after_auto_reason(self.language.status_overview_resumed());
                    }
                }
            }

            Message::GameModeChanged(in_game) => {
                if self.desktop_environment() == DesktopEnvironment::Gnome { return Task::none(); }
                self.is_paused_by_smart = in_game;
                if in_game {
                    self.pause_for_auto_reason(self.language.status_game_paused());
                } else {
                    self.try_resume_after_auto_reason(self.language.status_game_resumed());
                }
            }

            Message::BatteryTick => {
                if self.config.pause_on_battery
                    && (!self.config.wallpapers.is_empty() || self.layer_lyrics_active())
                {
                    return Task::perform(crate::system::check_on_battery(), |b| {
                        cosmic::Action::App(Message::BatteryStateChanged(b))
                    });
                }
            }

            Message::BatteryStateChanged(Some(on_battery)) => {
                if self.desktop_environment() == DesktopEnvironment::Gnome {
                    crate::engine::gnome::set_on_battery(on_battery);
                    return Task::none();
                }
                self.is_paused_by_battery = on_battery && self.config.pause_on_battery;
                if self.is_paused_by_battery {
                    self.pause_for_auto_reason(self.language.status_battery_paused());
                } else {
                    self.try_resume_after_auto_reason(self.language.status_battery_resumed());
                }
            }
            Message::BatteryStateChanged(None) => {}

            Message::RotationTick => {
                if self.config.rotation {
                    return self.rotate_once();
                }
            }

            Message::SelectLibraryFilter(filter) => {
                self.library_filter = filter;
                self.library_limit = 48;
                return self.scroll_to_top(self.library_scroll_id.clone());
            }

            Message::LoadMoreLibraryWallpapers => {
                self.library_limit += 48;
            }

            Message::ToggleFavorite(path) => {
                let path_str = path.to_string_lossy().to_string();
                if self.favorites_set.contains(&path_str) {
                    self.favorites_set.remove(&path_str);
                } else {
                    self.favorites_set.insert(path_str.clone());
                }
                self.config.toggle_favorite(&path_str);
                self.update_category_counts();
                let _ = self.config.save();
            }

            Message::ToggleLibrarySort => {
                self.library_sort = match self.library_sort {
                    LibrarySort::Newest => LibrarySort::Oldest,
                    LibrarySort::Oldest => LibrarySort::Newest,
                };
                self.config.library_sort = match self.library_sort {
                    LibrarySort::Newest => "newest".into(),
                    LibrarySort::Oldest => "oldest".into(),
                };
                self.sort_videos();
                self.library_limit = 48;
                let _ = self.config.save();
            }

            Message::SelectLibrarySort(sort) => {
                self.library_sort = sort;
                self.config.library_sort = match sort {
                    LibrarySort::Newest => "newest".into(),
                    LibrarySort::Oldest => "oldest".into(),
                };
                self.sort_videos();
                self.library_limit = 48;
                let _ = self.config.save();
            }

            Message::SelectExploreSource(source) => {
                self.explore_source = source;
                let need_fetch = match source {
                    OnlineSource::MotionBGS => self.motionbgs_wallpapers.is_empty(),
                    OnlineSource::LiveWallpapers4Free => {
                        self.livewallpapers4free_wallpapers.is_empty()
                    }
                    OnlineSource::Lively => self.lively_wallpapers.is_empty(),
                    OnlineSource::DesktopHut => self.desktophut_wallpapers.is_empty(),
                    OnlineSource::MoeWalls => self.moewalls_wallpapers.is_empty(),
                    OnlineSource::WallpaperWaifu => self.wallpaperwaifu_wallpapers.is_empty(),
                    OnlineSource::Bing => self.bing_wallpapers.is_empty(),
                    OnlineSource::Wallhaven => self.wallhaven_wallpapers.is_empty(),
                    OnlineSource::Minimalistic => self.minimalistic_all_wallpapers.is_empty(),
                    OnlineSource::Unified => false,
                };
                if need_fetch && !self.explore_loading {
                    return Task::batch([
                        self.scroll_to_top(self.explore_scroll_id.clone()),
                        Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(source))),
                    ]);
                }
                return self.scroll_to_top(self.explore_scroll_id.clone());
            }

            Message::FetchOnlineWallpapers(source) => {
                self.explore_loading = true;
                self.explore_error = None;
                let client = self.http_client.clone();
                let motion_cat = self.motionbgs_category.clone();
                let motion_res = self.motionbgs_resolution.clone();
                let motion_search = if self.motionbgs_search.trim().is_empty() {
                    None
                } else {
                    Some(self.motionbgs_search.clone())
                };
                let cat = self.wallhaven_category.clone();
                let sort = self.wallhaven_sorting.clone();
                let res = self.wallhaven_resolution.clone();
                let search = if self.wallhaven_search.trim().is_empty() {
                    None
                } else {
                    Some(self.wallhaven_search.clone())
                };

                if source == OnlineSource::Unified {
                    return self.refresh_unified_explore();
                }

                if source == OnlineSource::LiveWallpapers4Free {
                    self.livewallpapers4free_page = 1;
                    let category = self.livewallpapers4free_category.clone();
                    let resolution = self.livewallpapers4free_resolution.clone();
                    let query = if self.livewallpapers4free_search.trim().is_empty() {
                        None
                    } else {
                        Some(self.livewallpapers4free_search.clone())
                    };
                    return Task::perform(
                        async move {
                            fetch_livewallpapers4free_page(
                                &client,
                                1,
                                query.as_deref(),
                                &category,
                                &resolution,
                            )
                            .await
                        },
                        |res| cosmic::Action::App(Message::LiveWallpapers4FreeFetched(res)),
                    );
                }

                return Task::perform(
                    async move {
                        match source {
                            OnlineSource::MotionBGS => fetch_motionbgs_wallpapers(
                                &client,
                                1,
                                motion_search.as_deref(),
                                &motion_cat,
                                &motion_res,
                            )
                            .await
                            .map(|items| (source, items)),
                            OnlineSource::Bing => fetch_bing_wallpapers(&client)
                                .await
                                .map(|items| (source, items)),
                            OnlineSource::Wallhaven => fetch_wallhaven_wallpapers(
                                &client,
                                1,
                                search.as_deref(),
                                &cat,
                                &sort,
                                &res,
                            )
                            .await
                            .map(|items| (source, items)),
                            OnlineSource::Minimalistic => fetch_minimalistic_wallpapers(&client)
                                .await
                                .map(|items| (source, items)),
                            OnlineSource::Lively => fetch_lively_wallpapers(&client, 1, None)
                                .await
                                .map(|items| (source, items)),
                            OnlineSource::DesktopHut => {
                                fetch_desktophut_wallpapers(&client, 1, None, "all")
                                    .await
                                    .map(|items| (source, items))
                            }
                            OnlineSource::MoeWalls => {
                                fetch_moewalls_wallpapers(&client, 1, None, "all")
                                    .await
                                    .map(|items| (source, items))
                            }
                            OnlineSource::WallpaperWaifu => {
                                fetch_wallpaperwaifu_wallpapers(&client, 1, None, "all")
                                    .await
                                    .map(|items| (source, items))
                            }
                            OnlineSource::LiveWallpapers4Free | OnlineSource::Unified => {
                                unreachable!("handled above")
                            }
                        }
                    },
                    |res| cosmic::Action::App(Message::OnlineWallpapersFetched(res)),
                );
            }

            Message::OnlineWallpapersFetched(result) => {
                self.explore_loading = false;
                match result {
                    Ok((source, items)) => {
                        let items_to_thumb = match source {
                            OnlineSource::MotionBGS => {
                                self.motionbgs_wallpapers = items.clone();
                                items
                            }
                            OnlineSource::Bing => {
                                self.bing_wallpapers = items.clone();
                                items
                            }
                            OnlineSource::Wallhaven => {
                                self.wallhaven_wallpapers = items.clone();
                                items
                            }
                            OnlineSource::Minimalistic => {
                                self.minimalistic_all_wallpapers = items;
                                self.minimalistic_page = 1;
                                self.apply_minimalistic_filter()
                            }
                            OnlineSource::Lively => {
                                self.lively_page = 1;
                                self.lively_wallpapers = items.clone();
                                items
                            }
                            OnlineSource::DesktopHut => {
                                self.desktophut_page = 1;
                                self.desktophut_wallpapers = items.clone();
                                items
                            }
                            OnlineSource::MoeWalls => {
                                self.moewalls_page = 1;
                                self.moewalls_wallpapers = items.clone();
                                items
                            }
                            OnlineSource::WallpaperWaifu => {
                                self.wallpaperwaifu_page = 1;
                                self.wallpaperwaifu_wallpapers = items.clone();
                                items
                            }
                            OnlineSource::LiveWallpapers4Free | OnlineSource::Unified => {
                                unreachable!("handled above")
                            }
                        };
                        self.explore_error = None;
                        return self.queue_thumbnails(&items_to_thumb);
                    }
                    Err(err) => {
                        self.explore_error = Some(err);
                    }
                }
            }

            Message::LiveWallpapers4FreeFetched(result) => {
                self.explore_loading = false;
                match result {
                    Ok(page) => {
                        self.livewallpapers4free_wallpapers = page.items.clone();
                        self.livewallpapers4free_has_more = page.has_more;
                        self.explore_error = None;
                        return self.queue_thumbnails(&page.items);
                    }
                    Err(err) => self.explore_error = Some(err),
                }
            }

            Message::LoadMoreOnlineWallpapers => {
                if self.explore_loading_more || self.explore_loading {
                    return Task::none();
                }
                if self.explore_source == OnlineSource::Unified
                    && self
                        .unified_progress
                        .is_some_and(|(done, total)| done < total)
                {
                    return Task::none();
                }
                // Reveal results already fetched before hitting the network.
                if self.explore_source == OnlineSource::Unified
                    && self.unified_visible < self.unified_wallpapers.len()
                {
                    let start = self.unified_visible;
                    self.unified_visible = (self.unified_visible + UNIFIED_INITIAL_VISIBLE)
                        .min(self.unified_wallpapers.len());
                    let more = self.unified_wallpapers[start..self.unified_visible].to_vec();
                    return self.queue_thumbnails(&more);
                }
                self.explore_loading_more = true;
                let client = self.http_client.clone();
                let source = self.explore_source;

                if source == OnlineSource::Unified {
                    if !self.unified_has_more {
                        self.explore_loading_more = false;
                        return Task::none();
                    }
                    let page = self.unified_page + 1;
                    let token = self.unified_request_token;
                    let query = if self.unified_search.trim().is_empty() {
                        None
                    } else {
                        Some(self.unified_search.clone())
                    };
                    let filter = self.unified_source_filter;
                    let category = self.unified_category;
                    let resolution = self.unified_resolution;
                    let media = self.unified_media;
                    let wallhaven_sorting = self.wallhaven_sorting.clone();
                    return Task::perform(
                        async move {
                            fetch_unified_wallpapers_filled(
                                &client,
                                page,
                                query.as_deref(),
                                filter,
                                category,
                                resolution,
                                media,
                                &wallhaven_sorting,
                            )
                            .await
                        },
                        move |result| {
                            cosmic::Action::App(Message::UnifiedMoreFetched {
                                token,
                                page,
                                result,
                            })
                        },
                    );
                }

                if source == OnlineSource::LiveWallpapers4Free {
                    self.livewallpapers4free_page += 1;
                    let page = self.livewallpapers4free_page;
                    let category = self.livewallpapers4free_category.clone();
                    let resolution = self.livewallpapers4free_resolution.clone();
                    let query = if self.livewallpapers4free_search.trim().is_empty() {
                        None
                    } else {
                        Some(self.livewallpapers4free_search.clone())
                    };
                    return Task::perform(
                        async move {
                            fetch_livewallpapers4free_page(
                                &client,
                                page,
                                query.as_deref(),
                                &category,
                                &resolution,
                            )
                            .await
                        },
                        |res| cosmic::Action::App(Message::LiveWallpapers4FreeMoreFetched(res)),
                    );
                }

                match source {
                    OnlineSource::MotionBGS => {
                        self.motionbgs_page += 1;
                        let page = self.motionbgs_page;
                        let cat = self.motionbgs_category.clone();
                        let res = self.motionbgs_resolution.clone();
                        let search = if self.motionbgs_search.trim().is_empty() {
                            None
                        } else {
                            Some(self.motionbgs_search.clone())
                        };

                        return Task::perform(
                            async move {
                                fetch_motionbgs_wallpapers(
                                    &client,
                                    page,
                                    search.as_deref(),
                                    &cat,
                                    &res,
                                )
                                .await
                                .map(|items| (source, items))
                            },
                            |res| cosmic::Action::App(Message::OnlineMoreWallpapersFetched(res)),
                        );
                    }
                    OnlineSource::Bing => {
                        self.bing_page += 1;
                        let page = self.bing_page;
                        return Task::perform(
                            async move {
                                fetch_bing_archive_page(&client, page, 24)
                                    .await
                                    .map(|items| (source, items))
                            },
                            |res| cosmic::Action::App(Message::OnlineMoreWallpapersFetched(res)),
                        );
                    }
                    OnlineSource::Wallhaven => {
                        self.wallhaven_page += 1;
                        let page = self.wallhaven_page;
                        let cat = self.wallhaven_category.clone();
                        let sort = self.wallhaven_sorting.clone();
                        let res = self.wallhaven_resolution.clone();
                        let search = if self.wallhaven_search.trim().is_empty() {
                            None
                        } else {
                            Some(self.wallhaven_search.clone())
                        };

                        return Task::perform(
                            async move {
                                fetch_wallhaven_wallpapers(
                                    &client,
                                    page,
                                    search.as_deref(),
                                    &cat,
                                    &sort,
                                    &res,
                                )
                                .await
                                .map(|items| (source, items))
                            },
                            |res| cosmic::Action::App(Message::OnlineMoreWallpapersFetched(res)),
                        );
                    }
                    OnlineSource::Minimalistic => {
                        self.explore_loading_more = false;
                        self.minimalistic_page += 1;
                        let paged = self.apply_minimalistic_filter();
                        return self.queue_thumbnails(&paged);
                    }
                    OnlineSource::Lively => {
                        self.lively_page += 1;
                        let page = self.lively_page;
                        return Task::perform(
                            async move {
                                fetch_lively_wallpapers(&client, page, None)
                                    .await
                                    .map(|items| (source, items))
                            },
                            |res| cosmic::Action::App(Message::OnlineMoreWallpapersFetched(res)),
                        );
                    }
                    OnlineSource::DesktopHut => {
                        self.desktophut_page += 1;
                        let page = self.desktophut_page;
                        return Task::perform(
                            async move {
                                fetch_desktophut_wallpapers(&client, page, None, "all")
                                    .await
                                    .map(|items| (source, items))
                            },
                            |res| cosmic::Action::App(Message::OnlineMoreWallpapersFetched(res)),
                        );
                    }
                    OnlineSource::MoeWalls => {
                        self.moewalls_page += 1;
                        let page = self.moewalls_page;
                        return Task::perform(
                            async move {
                                fetch_moewalls_wallpapers(&client, page, None, "all")
                                    .await
                                    .map(|items| (source, items))
                            },
                            |res| cosmic::Action::App(Message::OnlineMoreWallpapersFetched(res)),
                        );
                    }
                    OnlineSource::WallpaperWaifu => {
                        self.wallpaperwaifu_page += 1;
                        let page = self.wallpaperwaifu_page;
                        return Task::perform(
                            async move {
                                fetch_wallpaperwaifu_wallpapers(&client, page, None, "all")
                                    .await
                                    .map(|items| (source, items))
                            },
                            |res| cosmic::Action::App(Message::OnlineMoreWallpapersFetched(res)),
                        );
                    }
                    OnlineSource::LiveWallpapers4Free | OnlineSource::Unified => {
                        unreachable!("handled above")
                    }
                }
            }

            Message::OnlineMoreWallpapersFetched(result) => {
                self.explore_loading_more = false;
                match result {
                    Ok((source, items)) => {
                        let mut new_items = Vec::new();
                        match source {
                            OnlineSource::MotionBGS => {
                                for item in items {
                                    if !self.motionbgs_wallpapers.iter().any(|e| e.id == item.id) {
                                        new_items.push(item.clone());
                                        self.motionbgs_wallpapers.push(item);
                                    }
                                }
                            }
                            OnlineSource::Bing => {
                                for item in items {
                                    if !self.bing_wallpapers.iter().any(|e| e.id == item.id) {
                                        new_items.push(item.clone());
                                        self.bing_wallpapers.push(item);
                                    }
                                }
                            }
                            OnlineSource::Wallhaven => {
                                for item in items {
                                    if !self.wallhaven_wallpapers.iter().any(|e| e.id == item.id) {
                                        new_items.push(item.clone());
                                        self.wallhaven_wallpapers.push(item);
                                    }
                                }
                            }
                            OnlineSource::Minimalistic => {}
                            OnlineSource::Lively => {
                                for item in items {
                                    if !self.lively_wallpapers.iter().any(|e| e.id == item.id) {
                                        new_items.push(item.clone());
                                        self.lively_wallpapers.push(item);
                                    }
                                }
                            }
                            OnlineSource::DesktopHut => {
                                for item in items {
                                    if !self.desktophut_wallpapers.iter().any(|e| e.id == item.id) {
                                        new_items.push(item.clone());
                                        self.desktophut_wallpapers.push(item);
                                    }
                                }
                            }
                            OnlineSource::MoeWalls => {
                                for item in items {
                                    if !self.moewalls_wallpapers.iter().any(|e| e.id == item.id) {
                                        new_items.push(item.clone());
                                        self.moewalls_wallpapers.push(item);
                                    }
                                }
                            }
                            OnlineSource::WallpaperWaifu => {
                                for item in items {
                                    if !self
                                        .wallpaperwaifu_wallpapers
                                        .iter()
                                        .any(|e| e.id == item.id)
                                    {
                                        new_items.push(item.clone());
                                        self.wallpaperwaifu_wallpapers.push(item);
                                    }
                                }
                            }
                            OnlineSource::LiveWallpapers4Free | OnlineSource::Unified => {
                                unreachable!("handled above")
                            }
                        }

                        return self.queue_thumbnails(&new_items);
                    }
                    Err(err) => {
                        match self.explore_source {
                            OnlineSource::MotionBGS => {
                                if self.motionbgs_page > 1 {
                                    self.motionbgs_page -= 1;
                                }
                            }
                            OnlineSource::Bing => {
                                if self.bing_page > 1 {
                                    self.bing_page -= 1;
                                }
                            }
                            OnlineSource::Wallhaven => {
                                if self.wallhaven_page > 1 {
                                    self.wallhaven_page -= 1;
                                }
                            }
                            OnlineSource::Minimalistic => {
                                if self.minimalistic_page > 1 {
                                    self.minimalistic_page -= 1;
                                }
                            }
                            OnlineSource::Lively => {
                                if self.lively_page > 1 {
                                    self.lively_page -= 1;
                                }
                            }
                            OnlineSource::DesktopHut => {
                                if self.desktophut_page > 1 {
                                    self.desktophut_page -= 1;
                                }
                            }
                            OnlineSource::MoeWalls => {
                                if self.moewalls_page > 1 {
                                    self.moewalls_page -= 1;
                                }
                            }
                            OnlineSource::WallpaperWaifu => {
                                if self.wallpaperwaifu_page > 1 {
                                    self.wallpaperwaifu_page -= 1;
                                }
                            }
                            OnlineSource::LiveWallpapers4Free | OnlineSource::Unified => {
                                unreachable!("handled above")
                            }
                        }
                        return self.notify_error(format!(
                            "{} {}",
                            self.language.explore_error_prefix(),
                            err
                        ));
                    }
                }
            }

            Message::LiveWallpapers4FreeMoreFetched(result) => {
                self.explore_loading_more = false;
                match result {
                    Ok(page) => {
                        let mut new_items = Vec::new();
                        for item in page.items {
                            if !self
                                .livewallpapers4free_wallpapers
                                .iter()
                                .any(|existing| existing.id == item.id)
                            {
                                new_items.push(item.clone());
                                self.livewallpapers4free_wallpapers.push(item);
                            }
                        }
                        self.livewallpapers4free_has_more = page.has_more;
                        return self.queue_thumbnails(&new_items);
                    }
                    Err(err) => {
                        if self.livewallpapers4free_page > 1 {
                            self.livewallpapers4free_page -= 1;
                        }
                        return self.notify_error(format!(
                            "{} {}",
                            self.language.explore_error_prefix(),
                            err
                        ));
                    }
                }
            }

            Message::UnifiedSearchChanged(value) => {
                self.unified_search = value;
            }

            Message::SubmitUnifiedSearch => {
                return self.refresh_unified_explore();
            }

            Message::ClearUnifiedSearch => {
                self.unified_search.clear();
                if self.explore_source == OnlineSource::Unified {
                    return self.refresh_unified_explore();
                }
            }

            Message::SelectUnifiedSourceFilter(filter) => {
                self.unified_source_filter = filter;
                if self.unified_category.is_some_and(|category| {
                    !crate::online::filters::category_supported(
                        self.unified_media,
                        filter,
                        category,
                    )
                }) {
                    self.unified_category = None;
                }
                if self.explore_source == OnlineSource::Unified {
                    return self.refresh_unified_explore();
                }
            }

            Message::UnifiedMediaChanged(media) => {
                if self.unified_media != media {
                    self.unified_media = media;
                    if self.unified_category.is_some_and(|category| {
                        !crate::online::filters::category_supported(
                            media,
                            self.unified_source_filter,
                            category,
                        )
                    }) {
                        self.unified_category = None;
                    }
                    return self.refresh_unified_explore();
                }
            }

            Message::UnifiedCategoryChanged(category) => {
                self.unified_category = category;
                return self.refresh_unified_explore();
            }

            Message::UnifiedResolutionChanged(resolution) => {
                self.unified_resolution = resolution;
                return self.refresh_unified_explore();
            }

            Message::UnifiedSearchPartial {
                token,
                page,
                completed,
                total,
            } => {
                if self.explore_source != OnlineSource::Unified
                    || token != self.unified_request_token
                {
                    return Task::none();
                }
                let existing: std::collections::HashSet<_> = self
                    .unified_wallpapers
                    .iter()
                    .map(|item| item.id.clone())
                    .collect();
                let newcomers: Vec<_> = page
                    .items
                    .iter()
                    .filter(|item| !existing.contains(&item.id))
                    .cloned()
                    .collect();
                self.explore_loading = false;
                self.unified_progress = Some((completed, total));
                self.unified_has_more = page.has_more;
                self.unified_skipped = page.skipped;
                self.unified_errors = page.errors;
                self.unified_wallpapers = page.items;
                self.unified_visible = UNIFIED_INITIAL_VISIBLE;
                return self.queue_thumbnails(&newcomers);
            }

            Message::UnifiedSearchFetched { token, result } => {
                if self.explore_source != OnlineSource::Unified
                    || !unified_response_matches(self.unified_request_token, 1, token, 1)
                {
                    return Task::none();
                }
                self.explore_loading = false;
                self.unified_progress = None;
                match result {
                    Ok(page) => {
                        self.unified_page = 1;
                        self.unified_visible = UNIFIED_INITIAL_VISIBLE;
                        self.unified_has_more = page.has_more;
                        self.unified_skipped = page.skipped.clone();
                        self.unified_errors = page.errors.clone();
                        // A source with no matches for the query is not a
                        // failure; keep the combined results visible.
                        self.explore_error = None;
                        let items = page.items;
                        let existing: std::collections::HashSet<_> = self
                            .unified_wallpapers
                            .iter()
                            .map(|item| item.id.clone())
                            .collect();
                        let visible: Vec<_> = items
                            .iter()
                            .filter(|item| !existing.contains(&item.id))
                            .cloned()
                            .into_iter()
                            .take(UNIFIED_INITIAL_VISIBLE)
                            .collect();
                        self.unified_wallpapers = items;
                        return self.queue_thumbnails(&visible);
                    }
                    Err(err) => {
                        self.explore_error = Some(err);
                        self.unified_wallpapers.clear();
                        self.unified_errors.clear();
                    }
                }
            }

            Message::UnifiedMoreFetched {
                token,
                page,
                result,
            } => {
                if self.explore_source != OnlineSource::Unified
                    || !unified_response_matches(
                        self.unified_request_token,
                        self.unified_page + 1,
                        token,
                        page,
                    )
                {
                    return Task::none();
                }
                self.explore_loading_more = false;
                match result {
                    Ok(result_page) => {
                        self.unified_page = result_page.page.max(page);
                        self.unified_has_more = result_page.has_more;
                        self.unified_skipped = result_page.skipped.clone();
                        self.unified_errors = result_page.errors.clone();
                        let previous_len = self.unified_wallpapers.len();
                        for item in result_page.items {
                            if !self.unified_wallpapers.iter().any(|e| e.id == item.id) {
                                self.unified_wallpapers.push(item);
                            }
                        }
                        self.unified_visible = (self.unified_visible + UNIFIED_INITIAL_VISIBLE)
                            .min(self.unified_wallpapers.len());
                        let reveal =
                            self.unified_wallpapers[previous_len..self.unified_visible].to_vec();
                        return self.queue_thumbnails(&reveal);
                    }
                    Err(err) => {
                        return self.notify_error(format!(
                            "{} {}",
                            self.language.explore_error_prefix(),
                            err
                        ));
                    }
                }
            }

            Message::SelectMotionbgsCategory(cat) => {
                let search_cleared = !self.motionbgs_search.is_empty();
                self.motionbgs_search.clear();
                if self.motionbgs_category != cat || search_cleared {
                    self.motionbgs_category = cat;
                    self.motionbgs_page = 1;
                    self.motionbgs_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::MotionBGS,
                    )));
                }
            }

            Message::SelectMotionbgsResolution(res) => {
                if self.motionbgs_resolution != res {
                    self.motionbgs_resolution = res;
                    self.motionbgs_page = 1;
                    self.motionbgs_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::MotionBGS,
                    )));
                }
            }

            Message::MotionbgsSearchChanged(q) => {
                self.motionbgs_search = q;
            }

            Message::SubmitMotionbgsSearch => {
                self.motionbgs_category = "all".into();
                self.motionbgs_page = 1;
                self.motionbgs_wallpapers.clear();
                return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                    OnlineSource::MotionBGS,
                )));
            }

            Message::ClearMotionbgsSearch => {
                if !self.motionbgs_search.is_empty() {
                    self.motionbgs_search.clear();
                    self.motionbgs_page = 1;
                    self.motionbgs_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::MotionBGS,
                    )));
                }
            }

            Message::LiveWallpapers4FreeCategoryChanged(category) => {
                if let Some((category, _)) =
                    crate::online::livewallpapers4free::CATEGORIES.get(category)
                {
                    if self.livewallpapers4free_category == *category {
                        return Task::none();
                    }
                    self.livewallpapers4free_category = (*category).into();
                    self.livewallpapers4free_page = 1;
                    self.livewallpapers4free_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::LiveWallpapers4Free,
                    )));
                }
            }

            Message::LiveWallpapers4FreeResolutionChanged(resolution) => {
                if let Some((resolution, _)) =
                    crate::online::livewallpapers4free::RESOLUTIONS.get(resolution)
                {
                    if self.livewallpapers4free_resolution == *resolution {
                        return Task::none();
                    }
                    self.livewallpapers4free_resolution = (*resolution).into();
                    self.livewallpapers4free_page = 1;
                    self.livewallpapers4free_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::LiveWallpapers4Free,
                    )));
                }
            }

            Message::LiveWallpapers4FreeSearchChanged(query) => {
                self.livewallpapers4free_search = query;
            }

            Message::SubmitLiveWallpapers4FreeSearch => {
                self.livewallpapers4free_page = 1;
                self.livewallpapers4free_wallpapers.clear();
                return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                    OnlineSource::LiveWallpapers4Free,
                )));
            }

            Message::ClearLiveWallpapers4FreeSearch => {
                if !self.livewallpapers4free_search.is_empty() {
                    self.livewallpapers4free_search.clear();
                    self.livewallpapers4free_page = 1;
                    self.livewallpapers4free_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::LiveWallpapers4Free,
                    )));
                }
            }

            Message::SelectWallhavenCategory(cat) => {
                let search_cleared = !self.wallhaven_search.is_empty();
                self.wallhaven_search.clear();
                if self.wallhaven_category != cat || search_cleared {
                    self.wallhaven_category = cat;
                    self.wallhaven_page = 1;
                    self.wallhaven_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::Wallhaven,
                    )));
                }
            }

            Message::SelectWallhavenSorting(sort) => {
                if self.wallhaven_sorting != sort {
                    self.wallhaven_sorting = sort;
                    if self.explore_source == OnlineSource::Unified {
                        return self.refresh_unified_explore();
                    }
                    self.wallhaven_page = 1;
                    self.wallhaven_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::Wallhaven,
                    )));
                }
            }

            Message::SelectWallhavenResolution(res) => {
                if self.wallhaven_resolution != res {
                    self.wallhaven_resolution = res;
                    self.wallhaven_page = 1;
                    self.wallhaven_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::Wallhaven,
                    )));
                }
            }

            Message::WallhavenSearchChanged(q) => {
                self.wallhaven_search = q;
            }

            Message::SubmitWallhavenSearch => {
                self.wallhaven_page = 1;
                self.wallhaven_wallpapers.clear();
                return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                    OnlineSource::Wallhaven,
                )));
            }

            Message::ClearWallhavenSearch => {
                if !self.wallhaven_search.is_empty() {
                    self.wallhaven_search.clear();
                    self.wallhaven_page = 1;
                    self.wallhaven_wallpapers.clear();
                    return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                        OnlineSource::Wallhaven,
                    )));
                }
            }

            Message::MinimalisticSearchChanged(q) => {
                self.minimalistic_search = q;
                self.minimalistic_page = 1;
                let paged = self.apply_minimalistic_filter();
                return self.queue_thumbnails(&paged);
            }

            Message::ClearMinimalisticSearch => {
                if !self.minimalistic_search.is_empty() {
                    self.minimalistic_search.clear();
                    self.minimalistic_page = 1;
                    let paged = self.apply_minimalistic_filter();
                    return self.queue_thumbnails(&paged);
                }
            }

            Message::OnlineThumbLoaded { id, path } => {
                self.online_thumbs.insert(id, path);
            }

            Message::OnlineThumbFailed { id } => {
                self.online_thumb_failures.insert(id);
            }

            Message::CancelOnlineDownload(id) => {
                if let Some(flag) = self.download_cancels.remove(&id) {
                    flag.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                self.downloading_online_ids.remove(&id);
                self.download_progress.remove(&id);
                if self.pending_auto_apply_id.as_deref() == Some(&id) {
                    self.pending_auto_apply_id = None;
                }
            }

            Message::DownloadOnlineWallpaper { item, auto_apply } => {
                self.downloading_online_ids.insert(item.id.clone());
                self.download_progress
                    .insert(item.id.clone(), (0, None, 0.0));
                let cancel_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                self.download_cancels
                    .insert(item.id.clone(), cancel_flag.clone());
                if auto_apply {
                    self.pending_auto_apply_id = Some(item.id.clone());
                }
                let client = self.http_client.clone();
                let id = item.id.clone();
                let url = item.full_url.clone();
                let dest = item.local_wallpaper_path();
                let thumb_src = item.local_thumb_path();

                let stream = cosmic::iced::stream::channel(
                    50,
                    move |mut output: cosmic::iced::futures::channel::mpsc::Sender<
                        cosmic::Action<Message>,
                    >| {
                        async move {
                            use cosmic::iced::futures::SinkExt;
                            let (tx, mut rx) =
                                tokio::sync::mpsc::channel::<(u64, Option<u64>, f32)>(30);
                            let client_task = client.clone();
                            let url_task = url.clone();
                            let dest_task = dest.clone();
                            let cancel_task = cancel_flag.clone();
                            let resolve_item = item.clone();

                            let dl_handle = tokio::spawn(async move {
                                let referer = resolve_item
                                    .source
                                    .needs_resolution()
                                    .then(|| resolve_item.full_url.clone());
                                let media_url = if resolve_item.source.needs_resolution() {
                                    resolve_download_url(&client_task, &resolve_item).await?
                                } else {
                                    url_task
                                };
                                download_to_file_with_progress(
                                    &client_task,
                                    &media_url,
                                    &dest_task,
                                    referer.as_deref(),
                                    Some(cancel_task),
                                    move |down, tot, pct| {
                                        let _ = tx.try_send((down, tot, pct));
                                    },
                                )
                                .await
                            });

                            // Forward real-time throttled progress updates to Iced UI
                            while let Some((downloaded, total, percent)) = rx.recv().await {
                                let _ = output
                                    .send(cosmic::Action::App(Message::DownloadProgressUpdated {
                                        id: id.clone(),
                                        downloaded,
                                        total,
                                        percent,
                                    }))
                                    .await;
                            }

                            let download_res = dl_handle
                                .await
                                .unwrap_or_else(|e| Err(format!("Download task error: {}", e)));

                            match download_res {
                                Ok(p) => {
                                    let target_thumb =
                                        crate::scanner::thumbs::thumb_path_for_video(&p);
                                    let is_image = p
                                        .extension()
                                        .and_then(|e| e.to_str())
                                        .map(|ext| {
                                            crate::scanner::IMAGE_EXTENSIONS
                                                .contains(&ext.to_lowercase().as_str())
                                        })
                                        .unwrap_or(false);

                                    let generated = if is_image {
                                        let _ = tokio::fs::remove_file(&target_thumb).await;
                                        crate::scanner::thumbs::generate_thumbnail(&p)
                                            .await
                                            .is_some()
                                    } else {
                                        false
                                    };

                                    if !generated && thumb_src.exists() && !target_thumb.exists() {
                                        if let Some(parent) = target_thumb.parent() {
                                            let _ = tokio::fs::create_dir_all(parent).await;
                                        }
                                        let _ = tokio::fs::copy(&thumb_src, &target_thumb).await;
                                    }

                                    let _ = output
                                        .send(cosmic::Action::App(
                                            Message::OnlineWallpaperDownloaded {
                                                id: id.clone(),
                                                path: p,
                                                auto_apply,
                                            },
                                        ))
                                        .await;
                                }
                                Err(err) => {
                                    let _ = output
                                        .send(cosmic::Action::App(
                                            Message::OnlineWallpaperDownloadFailed {
                                                id: id.clone(),
                                                error: err,
                                            },
                                        ))
                                        .await;
                                }
                            }
                        }
                    },
                );

                return cosmic::task::stream(stream);
            }

            Message::DownloadProgressUpdated {
                id,
                downloaded,
                total,
                percent,
            } => {
                self.download_progress
                    .insert(id, (downloaded, total, percent));
            }

            Message::OnlineWallpaperDownloaded {
                id,
                path,
                auto_apply,
            } => {
                self.download_cancels.remove(&id);
                self.downloading_online_ids.remove(&id);
                self.download_progress.remove(&id);
                self.rescan_and_update();
                let _ = self.config.save();

                let mut tasks = Vec::new();
                if let Some(item) = self.videos.iter().find(|v| v.path == path) {
                    if item.thumb_path.is_none() {
                        let vp = path.clone();
                        let vp_for_msg = path.clone();
                        let is_video = vp
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|ext| {
                                crate::scanner::VIDEO_EXTENSIONS
                                    .contains(&ext.to_lowercase().as_str())
                            })
                            .unwrap_or(false);
                        if is_video {
                            tasks.push(Task::perform(
                                async move {
                                    crate::scanner::thumbs::generate_thumbnail(&vp).await
                                },
                                move |thumb_opt| {
                                    if let Some(tp) = thumb_opt {
                                        cosmic::Action::App(Message::ThumbnailGenerated {
                                            video_path: vp_for_msg,
                                            thumb_path: tp,
                                        })
                                    } else {
                                        cosmic::Action::None
                                    }
                                },
                            ));
                        }
                    }
                }

                if auto_apply {
                    if self.pending_auto_apply_id.as_deref() == Some(&id) {
                        self.pending_auto_apply_id = None;
                        tasks.push(Task::done(cosmic::Action::App(
                            Message::ApplyDownloadedOnlineWallpaper(path),
                        )));
                    }
                } else {
                    let fname = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let msg_text =
                        format!("{}: {}", self.language.explore_toast_downloaded(), fname);
                    tasks.push(self.notify_with_action(
                        msg_text,
                        self.language.toast_open_folder(),
                        Message::OpenWallpapersFolder,
                    ));
                }

                if !tasks.is_empty() {
                    return Task::batch(tasks);
                }
            }

            Message::OnlineWallpaperDownloadFailed { id, error } => {
                self.download_cancels.remove(&id);
                let was_downloading = self.downloading_online_ids.remove(&id);
                self.download_progress.remove(&id);
                if self.pending_auto_apply_id.as_deref() == Some(&id) {
                    self.pending_auto_apply_id = None;
                }
                if was_downloading && !error.contains("canceled by user") {
                    return self.notify_error(format!(
                        "{} {}",
                        self.language.explore_error_prefix(),
                        error
                    ));
                }
            }

            Message::ApplyDownloadedOnlineWallpaper(path) => {
                let output = self.selected_output.clone();
                return Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                    video_path: path,
                    output,
                }));
            }

            Message::RemoveWallpaperFromLibrary(path) => {
                let was_active = self
                    .config
                    .current
                    .as_deref()
                    .map(|current| same_path(Path::new(current), &path))
                    .unwrap_or(false)
                    || self
                        .config
                        .wallpapers
                        .values()
                        .any(|assigned| same_path(Path::new(assigned), &path));

                let mut outputs_to_stop = Vec::new();
                if was_active {
                    for (out, assigned) in &self.config.wallpapers {
                        if same_path(Path::new(assigned), &path) {
                            outputs_to_stop.push(out.clone());
                        }
                    }
                    for out in &outputs_to_stop {
                        self.config.wallpapers.remove(out);
                    }
                    if self
                        .config
                        .current
                        .as_deref()
                        .map(|current| same_path(Path::new(current), &path))
                        .unwrap_or(false)
                    {
                        self.config.current = None;
                    }
                }

                // Files that live inside a scanned folder cannot be removed by
                // forgetting a custom entry: the next scan would bring them
                // back. Hide them instead. The file is never deleted here.
                let online_dir = crate::online::wallpapers_online_dir();
                let in_scanned_dir = !path_in(&path, &online_dir)
                    && self
                        .config
                        .dirs
                        .iter()
                        .any(|dir| path_in(&path, Path::new(dir)));
                if in_scanned_dir {
                    self.config.hide_from_library(&path);
                } else {
                    self.config
                        .custom_videos
                        .retain(|entry| !same_path(Path::new(entry), &path));
                    self.config
                        .added_at
                        .retain(|entry, _| !same_path(Path::new(entry), &path));
                }
                self.config
                    .favorites
                    .retain(|entry| !same_path(Path::new(entry), &path));
                let _ = self.config.save();
                self.rescan_and_update();

                let status = if in_scanned_dir {
                    self.language.library_hidden_toast()
                } else {
                    self.language.library_removed_toast()
                };
                return Task::batch([
                    self.stop_outputs_async(outputs_to_stop),
                    self.set_status(status),
                ]);
            }

            Message::DeleteDownloadedWallpaper(path) => {
                let was_active = self
                    .config
                    .current
                    .as_deref()
                    .map(|current| same_path(Path::new(current), &path))
                    .unwrap_or(false)
                    || self
                        .config
                        .wallpapers
                        .values()
                        .any(|assigned| same_path(Path::new(assigned), &path));

                let mut outputs_to_stop = Vec::new();
                if was_active {
                    for (out, assigned) in &self.config.wallpapers {
                        if same_path(Path::new(assigned), &path) {
                            outputs_to_stop.push(out.clone());
                        }
                    }
                    for out in &outputs_to_stop {
                        self.config.wallpapers.remove(out);
                    }
                    if self
                        .config
                        .current
                        .as_deref()
                        .map(|current| same_path(Path::new(current), &path))
                        .unwrap_or(false)
                    {
                        self.config.current = None;
                    }
                }

                // Safe check: only physically delete files inside Aura's
                // downloads folder. Report failures instead of pretending the
                // file was removed.
                let online_dir = crate::online::wallpapers_online_dir();
                let mut delete_error = None;
                if path_in(&path, &online_dir) {
                    if let Err(error) = std::fs::remove_file(&path) {
                        if error.kind() != std::io::ErrorKind::NotFound {
                            delete_error = Some(error.to_string());
                        }
                    }
                }

                self.config.forget_media(&path);
                let _ = self.config.save();
                self.rescan_and_update();

                let fname = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let had_error = delete_error.is_some();
                let status = match delete_error {
                    Some(error) => self.language.library_delete_failed(&fname, &error),
                    None => format!("{}: {}", self.language.library_deleted_toast(), fname),
                };
                let status_task = if had_error {
                    self.notify_error(status)
                } else {
                    self.set_status(status)
                };
                return Task::batch([self.stop_outputs_async(outputs_to_stop), status_task]);
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Self::Message> {
        // Keep each destination in a stable stack slot. Replacing its inactive
        // Space with the real page view creates a fresh widget subtree, so page
        // state (including scroll offsets) cannot leak between destinations.
        let page_content = cosmic::iced::widget::stack([
            self.view_page_layer(Page::Library),
            self.view_page_layer(Page::Explore),
            self.view_page_layer(Page::Monitors),
            self.view_page_layer(Page::Effects),
            self.view_page_layer(Page::Settings),
            self.view_page_layer(Page::About),
        ])
        .width(Length::Fill)
        .height(Length::Fill);

        let mode = self.nav_mode();
        let mut main_col = widget::column::with_capacity(4)
            .spacing(if self.window_width < 620.0 { 8 } else { 10 })
            .width(Length::Fill)
            .height(Length::Fill);

        if mode == NavMode::Tabs {
            main_col = main_col.push(self.view_nav_tabs());
        }

        let body: Element<_> = if mode != NavMode::Tabs {
            widget::row::with_capacity(2)
                .spacing(10)
                .height(Length::Fill)
                .push(self.view_sidebar())
                .push(page_content)
                .into()
        } else {
            page_content.into()
        };

        main_col = main_col.push(body);

        main_col = main_col.push(self.view_now_playing_bar());

        let content_width = (self.window_width - 28.0).max(300.0);
        let centered = widget::container(main_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .max_width(content_width.min(1640.0))
            .center_x(Length::Fill)
            .padding(if self.window_width < 620.0 { 8 } else { 14 });

        let root: Element<'_, Message> = widget::container(centered)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        // The notice layer must always be mounted: toggling the root structure
        // makes iced discard the widget tree, resetting scroll offsets.
        let notice_layer: Element<'_, Message> = widget::container(
            widget::column::with_capacity(1)
                .push_maybe(self.notice.as_ref().map(Self::view_notice)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Bottom)
        .padding([0, 0, 15, 0])
        .into();

        Element::from(
            cosmic::iced::widget::stack(vec![root, notice_layer])
                .width(Length::Fill)
                .height(Length::Fill),
        )
    }
}

impl AuraApp {
    fn toggle_parallax(
        &mut self,
        enabled: bool,
        confirmed_conflict: bool,
    ) -> Task<cosmic::Action<Message>> {
        if enabled {
            if !crate::depth::model_present() {
                if matches!(
                    &self.effects_model_status,
                    EffectsModelStatus::Downloading { .. }
                ) {
                    return self
                        .notify_error(self.language.settings_effects_enable_model_downloading());
                }
                return self.notify_with_action(
                    self.language.settings_effects_enable_model_required(),
                    self.language.settings_effects_download_action(),
                    Message::DownloadDepthModel,
                );
            }
            if !crate::depth::cpu_supports_avx() || !crate::effects::renderer_supported() {
                return self.notify_error(self.language.settings_effects_enable_unsupported());
            }
            if !self.config.wallpapers.values().any(|image| {
                let path = Path::new(image);
                path.is_file() && is_static_image(path)
            }) {
                return self.notify_error(self.language.settings_effects_enable_image_required());
            }
            if self.config.lyrics_enabled && !confirmed_conflict {
                self.effects_switch_confirm = Some(EffectsSwitchConfirm::Parallax);
                return Task::none();
            }
            switch_effects_to_parallax(&mut self.config);
        } else {
            self.config.parallax_enabled = false;
        }

        if enabled {
            self.depth_generation_failed.clear();
        }
        let _ = self.config.save();
        self.sync_effects()
    }

    fn toggle_lyrics(
        &mut self,
        enabled: bool,
        confirmed_conflict: bool,
    ) -> Task<cosmic::Action<Message>> {
        if enabled && !crate::effects::lyrics_backend_ready() {
            let message = if self.desktop_environment() == DesktopEnvironment::Gnome {
                self.language.settings_effects_lyrics_gnome_restart()
            } else {
                self.language.settings_effects_lyrics_unsupported()
            };
            return self.notify_error(message);
        }
        if enabled && self.config.parallax_enabled && !confirmed_conflict {
            self.effects_switch_confirm = Some(EffectsSwitchConfirm::Lyrics);
            return Task::none();
        }
        if enabled {
            switch_effects_to_lyrics(&mut self.config);
        } else {
            self.config.lyrics_enabled = false;
        }
        let _ = self.config.save();
        self.sync_effects()
    }

    fn view_notice(notice: &Notice) -> Element<'_, Message> {
        let spacing = cosmic::theme::active().cosmic().spacing;
        let controls = widget::row::with_capacity(2)
            .push_maybe(notice.action.as_ref().map(|(label, message)| {
                widget::button::text(label.clone())
                    .on_press(Message::NoticeAction(Box::new(message.clone())))
            }))
            .push(
                widget::button::icon(widget::icon::from_name("window-close-symbolic"))
                    .on_press(Message::DismissNotice),
            )
            .align_y(Alignment::Center)
            .spacing(spacing.space_xxs);
        let row = widget::row::with_capacity(2)
            .push(widget::text(notice.text.as_str()))
            .push(controls)
            .align_y(Alignment::Center)
            .spacing(spacing.space_s);
        widget::container(row)
            .padding([
                spacing.space_xxs,
                spacing.space_s,
                spacing.space_xxs,
                spacing.space_m,
            ])
            .class(cosmic::theme::Container::Tooltip)
            .into()
    }

    fn view_page_layer(&self, page: Page) -> Element<'_, Message> {
        let content: Element<'_, Message> = if self.active_page == page {
            match page {
                Page::Library => self.view_library(),
                Page::Explore => self.view_explore(),
                Page::Monitors => self.view_monitors(),
                Page::Effects => self.view_effects_page(),
                Page::Settings => self.view_settings(),
                Page::About => self.view_about(),
            }
        } else {
            widget::Space::new().into()
        };

        widget::container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn page_position(page: Page) -> u16 {
        match page {
            Page::Library => 0,
            Page::Explore => 1,
            Page::Monitors => 2,
            Page::Effects => 3,
            Page::Settings => 4,
            Page::About => 5,
        }
    }

    fn navigate_to_page(&mut self, page: Page) -> Task<cosmic::Action<Message>> {
        self.nav.activate_position(Self::page_position(page));
        self.active_page = page;
        if page == Page::Explore {
            self.unified_subtitle_visible = true;
            return Task::batch([
                self.load_page_data(page),
                Task::perform(
                    async {
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    },
                    |_| cosmic::Action::App(Message::HideExploreSubtitle),
                ),
            ]);
        }
        if page == Page::Settings {
            self.selected_settings_category = SettingsCategory::General;
        }
        self.load_page_data(page)
    }

    fn scroll_to_top(&self, id: cosmic::widget::Id) -> Task<cosmic::Action<Message>> {
        cosmic::iced::widget::scrollable::scroll_to(
            id,
            cosmic::iced::widget::scrollable::AbsoluteOffset {
                x: Some(0.0),
                y: Some(0.0),
            },
        )
    }

    fn load_page_data(&mut self, page: Page) -> Task<cosmic::Action<Message>> {
        if page == Page::Library {
            self.rescan_and_update();
        }
        if page == Page::Explore {
            let need_fetch = match self.explore_source {
                OnlineSource::MotionBGS => self.motionbgs_wallpapers.is_empty(),
                OnlineSource::LiveWallpapers4Free => self.livewallpapers4free_wallpapers.is_empty(),
                OnlineSource::Lively => self.lively_wallpapers.is_empty(),
                OnlineSource::DesktopHut => self.desktophut_wallpapers.is_empty(),
                OnlineSource::MoeWalls => self.moewalls_wallpapers.is_empty(),
                OnlineSource::WallpaperWaifu => self.wallpaperwaifu_wallpapers.is_empty(),
                OnlineSource::Bing => self.bing_wallpapers.is_empty(),
                OnlineSource::Wallhaven => self.wallhaven_wallpapers.is_empty(),
                OnlineSource::Minimalistic => self.minimalistic_all_wallpapers.is_empty(),
                OnlineSource::Unified => self.unified_wallpapers.is_empty(),
            };
            if need_fetch && !self.explore_loading {
                return Task::done(cosmic::Action::App(Message::FetchOnlineWallpapers(
                    self.explore_source,
                )));
            }
        }
        if page == Page::About && self.contributors.should_start() {
            self.contributors = crate::online::contributors::ContributorsState::Loading;
            let client = self.http_client.clone();
            return Task::perform(
                async move { crate::online::contributors::load(&client).await },
                |result| cosmic::Action::App(Message::ContributorsLoaded(result)),
            );
        }
        Task::none()
    }

    /// Reconciles wallpapers when no output topology change was detected.
    /// At login the compositor or mpvpaper can still be starting, so the
    /// synchronous spawn performed by `init` may fail (or detect no outputs).
    /// Without this retry the wallpaper stayed static until the user toggled
    /// autostart or changed the wallpaper manually.
    fn reconcile_missing_wallpapers(&mut self) -> Task<cosmic::Action<Message>> {
        if !self.uses_mpvpaper() || self.config.wallpapers.is_empty() {
            return Task::none();
        }
        if self.player_reconcile_in_flight
            || self
                .player_reconcile_after
                .is_some_and(|retry_at| Instant::now() < retry_at)
        {
            return Task::none();
        }

        let unknown_outputs = outputs_are_unknown(&self.outputs);
        let all_overrides = all_outputs_have_own_wallpaper(&self.outputs, &self.config.wallpapers);
        let candidates: Vec<(String, String)> = self
            .config
            .wallpapers
            .iter()
            .filter(|(output, path)| {
                std::path::Path::new(path).is_file()
                    && !(output.as_str() == "*" && all_overrides)
                    && (output.as_str() == "*"
                        || unknown_outputs
                        || self.outputs.iter().any(|monitor| monitor.name == **output))
            })
            .map(|(output, path)| (output.clone(), path.clone()))
            .collect();
        if candidates.is_empty() {
            self.player_reconcile_failures = 0;
            self.player_reconcile_after = None;
            return Task::none();
        }
        self.player_reconcile_in_flight = true;
        self.apply_wallpaper_entries(candidates, true)
    }

    fn reapply_all_wallpapers(&self) -> Task<cosmic::Action<Message>> {
        if !self.uses_mpvpaper() {
            let tasks: Vec<_> = self
                .config
                .wallpapers
                .iter()
                .filter(|(_, path)| std::path::Path::new(path).exists())
                .map(|(output, path)| {
                    Task::done(cosmic::Action::App(Message::ApplyWallpaper {
                        video_path: PathBuf::from(path),
                        output: output.clone(),
                    }))
                })
                .collect();
            return Task::batch(tasks);
        }
        let unknown_outputs = outputs_are_unknown(&self.outputs);
        let mut wallpapers: Vec<(String, String)> = self
            .config
            .wallpapers
            .iter()
            .filter(|(output, _)| {
                output.as_str() == "*"
                    || unknown_outputs
                    || self.outputs.iter().any(|monitor| monitor.name == **output)
            })
            .map(|(output, path)| (output.clone(), path.clone()))
            .collect();
        // A wildcard apply would recreate the hidden duplicate renderer when
        // every connected output already has its own wallpaper.
        if all_outputs_have_own_wallpaper(&self.outputs, &self.config.wallpapers) {
            wallpapers.retain(|(output, _)| output != "*");
        }
        wallpapers.sort_by_key(|(output, _)| if output == "*" { 0 } else { 1 });
        self.apply_wallpaper_entries(wallpapers, false)
    }

    fn apply_wallpaper_entries(
        &self,
        mut wallpapers: Vec<(String, String)>,
        only_missing: bool,
    ) -> Task<cosmic::Action<Message>> {
        if wallpapers.is_empty() {
            return Task::none();
        }
        wallpapers.sort_by_key(|(output, _)| if output == "*" { 0 } else { 1 });
        let output_names: Vec<String> = self
            .outputs
            .iter()
            .map(|output| output.name.clone())
            .collect();
        let scaling = self.config.scaling.clone();
        let mute = self.effective_mute();
        let volume = self.config.volume;
        let hwdec = self.config.hwdec.clone();
        let auto_pause = self.config.auto_pause;
        let gpu_preference = self.config.gpu_preference.clone();
        let engine = Arc::clone(&self.engine);
        let engine_op_lock = Arc::clone(&self.engine_op_lock);

        Task::perform(
            async move {
                let _operation = engine_op_lock.lock().await;
                let result = tokio::task::spawn_blocking(move || {
                    let mut engine = engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let active: std::collections::HashSet<String> = if only_missing {
                        engine.reap_dead_processes();
                        engine.ensure_sockets_discovered();
                        engine.active_keys().into_iter().collect()
                    } else {
                        std::collections::HashSet::new()
                    };
                    for (output, path) in wallpapers {
                        if only_missing && active.contains(&output) {
                            continue;
                        }
                        if !std::path::Path::new(&path).exists() {
                            continue;
                        }
                        let output_scaling = scaling
                            .get(&output)
                            .or_else(|| scaling.get("*"))
                            .cloned()
                            .unwrap_or_else(|| "fill".into());
                        engine
                            .set_wallpaper(
                                &output,
                                &path,
                                &output_scaling,
                                mute,
                                volume,
                                &hwdec,
                                auto_pause,
                                &gpu_preference,
                            )
                            .map_err(|error| error.to_string())?;
                    }
                    engine.retire_redundant_wildcard(&output_names);
                    Ok(())
                })
                .await;
                let result = match result {
                    Ok(result) => result,
                    Err(error) => Err(format!("Maintenance engine task failed: {error}")),
                };
                if only_missing {
                    Message::PlayerReconcileFinished(result)
                } else {
                    Message::EngineMaintenanceFinished(result)
                }
            },
            cosmic::Action::App,
        )
    }

    fn stop_outputs_async(&self, outputs: Vec<String>) -> Task<cosmic::Action<Message>> {
        if outputs.is_empty() {
            return Task::none();
        }
        let engine = Arc::clone(&self.engine);
        let engine_op_lock = Arc::clone(&self.engine_op_lock);
        Task::perform(
            async move {
                let _operation = engine_op_lock.lock().await;
                let result = tokio::task::spawn_blocking(move || {
                    let mut engine = engine
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    for output in outputs {
                        engine.stop_output(&output);
                    }
                    Ok(())
                })
                .await;
                let result = match result {
                    Ok(result) => result,
                    Err(error) => Err(format!("Stop engine task failed: {error}")),
                };
                Message::EngineMaintenanceFinished(result)
            },
            cosmic::Action::App,
        )
    }

    pub fn build_nav(lang: crate::i18n::Language, active_page: Page) -> nav_bar::Model {
        let mut nav = nav_bar::Model::default();

        nav.insert()
            .text(lang.nav_library())
            .data(Page::Library)
            .icon(widget::icon::from_name("video-x-generic-symbolic"));

        nav.insert()
            .text(lang.nav_explore())
            .data(Page::Explore)
            .icon(widget::icon::from_name("web-browser-symbolic"));

        nav.insert()
            .text(lang.nav_monitors())
            .data(Page::Monitors)
            .icon(widget::icon::from_name("video-display-symbolic"));

        nav.insert()
            .text(lang.nav_effects())
            .data(Page::Effects)
            .icon(widget::icon::from_name("fire-symbolic"));

        nav.insert()
            .text(lang.nav_settings())
            .data(Page::Settings)
            .icon(widget::icon::from_name("preferences-system-symbolic"));

        nav.insert()
            .text(lang.nav_about())
            .data(Page::About)
            .icon(widget::icon::from_name("help-about-symbolic"));

        match active_page {
            Page::Library => {
                nav.activate_position(0);
            }
            Page::Explore => {
                nav.activate_position(1);
            }
            Page::Monitors => {
                nav.activate_position(2);
            }
            Page::Effects => {
                nav.activate_position(3);
            }
            Page::Settings => {
                nav.activate_position(4);
            }
            Page::About => {
                nav.activate_position(5);
            }
        }

        nav
    }
}

fn rotation_apply_needed(current_wallpaper: Option<&str>, next_wallpaper: &std::path::Path) -> bool {
    current_wallpaper.map_or(true, |current| std::path::Path::new(current) != next_wallpaper)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::MonitorOutput;
    use std::collections::HashMap;

    #[test]
    fn switching_effects_disables_the_previous_conflicting_effect() {
        let mut config = Config::default();
        config.parallax_enabled = true;
        config.lyrics_enabled = true;

        switch_effects_to_lyrics(&mut config);
        assert!(config.lyrics_enabled);
        assert!(!config.parallax_enabled);

        switch_effects_to_parallax(&mut config);
        assert!(config.parallax_enabled);
        assert!(!config.lyrics_enabled);
    }

    #[test]
    fn desktop_apply_tokens_discard_overlapping_results() {
        let mut tokens = HashMap::new();
        let left = AuraApp::next_desktop_apply_token(&mut tokens, "eDP-1");
        let right = AuraApp::next_desktop_apply_token(&mut tokens, "HDMI-1");
        assert_eq!(tokens.get("eDP-1"), Some(&left));
        assert_eq!(tokens.get("HDMI-1"), Some(&right));

        let all = AuraApp::next_desktop_apply_token(&mut tokens, "*");
        assert_ne!(tokens.get("eDP-1"), Some(&left));
        assert_ne!(tokens.get("HDMI-1"), Some(&right));
        assert_eq!(tokens.get("*"), Some(&all));

        let left_again = AuraApp::next_desktop_apply_token(&mut tokens, "eDP-1");
        assert_ne!(tokens.get("*"), Some(&all));
        assert_eq!(tokens.get("eDP-1"), Some(&left_again));
    }

    #[test]
    fn parallax_pause_is_per_output_and_independent_of_video_pause() {
        let mut config = Config::default();
        config.parallax_enabled = true;
        config.auto_pause = false;
        config
            .wallpapers
            .insert("*".into(), "/wallpaper.jpg".into());
        let outputs = vec![
            MonitorOutput {
                name: "eDP-1".into(),
                ..MonitorOutput::default()
            },
            MonitorOutput {
                name: "HDMI-A-1".into(),
                ..MonitorOutput::default()
            },
        ];
        let mut snapshot = crate::toplevels::OcclusionSnapshot {
            available: true,
            ..crate::toplevels::OcclusionSnapshot::default()
        };
        snapshot.maximized.insert("eDP-1".into());
        snapshot.coverage.insert("HDMI-A-1".into(), 0.70);
        assert_eq!(
            parallax_paused_outputs(&config, &outputs, Some(&snapshot), false, true),
            std::collections::HashSet::from(["eDP-1".into()]),
        );
        snapshot.coverage.insert("HDMI-A-1".into(), 0.95);
        assert_eq!(
            parallax_paused_outputs(&config, &outputs, Some(&snapshot), false, true).len(),
            1
        );
        snapshot.coverage.insert("HDMI-A-1".into(), 1.0);
        assert_eq!(
            parallax_paused_outputs(&config, &outputs, Some(&snapshot), false, true).len(),
            2
        );
        config
            .wallpapers
            .insert("HDMI-A-1".into(), "/wallpaper.mp4".into());
        assert_eq!(
            parallax_paused_outputs(&config, &outputs, Some(&snapshot), false, true).len(),
            1
        );
        config.parallax_auto_pause = false;
        assert!(parallax_paused_outputs(&config, &outputs, Some(&snapshot), true, true).is_empty());
    }

    #[test]
    fn parallax_releases_stale_occlusion_and_respects_global_pause() {
        let mut config = Config::default();
        config.parallax_enabled = true;
        config
            .wallpapers
            .insert("*".into(), "/wallpaper.png".into());
        let outputs = vec![MonitorOutput {
            name: "eDP-1".into(),
            ..MonitorOutput::default()
        }];
        let mut stale = crate::toplevels::OcclusionSnapshot::default();
        stale.maximized.insert("eDP-1".into());
        assert!(parallax_paused_outputs(&config, &outputs, Some(&stale), false, true).is_empty());
        assert!(parallax_paused_outputs(&config, &outputs, None, false, true).is_empty());
        assert_eq!(
            parallax_paused_outputs(&config, &outputs, None, true, true),
            std::collections::HashSet::from(["eDP-1".into()]),
        );
        config.parallax_enabled = false;
        assert!(parallax_paused_outputs(&config, &outputs, None, true, true).is_empty());
    }

    #[test]
    fn lyrics_pause_uses_auto_pause_mode_and_falls_back_to_global_reasons() {
        let outputs = vec![
            MonitorOutput {
                name: "DP-1".into(),
                ..MonitorOutput::default()
            },
            MonitorOutput {
                name: "HDMI-A-1".into(),
                ..MonitorOutput::default()
            },
        ];
        let mut config = Config::default();
        let empty = lyrics_paused_outputs(&config, &outputs, None, true);
        assert!(empty.is_empty(), "lyrics disabled must never pause");

        config.lyrics_enabled = true;
        config.lyrics_auto_pause = true;
        let mut snapshot = crate::toplevels::OcclusionSnapshot {
            available: true,
            ..crate::toplevels::OcclusionSnapshot::default()
        };
        snapshot.coverage.insert("DP-1".into(), 0.30);
        config.auto_pause_mode = crate::config::AutoPauseMode::Partial;
        assert_eq!(
            lyrics_paused_outputs(&config, &outputs, Some(&snapshot), false),
            std::collections::HashSet::from(["DP-1".to_string()])
        );
        config.auto_pause_mode = crate::config::AutoPauseMode::Full;
        assert!(lyrics_paused_outputs(&config, &outputs, Some(&snapshot), false).is_empty());

        // Without a usable per-output snapshot only global reasons pause.
        snapshot.available = false;
        config.auto_pause_mode = crate::config::AutoPauseMode::Partial;
        assert!(lyrics_paused_outputs(&config, &outputs, Some(&snapshot), false).is_empty());
        assert_eq!(
            lyrics_paused_outputs(&config, &outputs, None, true).len(),
            2
        );

        config.lyrics_auto_pause = false;
        assert!(lyrics_paused_outputs(&config, &outputs, None, true).is_empty());
    }

    #[test]
    fn unified_responses_must_match_generation_and_requested_page() {
        assert!(unified_response_matches(7, 1, 7, 1));
        assert!(unified_response_matches(7, 2, 7, 2));
        assert!(!unified_response_matches(8, 1, 7, 1));
        assert!(!unified_response_matches(8, 2, 7, 2));
        assert!(!unified_response_matches(8, 3, 8, 2));
    }

    #[test]
    fn test_all_outputs_have_own_wallpaper() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("first.mp4");
        let second = dir.path().join("second.mp4");
        std::fs::write(&first, b"video").unwrap();
        std::fs::write(&second, b"video").unwrap();

        let outputs = vec![
            MonitorOutput {
                name: "eDP-1".into(),
                ..MonitorOutput::default()
            },
            MonitorOutput {
                name: "HDMI-A-1".into(),
                ..MonitorOutput::default()
            },
        ];

        let complete = HashMap::from([
            ("*".into(), first.to_string_lossy().into_owned()),
            ("eDP-1".into(), first.to_string_lossy().into_owned()),
            ("HDMI-A-1".into(), second.to_string_lossy().into_owned()),
        ]);
        assert!(all_outputs_have_own_wallpaper(&outputs, &complete));

        let one_missing = HashMap::from([
            ("*".into(), first.to_string_lossy().into_owned()),
            ("eDP-1".into(), first.to_string_lossy().into_owned()),
        ]);
        assert!(!all_outputs_have_own_wallpaper(&outputs, &one_missing));

        let wildcard_only = HashMap::from([("*".into(), first.to_string_lossy().into_owned())]);
        assert!(!all_outputs_have_own_wallpaper(&outputs, &wildcard_only));

        let missing_file = HashMap::from([
            ("eDP-1".into(), first.to_string_lossy().into_owned()),
            ("HDMI-A-1".into(), "/tmp/aura-missing-wallpaper.mp4".into()),
        ]);
        assert!(!all_outputs_have_own_wallpaper(&outputs, &missing_file));

        let fallback = vec![MonitorOutput {
            name: "*".into(),
            ..MonitorOutput::default()
        }];
        assert!(!all_outputs_have_own_wallpaper(&fallback, &wildcard_only));
    }

    #[test]
    fn test_custom_interval_input_is_sanitized_and_bounded() {
        assert_eq!(sanitize_interval_input("abc 45 min!"), "45");
        assert_eq!(sanitize_interval_input("12 34 56"), "12345");
        assert_eq!(sanitize_interval_input("no digits"), "");

        assert_eq!(parse_custom_interval("45"), Some(45));
        assert_eq!(parse_custom_interval(" 45 "), Some(45));
        assert_eq!(parse_custom_interval("1440"), Some(1440));
        assert_eq!(parse_custom_interval("0"), None);
        assert_eq!(parse_custom_interval("1441"), None);
        assert_eq!(parse_custom_interval("abc"), None);
    }

    #[test]
    fn test_switcher_scroll_accumulator_threshold() {
        let mut accum = 0.0f32;

        // Gentle touchpad events accumulate without stepping.
        for _ in 0..10 {
            accum = accumulate_switcher_scroll(accum, 3.0);
        }
        assert_eq!(accum, 30.0);
        assert_eq!(switcher_scroll_step(accum), 0);

        // Crossing the threshold yields a single forward step.
        accum = accumulate_switcher_scroll(accum, 35.0);
        assert_eq!(switcher_scroll_step(accum), 1);

        // Reversing direction discards the previous inertia.
        accum = accumulate_switcher_scroll(accum, -15.0);
        assert_eq!(accum, -15.0);
        assert_eq!(switcher_scroll_step(accum), 0);

        accum = accumulate_switcher_scroll(accum, -45.0);
        assert_eq!(switcher_scroll_step(accum), -1);
    }

    #[test]
    fn test_switcher_edge_scroll_margin_and_clamping() {
        assert!((switcher_edge_margin(1366.0) - 109.28).abs() < 0.01);
        assert_eq!(switcher_edge_margin(1920.0), 130.0);
        assert_eq!(switcher_edge_margin(500.0), 70.0);

        assert_eq!(switcher_edge_direction(1366.0, 1320.0), 1);
        assert_eq!(switcher_edge_direction(1920.0, 50.0), -1);
        assert_eq!(switcher_edge_direction(1920.0, 960.0), 0);
        assert_eq!(switcher_edge_direction(1920.0, 1850.0), 1);
    }
}
