use crate::config::{AppPaths, AppSettings, CardSize, Language, TrayBehavior, ViewMode};
use crate::core::diagnostics::{self, CacheInfo, CacheTarget};
use crate::core::ini_editor::{self, FgConfig, SrConfig};
use crate::core::scanner::{self, compare_semver, GameEntry};
use crate::core::updater::{self, JobUpdate, ReleaseInfo, FG_REPO, LAUNCHER_REPO, SR_REPO};
use crate::gpu::{self, GpuInfo};
use crate::i18n;
use crate::icons;
use crate::theme::{self, ResolvedTheme, ThemeSyncState, ACCENT_SWATCHES, THEME_PRESETS};
use crate::tray::{self, TrayCommand};
use crate::ui;
use crate::widgets::{modal_layer, ripple};
use iced::futures::SinkExt;
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::mouse::Interaction;
use iced::widget::{
    button, column, container, horizontal_space, image as iced_image, mouse_area, progress_bar,
    row, scrollable, slider, stack, text, text_input, toggler, vertical_space, Column, Row,
};
use iced::{
    window, Alignment, Background, Border, Color, ContentFit, Element, Length, Subscription, Task,
    Theme,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

fn search_input_id() -> text_input::Id {
    text_input::Id::new("library_search_input")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Library,
    Updates,
    Customize,
    Folders,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryFilter {
    All,
    Installed,
    Updates,
    Favorites,
    Hidden,
}

#[derive(Debug, Clone)]
pub struct ActivityState {
    pub active: bool,
    pub running: bool,
    pub ok: bool,
    pub title: String,
    pub target_progress: f32,
    pub display_progress: f32,
    pub expanded: bool,
    pub log_height_anim: f32,
    pub logs: Vec<String>,
}

impl Default for ActivityState {
    fn default() -> Self {
        Self {
            active: false,
            running: false,
            ok: true,
            title: String::new(),
            target_progress: 0.0,
            display_progress: 0.0,
            expanded: false,
            log_height_anim: 0.0,
            logs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeDir {
    North,
    South,
    East,
    West,
    NorthWest,
    SouthEast,
    SouthWest,
}

#[cfg(windows)]
fn start_native_resize(dir: ResizeDir) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, PostMessageW, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT,
        HTTOP, HTTOPLEFT, WM_NCLBUTTONDOWN,
    };
    let ht = match dir {
        ResizeDir::West => HTLEFT,
        ResizeDir::East => HTRIGHT,
        ResizeDir::North => HTTOP,
        ResizeDir::NorthWest => HTTOPLEFT,
        ResizeDir::South => HTBOTTOM,
        ResizeDir::SouthWest => HTBOTTOMLEFT,
        ResizeDir::SouthEast => HTBOTTOMRIGHT,
    };
    unsafe {
        let hwnd = GetForegroundWindow();
        if !hwnd.is_null() {
            ReleaseCapture();
            PostMessageW(hwnd, WM_NCLBUTTONDOWN, ht as usize, 0);
        }
    }
}

#[cfg(not(windows))]
fn start_native_resize(_dir: ResizeDir) {}

#[cfg(windows)]
fn apply_windows_rounded_corners(title: &str) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetForegroundWindow};

    let wide_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hwnd = FindWindowW(std::ptr::null(), wide_title.as_ptr());
        if hwnd.is_null() {
            hwnd = GetForegroundWindow();
        }
        if !hwnd.is_null() {
            let pref: i32 = DWMWCP_ROUND as i32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &pref as *const i32 as *const _,
                std::mem::size_of::<i32>() as u32,
            );
            // Disable Windows 11 1px perimeter border line around the window
            let no_border: u32 = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                &no_border as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[cfg(not(windows))]
fn apply_windows_rounded_corners(_title: &str) {}

#[cfg(windows)]
fn is_window_maximized(title: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, IsZoomed};
    let wide_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), wide_title.as_ptr());
        !hwnd.is_null() && IsZoomed(hwnd) != 0
    }
}

#[cfg(not(windows))]
fn is_window_maximized(_title: &str) -> bool {
    false
}

#[derive(Debug, Clone)]
pub enum Message {
    SelectTab(NavTab),
    SearchChanged(String),
    FilterChanged(LibraryFilter),
    ViewModeChanged(ViewMode),
    ToggleLanguage,
    SelectTheme(String),
    AccentHexChanged(String),
    PickAccentSwatch(String),
    RadiusChanged(f32),
    OpacityChanged(u8),
    CardSizeChanged(CardSize),
    ThemeSyncToggled(bool),
    TrayBehaviorChanged(TrayBehavior),
    WindowCloseRequested(window::Id),
    WindowResized(window::Id, iced::Size),
    WindowOpened(window::Id),
    WindowIdResolved(Option<window::Id>),
    DragWindow,
    ResizeWindow(ResizeDir),
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseOrTrayWindow,
    TrayEvent(TrayCommand),
    PollThemeSync,
    AnimFrame(Instant),
    KeyPressed(Key, Modifiers),
    NoOp,

    // Phase 2: Real Scanner, Covers, Releases, Drawer, Jobs, Folders
    RescanGames,
    GamesScanned(Vec<GameEntry>),
    CoverResolved(String, Option<PathBuf>, Option<PathBuf>),
    CheckUpdates,
    ReleasesFetched(Box<(ReleaseInfo, ReleaseInfo, ReleaseInfo)>),
    DownloadComponentPackage(String),
    RunUpdateAll,
    RunSelfUpdate,
    OpenGameDrawer(String),
    CloseGameDrawer,
    LaunchGame(String),
    OpenGameFolder(String),
    ToggleGameFavorite(String),
    ToggleGameHidden(String),
    ToggleAntiCheatConfirm(String, bool),
    DrawerToggleWantFg(bool),
    DrawerToggleWantSr(bool),
    DrawerToggleAdvanced,
    DrawerToggleCustomize,
    DrawerSetOptiScalerMode(bool),
    DrawerSetLegacyMonolithic(bool),
    DrawerNameChanged(String),
    DrawerArgsChanged(String),
    SaveDrawerCustomization(String),
    PickGameCover(String),
    PickGameHero(String),
    GameArtworkPicked(String, bool, Option<PathBuf>),
    ResetGameArt(String),
    PickGameCustomExe(String),
    GameCustomExePicked(String, Option<PathBuf>),
    ClearGameCustomExe(String),
    DrawerSetFgMode(String),
    DrawerSetDfgAdaptive(bool),
    DrawerSetDfgAuto(bool),
    DrawerSetDfgTarget(i32),
    DrawerSetDfgTargetText(String),
    DrawerSetTargetBaseFps(i32),
    DrawerSetTargetBaseFpsText(String),
    DrawerSetQueueCut(String),
    DrawerSetUpgradeFsr31(bool),
    DrawerSetSrMode(String),
    DrawerSetSrSharpness(String),
    DrawerSetVrrMode(i32),
    DrawerSetManualHz(i32),
    DrawerSetManualHzText(String),
    DrawerSetTelemetry(bool),
    DrawerSetFpsCounter(bool),
    DrawerSetDepthAware(bool),
    DrawerSetFgGuard(bool),
    DrawerSetAntiGhost(bool),
    DrawerSetHudFix(bool),
    DrawerSetDisableHudless(i32),
    DrawerSetNeuralScale(i32),
    DrawerSetRdna2Int8(i32),
    DrawerSetHighPrioQueue(bool),
    DrawerSetTearFree(bool),
    DrawerSetBlockInput(bool),
    DrawerSetOverlayTheme(String),
    SaveDrawerConfigs(String),
    DrawerConfigsSaved(String, Option<FgConfig>, Option<SrConfig>, Result<(), String>),
    InstallSelectedForGame(String),
    UninstallSelectedForGame(String),
    PickCustomFolder,
    CustomFolderPicked(Option<PathBuf>),
    RemoveCustomFolder(String),
    JobEvent(JobUpdate),
    ToggleActivityLog,
    DismissActivity,

    // Phase 3 / 4: System, Diagnostics, Cache Cleaner, Profile Backup, Startup
    StartWithWindowsToggled(bool),
    AutoCheckUpdatesToggled(bool),
    IncludePrereleasesToggled(bool),
    ReduceMotionToggled(bool),
    RefreshCacheInfo,
    CacheInfoLoaded(CacheInfo),
    ClearCache(CacheTarget),
    CacheCleared(Result<CacheInfo, String>, CacheTarget),
    CreateSupportBundle(Option<String>),
    SupportBundleCreated(bool, Result<(PathBuf, u64), String>),
    OpenDataFolder,
    ExportProfile,
    ProfileExportPicked(Option<PathBuf>),
    ImportProfile,
    ProfileImportPicked(Option<PathBuf>),
}

pub struct LauncherApp {
    pub paths: AppPaths,
    pub settings: AppSettings,
    pub gpu_info: GpuInfo,
    pub theme_sync: ThemeSyncState,
    pub tab: NavTab,
    pub search_query: String,
    pub filter: LibraryFilter,
    pub activity: ActivityState,
    pub main_window_id: Option<window::Id>,
    pub window_width: f32,
    pub tray_rx: Arc<Mutex<Option<mpsc::UnboundedReceiver<TrayCommand>>>>,
    pub job_tx: mpsc::UnboundedSender<JobUpdate>,
    pub job_rx: Arc<Mutex<Option<mpsc::UnboundedReceiver<JobUpdate>>>>,
    pub logo_handle: Option<iced_image::Handle>,
    pub ambient_bg_handle: iced_image::Handle,

    // Phase 2 Core State
    pub games: Vec<GameEntry>,
    pub scanning: bool,
    pub checking_updates: bool,
    pub cover_handles: HashMap<String, iced_image::Handle>,
    pub thumb_handles: HashMap<String, iced_image::Handle>,
    pub hero_handles: HashMap<String, iced_image::Handle>,
    pub rel_fg: ReleaseInfo,
    pub rel_sr: ReleaseInfo,
    pub rel_launcher: ReleaseInfo,

    // Animated Slide-over Game Drawer State
    pub selected_game_id: Option<String>,
    pub drawer_open: bool,
    pub drawer_anim: f32,
    pub drawer_want_fg: bool,
    pub drawer_want_sr: bool,
    pub drawer_optiscaler_mode: bool,
    pub drawer_legacy_monolithic: bool,
    pub drawer_show_advanced: bool,
    pub drawer_show_customize: bool,
    pub drawer_name_edit: String,
    pub drawer_args_edit: String,
    pub drawer_dfg_target_text: String,
    pub drawer_manual_hz_text: String,
    pub drawer_target_base_fps_text: String,
    pub drawer_fg_edit: Option<FgConfig>,
    pub drawer_sr_edit: Option<SrConfig>,
    pub drawer_fg_dirty: bool,
    pub drawer_sr_dirty: bool,
    pub drawer_saving: bool,
    pub drawer_status_msg: Option<(bool, String)>,

    // Phase 3 / 4 System & Diagnostics State
    pub cache_info: CacheInfo,
    pub pending_cache_refresh: bool,
    pub system_busy: bool,
    pub system_status_msg: Option<(bool, String)>,

    // Smooth 60fps animation state (0% idle CPU when settled)
    pub last_frame: Option<Instant>,
    pub last_drag_press: Option<Instant>,
    pub tab_anim: f32,
    pub prev_theme: Option<ResolvedTheme>,
    pub theme_blend: f32,
}

impl LauncherApp {
    pub fn boot() -> (Self, Task<Message>) {
        let paths = AppPaths::resolve();
        let mut settings = AppSettings::load(&paths.settings_path);
        settings.start_with_windows = diagnostics::get_run_at_startup();
        let mut theme_sync = ThemeSyncState::default();

        if let Some(upd) = theme_sync.poll(&paths.theme_sync_path) {
            settings.sync_theme_with_overlay = upd.sync_enabled;
            if upd.sync_enabled && !upd.theme.is_empty() {
                let target = theme::find_preset(&upd.theme).id.to_string();
                if target != settings.theme {
                    settings.accent_color.clear();
                    settings.theme = target;
                }
            }
            settings.save(&paths.settings_path);
        } else {
            theme_sync.write(
                &paths.theme_sync_path,
                settings.sync_theme_with_overlay,
                &settings.theme,
            );
        }

        let gpu_info = gpu::detect_gpu_info();
        crate::config::append_log(
            &paths.log_path,
            &format!(
                "Starting NoExcuse Launcher v{} (Native Rust / iced) | GPU: {} (0x{:04X}:0x{:04X}{})",
                env!("CARGO_PKG_VERSION"),
                gpu_info.name,
                gpu_info.vendor_id,
                gpu_info.device_id,
                if gpu_info.is_rdna4 { ", RDNA 4" } else { "" }
            ),
        );

        let rx = tray::spawn_tray_thread();
        let (job_tx, job_rx) = mpsc::unbounded_channel();
        let initial_rt = ResolvedTheme::build(
            &settings.theme,
            &settings.accent_color,
            settings.corner_radius,
            settings.surface_opacity,
        );
        let logo_handle = theme::generate_recolored_logo_handle(initial_rt);
        let ambient_bg_handle = theme::generate_ambient_bg_handle(initial_rt);

        let rel_fg = updater::cached_release_info("fg", FG_REPO, &paths.packages_dir);
        let rel_sr = updater::cached_release_info("sr", SR_REPO, &paths.packages_dir);
        let rel_launcher =
            updater::cached_release_info("launcher", LAUNCHER_REPO, &paths.packages_dir);

        let custom_folders = settings.custom_folders.clone();
        let covers_dir = paths.covers_dir.clone();
        let pkg_dir = paths.packages_dir.clone();
        let paths_for_cache = paths.clone();
        let auto_check = settings.auto_check_updates;
        let (initial_window_width, _) = settings.window_bounds.initial_size();

        let app = Self {
            paths,
            settings,
            gpu_info,
            theme_sync,
            tab: NavTab::Library,
            search_query: String::new(),
            filter: LibraryFilter::All,
            activity: ActivityState::default(),
            main_window_id: None,
            window_width: initial_window_width,
            tray_rx: Arc::new(Mutex::new(Some(rx))),
            job_tx,
            job_rx: Arc::new(Mutex::new(Some(job_rx))),
            logo_handle,
            ambient_bg_handle,
            games: Vec::new(),
            scanning: true,
            checking_updates: auto_check,
            cover_handles: HashMap::new(),
            thumb_handles: HashMap::new(),
            hero_handles: HashMap::new(),
            rel_fg,
            rel_sr,
            rel_launcher,
            selected_game_id: None,
            drawer_open: false,
            drawer_anim: 0.0,
            drawer_want_fg: true,
            drawer_want_sr: true,
            drawer_optiscaler_mode: false,
            drawer_legacy_monolithic: false,
            drawer_show_advanced: false,
            drawer_show_customize: false,
            drawer_name_edit: String::new(),
            drawer_args_edit: String::new(),
            drawer_dfg_target_text: String::new(),
            drawer_manual_hz_text: String::new(),
            drawer_target_base_fps_text: String::new(),
            drawer_fg_edit: None,
            drawer_sr_edit: None,
            drawer_fg_dirty: false,
            drawer_sr_dirty: false,
            drawer_saving: false,
            drawer_status_msg: None,
            cache_info: CacheInfo::default(),
            pending_cache_refresh: false,
            system_busy: false,
            system_status_msg: None,
            last_frame: None,
            last_drag_press: None,
            tab_anim: 1.0,
            prev_theme: None,
            theme_blend: 1.0,
        };

        let scan_task = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    scanner::scan_all_games(&custom_folders, &covers_dir)
                })
                .await
                .unwrap_or_default()
            },
            Message::GamesScanned,
        );

        let cache_task = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || diagnostics::compute_cache_info(&paths_for_cache))
                    .await
                    .unwrap_or_default()
            },
            Message::CacheInfoLoaded,
        );

        let mut tasks = vec![
            window::get_latest().map(Message::WindowIdResolved),
            scan_task,
            cache_task,
        ];

        let include_pre = app.settings.include_prereleases;
        if auto_check {
            let check_task = Task::perform(
                async move {
                    let client = updater::build_http_client();
                    let (fg, sr, ln) = tokio::join!(
                        updater::fetch_latest_release(&client, "fg", FG_REPO, &pkg_dir, include_pre),
                        updater::fetch_latest_release(&client, "sr", SR_REPO, &pkg_dir, include_pre),
                        updater::fetch_latest_release(&client, "launcher", LAUNCHER_REPO, &pkg_dir, include_pre),
                    );
                    (fg, sr, ln)
                },
                |(fg, sr, ln)| Message::ReleasesFetched(Box::new((fg, sr, ln))),
            );
            tasks.push(check_task);
        }

        (app, Task::batch(tasks))
    }

    pub fn title(&self) -> String {
        format!("NoExcuse Launcher v{}", env!("CARGO_PKG_VERSION"))
    }

    pub fn display_name_for(&self, g: &GameEntry) -> String {
        self.settings
            .game_override_str(&g.id, "customName")
            .unwrap_or_else(|| g.name.clone())
    }

    pub fn game_fg_needs_update(&self, g: &GameEntry) -> bool {
        if self.rel_fg.latest_tag.is_empty() {
            return false;
        }
        let std_out = g.fg_installed
            && !g.fg_version.is_empty()
            && compare_semver(&self.rel_fg.latest_tag, &g.fg_version) > 0;
        let opti_out = g.opti_fg_installed
            && !g.opti_fg_version.is_empty()
            && compare_semver(&self.rel_fg.latest_tag, &g.opti_fg_version) > 0;
        std_out || opti_out
    }

    pub fn game_sr_needs_update(&self, g: &GameEntry) -> bool {
        if self.rel_sr.latest_tag.is_empty() {
            return false;
        }
        let std_out = g.sr_installed
            && !g.sr_version.is_empty()
            && compare_semver(&self.rel_sr.latest_tag, &g.sr_version) > 0;
        let opti_out = g.opti_sr_installed
            && !g.opti_sr_version.is_empty()
            && compare_semver(&self.rel_sr.latest_tag, &g.opti_sr_version) > 0;
        std_out || opti_out
    }

    pub fn game_has_update(&self, g: &GameEntry) -> bool {
        self.game_fg_needs_update(g) || self.game_sr_needs_update(g)
    }

    pub fn pending_update_games(&self) -> Vec<&GameEntry> {
        self.games
            .iter()
            .filter(|g| !self.settings.game_override_bool(&g.id, "hidden") && self.game_has_update(g))
            .collect()
    }

    pub fn filtered_games(&self) -> Vec<&GameEntry> {
        let mut list: Vec<&GameEntry> = self
            .games
            .iter()
            .filter(|g| ui::library::matches_filter(self, g, self.filter, &self.search_query))
            .collect();
        // Pin favorites to top
        list.sort_by(|a, b| {
            let af = self.settings.game_override_bool(&a.id, "favorite");
            let bf = self.settings.game_override_bool(&b.id, "favorite");
            bf.cmp(&af).then_with(|| {
                let am = a.fg_installed || a.sr_installed || a.opti_fg_installed || a.opti_sr_installed;
                let bm = b.fg_installed || b.sr_installed || b.opti_fg_installed || b.opti_sr_installed;
                bm.cmp(&am).then_with(|| {
                    self.display_name_for(a)
                        .to_lowercase()
                        .cmp(&self.display_name_for(b).to_lowercase())
                })
            })
        });
        list
    }

    fn target_theme(&self) -> ResolvedTheme {
        ResolvedTheme::build(
            &self.settings.theme,
            &self.settings.accent_color,
            self.settings.corner_radius,
            self.settings.surface_opacity,
        )
    }

    pub fn resolved_theme(&self) -> ResolvedTheme {
        let target = self.target_theme();
        if let Some(prev) = self.prev_theme {
            if self.theme_blend < 0.999 {
                let t = ease_out_cubic(self.theme_blend);
                return lerp_resolved_theme(prev, target, t);
            }
        }
        target
    }

    pub fn theme(&self) -> Theme {
        self.resolved_theme().to_iced_theme()
    }

    fn has_active_animation(&self) -> bool {
        if self.settings.reduce_motion {
            return false;
        }
        let log_target = if self.activity.expanded { 1.0 } else { 0.0 };
        let log_moving = (self.activity.log_height_anim - log_target).abs() > 0.004;
        let prog_moving = self.activity.active
            && (self.activity.display_progress - self.activity.target_progress).abs() > 0.15;
        let drawer_target = if self.drawer_open { 1.0 } else { 0.0 };
        let drawer_moving = (self.drawer_anim - drawer_target).abs() > 0.004;
        let tab_moving = self.tab_anim < 0.996;
        let theme_moving = self.theme_blend < 0.996;
        log_moving || prog_moving || drawer_moving || tab_moving || theme_moving
    }

    fn begin_theme_transition(&mut self) {
        if self.settings.reduce_motion {
            self.prev_theme = None;
            self.theme_blend = 1.0;
        } else {
            self.prev_theme = Some(self.resolved_theme());
            self.theme_blend = 0.0;
            self.last_frame = Some(Instant::now());
        }
    }

    fn refresh_ambient_bg(&mut self) {
        let rt = self.resolved_theme();
        self.ambient_bg_handle = theme::generate_ambient_bg_handle(rt);
        self.logo_handle = theme::generate_recolored_logo_handle(rt);
    }

    fn propagate_overlay_theme_to_games(&mut self) {
        if !self.settings.sync_theme_with_overlay {
            return;
        }
        let overlay_id = theme::find_preset(&self.settings.theme)
            .overlay_id
            .to_string();
        let mut ini_paths = Vec::new();
        for g in &mut self.games {
            if g.fg_installed {
                let ini = PathBuf::from(&g.dll_dir).join("rdna3_mlfg.ini");
                if !g.fg_config.theme.eq_ignore_ascii_case(&overlay_id) {
                    g.fg_config.theme = overlay_id.clone();
                    ini_paths.push(ini);
                } else if ini.is_file() {
                    ini_paths.push(ini);
                }
            }
        }
        if let Some(ref mut fg) = self.drawer_fg_edit {
            fg.theme = overlay_id.clone();
        }
        if ini_paths.is_empty() {
            return;
        }
        tokio::task::spawn_blocking(move || {
            for ini in ini_paths {
                if !ini.is_file() {
                    continue;
                }
                let cur = ini_editor::read_ini_value(&ini, "Settings", "OverlayTheme", "");
                if cur.eq_ignore_ascii_case(&overlay_id) {
                    continue;
                }
                let _ = ini_editor::write_ini_values(
                    &ini,
                    "Settings",
                    &[("OverlayTheme", overlay_id.clone())],
                );
            }
        });
    }

    fn with_window_id(
        &self,
        mut f: impl FnMut(window::Id) -> Task<Message> + Send + 'static,
    ) -> Task<Message> {
        if let Some(id) = self.main_window_id {
            f(id)
        } else {
            window::get_latest().then(move |maybe_id| {
                if let Some(id) = maybe_id {
                    f(id)
                } else {
                    Task::none()
                }
            })
        }
    }

    fn spawn_rescan(&mut self) -> Task<Message> {
        self.scanning = true;
        let custom_folders = self.settings.custom_folders.clone();
        let covers_dir = self.paths.covers_dir.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    scanner::scan_all_games(&custom_folders, &covers_dir)
                })
                .await
                .unwrap_or_default()
            },
            Message::GamesScanned,
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(id) | Message::WindowIdResolved(Some(id)) => {
                self.main_window_id = Some(id);
                apply_windows_rounded_corners(&self.title());
                Task::none()
            }
            Message::WindowIdResolved(None) => {
                apply_windows_rounded_corners(&self.title());
                Task::none()
            }
            Message::NoOp => Task::none(),
            Message::KeyPressed(key, mods) => {
                if key == Key::Named(Named::Escape) && self.drawer_open {
                    return self.update(Message::CloseGameDrawer);
                } else if key == Key::Named(Named::F5) {
                    return self.update(Message::RescanGames);
                } else if mods.control()
                    && matches!(key.as_ref(), Key::Character(c) if c.eq_ignore_ascii_case("f"))
                {
                    if self.tab != NavTab::Library {
                        self.tab = NavTab::Library;
                        if !self.settings.reduce_motion {
                            self.tab_anim = 0.0;
                            self.last_frame = Some(Instant::now());
                        }
                    }
                    return text_input::focus(search_input_id());
                }
                Task::none()
            }
            Message::SelectTab(tab) => {
                if self.tab != tab {
                    self.tab = tab;
                    if !self.settings.reduce_motion {
                        self.tab_anim = 0.0;
                        self.last_frame = Some(Instant::now());
                    }
                    if tab == NavTab::System {
                        let paths = self.paths.clone();
                        return Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    diagnostics::compute_cache_info(&paths)
                                })
                                .await
                                .unwrap_or_default()
                            },
                            Message::CacheInfoLoaded,
                        );
                    }
                }
                Task::none()
            }
            Message::SearchChanged(q) => {
                self.search_query = q;
                if self.tab != NavTab::Library {
                    self.tab = NavTab::Library;
                }
                Task::none()
            }
            Message::FilterChanged(f) => {
                self.filter = f;
                if self.tab != NavTab::Library {
                    self.tab = NavTab::Library;
                }
                Task::none()
            }
            Message::ViewModeChanged(vm) => {
                self.settings.view_mode = vm;
                self.settings.save(&self.paths.settings_path);
                if self.tab != NavTab::Library {
                    self.tab = NavTab::Library;
                }
                Task::none()
            }
            Message::ToggleLanguage => {
                self.settings.language = match self.settings.language {
                    Language::Tr => Language::En,
                    Language::En => Language::Tr,
                };
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::SelectTheme(id) => {
                self.begin_theme_transition();
                self.settings.theme = theme::find_preset(&id).id.to_string();
                self.settings.save(&self.paths.settings_path);
                self.refresh_ambient_bg();
                if self.settings.sync_theme_with_overlay {
                    self.theme_sync
                        .write(&self.paths.theme_sync_path, true, &self.settings.theme);
                    self.propagate_overlay_theme_to_games();
                }
                Task::none()
            }
            Message::AccentHexChanged(hex) => {
                self.begin_theme_transition();
                self.settings.accent_color = hex;
                self.settings.save(&self.paths.settings_path);
                self.refresh_ambient_bg();
                Task::none()
            }
            Message::PickAccentSwatch(hex) => {
                self.begin_theme_transition();
                self.settings.accent_color = hex;
                self.settings.save(&self.paths.settings_path);
                self.refresh_ambient_bg();
                Task::none()
            }
            Message::RadiusChanged(r) => {
                self.settings.corner_radius = r.round();
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::OpacityChanged(op) => {
                self.settings.surface_opacity = op;
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::CardSizeChanged(sz) => {
                self.settings.card_size = sz;
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::ThemeSyncToggled(enabled) => {
                self.settings.sync_theme_with_overlay = enabled;
                self.settings.save(&self.paths.settings_path);
                self.theme_sync
                    .write(&self.paths.theme_sync_path, enabled, &self.settings.theme);
                if enabled {
                    self.propagate_overlay_theme_to_games();
                }
                Task::none()
            }
            Message::TrayBehaviorChanged(tb) => {
                self.settings.tray_behavior = tb;
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::DragWindow => {
                let now = Instant::now();
                let is_double = self
                    .last_drag_press
                    .map(|p| now.saturating_duration_since(p) < Duration::from_millis(320))
                    .unwrap_or(false);
                if is_double {
                    self.last_drag_press = None;
                    self.with_window_id(|id| {
                        window::change_mode(id, window::Mode::Windowed)
                            .chain(window::toggle_maximize(id))
                    })
                } else {
                    self.last_drag_press = Some(now);
                    self.with_window_id(window::drag)
                }
            }
            Message::ResizeWindow(dir) => {
                start_native_resize(dir);
                Task::none()
            }
            Message::MinimizeWindow => {
                let to_tray = self.settings.tray_behavior == TrayBehavior::MinimizeToTray;
                self.with_window_id(move |id| {
                    if to_tray {
                        window::change_mode(id, window::Mode::Hidden)
                    } else {
                        window::change_mode(id, window::Mode::Windowed)
                            .chain(window::minimize(id, true))
                    }
                })
            }
            Message::ToggleMaximizeWindow => self.with_window_id(|id| {
                window::change_mode(id, window::Mode::Windowed)
                    .chain(window::toggle_maximize(id))
            }),
            Message::CloseOrTrayWindow => {
                if self.settings.tray_behavior == TrayBehavior::CloseToTray {
                    self.with_window_id(|id| window::change_mode(id, window::Mode::Hidden))
                } else {
                    iced::exit()
                }
            }
            Message::WindowCloseRequested(id) => {
                self.main_window_id = Some(id);
                if self.settings.tray_behavior == TrayBehavior::CloseToTray {
                    window::change_mode(id, window::Mode::Hidden)
                } else {
                    iced::exit()
                }
            }
            Message::WindowResized(id, size) => {
                self.main_window_id = Some(id);
                if size.width >= 600.0 && size.height >= 400.0 {
                    self.window_width = size.width;
                    let maximized = is_window_maximized(&self.title());
                    self.settings.window_bounds.maximized = maximized;
                    if !maximized {
                        self.settings.window_bounds.w = size.width.clamp(920.0, 3840.0);
                        self.settings.window_bounds.h = size.height.clamp(620.0, 2160.0);
                        self.settings.window_bounds.valid = true;
                    }
                    self.settings.save(&self.paths.settings_path);
                }
                Task::none()
            }
            Message::TrayEvent(cmd) => match cmd {
                TrayCommand::Open => self.with_window_id(|id| {
                    window::change_mode(id, window::Mode::Windowed)
                        .chain(window::minimize(id, false))
                        .chain(window::gain_focus(id))
                }),
                TrayCommand::CheckUpdates => {
                    self.tab = NavTab::Updates;
                    let show = self.with_window_id(|id| {
                        window::change_mode(id, window::Mode::Windowed)
                            .chain(window::minimize(id, false))
                            .chain(window::gain_focus(id))
                    });
                    let check = self.update(Message::CheckUpdates);
                    Task::batch([show, check])
                }
                TrayCommand::Exit => iced::exit(),
            },
            Message::PollThemeSync => {
                if let Some(upd) = self.theme_sync.poll(&self.paths.theme_sync_path) {
                    let mut settings_changed = false;
                    let mut theme_changed = false;
                    if self.settings.sync_theme_with_overlay != upd.sync_enabled {
                        self.settings.sync_theme_with_overlay = upd.sync_enabled;
                        settings_changed = true;
                    }
                    if upd.sync_enabled && !upd.theme.is_empty() {
                        let next_theme = theme::find_preset(&upd.theme).id.to_string();
                        if next_theme != self.settings.theme || !self.settings.accent_color.is_empty() {
                            self.begin_theme_transition();
                            self.settings.accent_color.clear();
                            self.settings.theme = next_theme;
                            self.refresh_ambient_bg();
                            settings_changed = true;
                            theme_changed = true;
                        }
                    }
                    if settings_changed {
                        self.settings.save(&self.paths.settings_path);
                    }
                    if upd.sync_enabled && (theme_changed || settings_changed) {
                        self.propagate_overlay_theme_to_games();
                    }
                }
                Task::none()
            }
            Message::RescanGames => {
                if self.scanning {
                    return Task::none();
                }
                self.spawn_rescan()
            }
            Message::GamesScanned(games) => {
                self.scanning = false;
                let mut online_missing = Vec::new();
                for g in &games {
                    if let Some(ref p) = g.cover_path {
                        if !self.cover_handles.contains_key(&g.id) {
                            let cover_h = theme::load_rounded_cover_handle(p, 340, 510, 22.0, false)
                                .unwrap_or_else(|| iced_image::Handle::from_path(p));
                            let thumb_h = theme::load_rounded_cover_handle(p, 160, 230, 18.0, true)
                                .unwrap_or_else(|| iced_image::Handle::from_path(p));
                            self.cover_handles.insert(g.id.clone(), cover_h);
                            self.thumb_handles.insert(g.id.clone(), thumb_h);
                        }
                    } else {
                        online_missing.push((g.id.clone(), g.name.clone(), g.steam_app_id.clone()));
                    }
                    if let Some(ref hp) = g.hero_path {
                        if !self.hero_handles.contains_key(&g.id) {
                            if let Some(hero_h) = theme::load_rounded_cover_handle(hp, 420, 136, 14.0, true) {
                                self.hero_handles.insert(g.id.clone(), hero_h);
                            }
                        }
                    }
                }
                self.games = games;

                // Refresh open drawer configs if a game is currently open
                if let Some(ref sel_id) = self.selected_game_id {
                    if let Some(g) = self.games.iter().find(|x| &x.id == sel_id) {
                        self.drawer_dfg_target_text = g.fg_config.dfg_target.to_string();
                        self.drawer_manual_hz_text = g.fg_config.manual_hz.to_string();
                        self.drawer_target_base_fps_text = g.fg_config.target_base_fps.to_string();
                        self.drawer_fg_edit = Some(g.fg_config.clone());
                        self.drawer_sr_edit = Some(g.sr_config.clone());
                        self.drawer_fg_dirty = false;
                        self.drawer_sr_dirty = false;
                    }
                }

                if self.settings.sync_theme_with_overlay {
                    self.propagate_overlay_theme_to_games();
                }

                let mut batch: Vec<Task<Message>> = Vec::new();
                if self.pending_cache_refresh {
                    self.pending_cache_refresh = false;
                    batch.push(self.update(Message::RefreshCacheInfo));
                }

                // Fetch missing covers asynchronously in background
                if !online_missing.is_empty() {
                    let covers_dir = self.paths.covers_dir.clone();
                    for (id, name, app_id) in online_missing.into_iter().take(16) {
                        let cdir = covers_dir.clone();
                        batch.push(Task::perform(
                            async move {
                                let client = updater::build_http_client();
                                let res = scanner::fetch_online_cover_if_missing(
                                    &client, &id, &name, &app_id, &cdir,
                                )
                                .await;
                                match res {
                                    Some((c, h)) => (id, c, h),
                                    None => (id, None, None),
                                }
                            },
                            |(id, maybe_cover, maybe_hero)| {
                                if maybe_cover.is_some() || maybe_hero.is_some() {
                                    Message::CoverResolved(id, maybe_cover, maybe_hero)
                                } else {
                                    Message::NoOp
                                }
                            },
                        ));
                    }
                }

                if batch.is_empty() {
                    Task::none()
                } else {
                    Task::batch(batch)
                }
            }
            Message::CoverResolved(game_id, cover_path, hero_path) => {
                if let Some(path) = cover_path {
                    let cover_h = theme::load_rounded_cover_handle(&path, 340, 510, 22.0, false)
                        .unwrap_or_else(|| iced_image::Handle::from_path(&path));
                    let thumb_h = theme::load_rounded_cover_handle(&path, 160, 230, 18.0, true)
                        .unwrap_or_else(|| iced_image::Handle::from_path(&path));
                    self.cover_handles.insert(game_id.clone(), cover_h);
                    self.thumb_handles.insert(game_id.clone(), thumb_h);
                    if let Some(g) = self.games.iter_mut().find(|x| x.id == game_id) {
                        g.cover_path = Some(path);
                    }
                }
                if let Some(hp) = hero_path {
                    if let Some(hero_h) = theme::load_rounded_cover_handle(&hp, 420, 136, 14.0, true) {
                        self.hero_handles.insert(game_id.clone(), hero_h);
                    }
                    if let Some(g) = self.games.iter_mut().find(|x| x.id == game_id) {
                        g.hero_path = Some(hp);
                    }
                }
                Task::none()
            }
            Message::CheckUpdates => {
                self.checking_updates = true;
                let pkg_dir = self.paths.packages_dir.clone();
                let include_pre = self.settings.include_prereleases;
                Task::perform(
                    async move {
                        let client = updater::build_http_client();
                        let (fg, sr, ln) = tokio::join!(
                            updater::fetch_latest_release(&client, "fg", FG_REPO, &pkg_dir, include_pre),
                            updater::fetch_latest_release(&client, "sr", SR_REPO, &pkg_dir, include_pre),
                            updater::fetch_latest_release(&client, "launcher", LAUNCHER_REPO, &pkg_dir, include_pre),
                        );
                        (fg, sr, ln)
                    },
                    |(fg, sr, ln)| Message::ReleasesFetched(Box::new((fg, sr, ln))),
                )
            }
            Message::ReleasesFetched(boxed) => {
                let (fg, sr, ln) = *boxed;
                self.checking_updates = false;
                self.rel_fg = fg;
                self.rel_sr = sr;
                self.rel_launcher = ln;
                Task::none()
            }
            Message::DownloadComponentPackage(comp) => {
                if self.activity.running {
                    return Task::none();
                }
                let mut ri = if comp == "fg" {
                    self.rel_fg.clone()
                } else {
                    self.rel_sr.clone()
                };
                let pkg_dir = self.paths.packages_dir.clone();
                let include_pre = self.settings.include_prereleases;
                let tx = self.job_tx.clone();
                let title = format!("Downloading NoExcuse-{} {}", comp.to_uppercase(), ri.latest_tag);
                let _ = tx.send(JobUpdate::Started { title });
                tokio::spawn(async move {
                    let client = updater::build_http_client();
                    if ri.zip_url.is_empty() {
                        let repo = if comp == "fg" { FG_REPO } else { SR_REPO };
                        ri = updater::fetch_latest_release(&client, &comp, repo, &pkg_dir, include_pre).await;
                    }
                    match updater::download_and_verify_package(&client, &mut ri, &pkg_dir, &tx, 0.0, 100.0).await {
                        Ok(_) => {
                            let _ = tx.send(JobUpdate::Finished {
                                ok: true,
                                summary: format!("NoExcuse-{} {} ready", comp.to_uppercase(), ri.latest_tag),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(JobUpdate::Log(format!("[ERROR] {e}")));
                            let _ = tx.send(JobUpdate::Finished {
                                ok: false,
                                summary: format!("Download failed: {e}"),
                            });
                        }
                    }
                });
                Task::none()
            }
            Message::RunUpdateAll => {
                if self.activity.running {
                    return Task::none();
                }
                let games = self.games.clone();
                let settings = self.settings.clone();
                let pkg_dir = self.paths.packages_dir.clone();
                let mut rel_fg = self.rel_fg.clone();
                let mut rel_sr = self.rel_sr.clone();
                let is_rdna4 = self.gpu_info.is_rdna4;
                let tx = self.job_tx.clone();

                let _ = tx.send(JobUpdate::Started {
                    title: "Update All: Checking latest releases...".into(),
                });

                tokio::spawn(async move {
                    let client = updater::build_http_client();
                    let _ = tx.send(JobUpdate::Log("Checking latest FG & SR releases on GitHub...".into()));
                    let include_pre = settings.include_prereleases;
                    let (fg_latest, sr_latest) = tokio::join!(
                        updater::fetch_latest_release(&client, "fg", FG_REPO, &pkg_dir, include_pre),
                        updater::fetch_latest_release(&client, "sr", SR_REPO, &pkg_dir, include_pre),
                    );
                    if !fg_latest.latest_tag.is_empty() {
                        rel_fg = fg_latest;
                    }
                    if !sr_latest.latest_tag.is_empty() {
                        rel_sr = sr_latest;
                    }

                    // Determine which installed games need updates: (game, std_fg, std_sr, opti_fg, opti_sr)
                    let mut targets: Vec<(GameEntry, bool, bool, bool, bool)> = Vec::new();
                    let mut skipped_ac = Vec::new();
                    let mut need_fg_pkg = false;
                    let mut need_sr_pkg = false;

                    for g in games {
                        if settings.game_override_bool(&g.id, "hidden") {
                            continue;
                        }
                        let fg_out = g.fg_installed
                            && !rel_fg.latest_tag.is_empty()
                            && !g.fg_version.is_empty()
                            && compare_semver(&rel_fg.latest_tag, &g.fg_version) > 0;
                        let sr_out = g.sr_installed
                            && !rel_sr.latest_tag.is_empty()
                            && !g.sr_version.is_empty()
                            && compare_semver(&rel_sr.latest_tag, &g.sr_version) > 0;
                        let opti_fg_out = g.opti_fg_installed
                            && !rel_fg.latest_tag.is_empty()
                            && !g.opti_fg_version.is_empty()
                            && compare_semver(&rel_fg.latest_tag, &g.opti_fg_version) > 0;
                        let opti_sr_out = g.opti_sr_installed
                            && !rel_sr.latest_tag.is_empty()
                            && !g.opti_sr_version.is_empty()
                            && compare_semver(&rel_sr.latest_tag, &g.opti_sr_version) > 0;
                        if !fg_out && !sr_out && !opti_fg_out && !opti_sr_out {
                            continue;
                        }
                        if g.anti_cheat_detected && !settings.game_override_bool(&g.id, "antiCheatConfirmed") {
                            skipped_ac.push(g.name.clone());
                            continue;
                        }
                        if fg_out || opti_fg_out {
                            need_fg_pkg = true;
                        }
                        if sr_out || opti_sr_out {
                            need_sr_pkg = true;
                        }
                        targets.push((g, fg_out, sr_out, opti_fg_out, opti_sr_out));
                    }

                    if !skipped_ac.is_empty() {
                        let _ = tx.send(JobUpdate::Log(format!(
                            "[WARN] Skipped {} Anti-Cheat game(s) pending confirmation: {}",
                            skipped_ac.len(),
                            skipped_ac.join(", ")
                        )));
                    }

                    if targets.is_empty() {
                        // Still download missing packages if user clicked Update All when cache wasn't downloaded yet
                        let mut dl_any = false;
                        let mut dl_errors: Vec<String> = Vec::new();
                        if !rel_fg.is_cached && !rel_fg.zip_url.is_empty() {
                            dl_any = true;
                            let _ = tx.send(JobUpdate::Progress {
                                progress: 15.0,
                                title: Some(format!("Downloading NoExcuse-FG {}...", rel_fg.latest_tag)),
                            });
                            if let Err(e) = updater::download_and_verify_package(&client, &mut rel_fg, &pkg_dir, &tx, 10.0, 40.0).await {
                                let _ = tx.send(JobUpdate::Log(format!("[ERROR] FG package download failed: {e}")));
                                dl_errors.push(format!("FG: {e}"));
                            }
                        }
                        if !rel_sr.is_cached && !rel_sr.zip_url.is_empty() {
                            dl_any = true;
                            let _ = tx.send(JobUpdate::Progress {
                                progress: 55.0,
                                title: Some(format!("Downloading NoExcuse-SR {}...", rel_sr.latest_tag)),
                            });
                            if let Err(e) = updater::download_and_verify_package(&client, &mut rel_sr, &pkg_dir, &tx, 50.0, 45.0).await {
                                let _ = tx.send(JobUpdate::Log(format!("[ERROR] SR package download failed: {e}")));
                                dl_errors.push(format!("SR: {e}"));
                            }
                        }
                        if !dl_errors.is_empty() {
                            let _ = tx.send(JobUpdate::Finished {
                                ok: false,
                                summary: format!("Package download failed: {}", dl_errors.join("; ")),
                            });
                        } else if !skipped_ac.is_empty() {
                            let _ = tx.send(JobUpdate::Finished {
                                ok: true,
                                summary: format!(
                                    "Skipped {} Anti-Cheat game(s) awaiting confirmation: {}",
                                    skipped_ac.len(),
                                    skipped_ac.join(", ")
                                ),
                            });
                        } else {
                            let _ = tx.send(JobUpdate::Finished {
                                ok: true,
                                summary: if dl_any {
                                    "Packages downloaded — all installed games are up to date!".into()
                                } else {
                                    "All installed games are already up to date.".into()
                                },
                            });
                        }
                        return;
                    }

                    // Ensure required packages are downloaded & verified
                    if need_fg_pkg && !rel_fg.is_cached {
                        let _ = tx.send(JobUpdate::Progress {
                            progress: 10.0,
                            title: Some(format!("Downloading NoExcuse-FG {}...", rel_fg.latest_tag)),
                        });
                        if let Err(e) = updater::download_and_verify_package(&client, &mut rel_fg, &pkg_dir, &tx, 5.0, 20.0).await {
                            let _ = tx.send(JobUpdate::Log(format!("[ERROR] FG package download failed: {e}")));
                            let _ = tx.send(JobUpdate::Finished { ok: false, summary: e });
                            return;
                        }
                    }
                    if need_sr_pkg && !rel_sr.is_cached {
                        let _ = tx.send(JobUpdate::Progress {
                            progress: 30.0,
                            title: Some(format!("Downloading NoExcuse-SR {}...", rel_sr.latest_tag)),
                        });
                        if let Err(e) = updater::download_and_verify_package(&client, &mut rel_sr, &pkg_dir, &tx, 25.0, 20.0).await {
                            let _ = tx.send(JobUpdate::Log(format!("[ERROR] SR package download failed: {e}")));
                            let _ = tx.send(JobUpdate::Finished { ok: false, summary: e });
                            return;
                        }
                    }

                    let total_steps = targets.len() as f32;
                    let mut ok_count = 0usize;
                    let mut fail_count = 0usize;

                    for (idx, (g, do_fg, do_sr, do_opti_fg, do_opti_sr)) in targets.into_iter().enumerate() {
                        let pct = 45.0 + (idx as f32 / total_steps) * 50.0;
                        let _ = tx.send(JobUpdate::Progress {
                            progress: pct,
                            title: Some(format!("Updating {} ({}/{})", g.name, idx + 1, total_steps as usize)),
                        });
                        let target_dir = PathBuf::from(&g.dll_dir);
                        let mut game_ok = true;

                        if do_fg {
                            match rel_fg.cached_path {
                                Some(ref pdir) => {
                                    let _ = tx.send(JobUpdate::Log(format!("--- Updating NoExcuse-FG in {} ---", g.name)));
                                    let use_legacy = g.fg_is_monolithic && g.fg_proxy_dll.is_empty();
                                    if let Err(e) = updater::run_install_script(pdir, &target_dir, false, use_legacy, &tx).await {
                                        let _ = tx.send(JobUpdate::Log(format!("[ERROR] FG update failed: {e}")));
                                        game_ok = false;
                                    }
                                }
                                None => {
                                    let _ = tx.send(JobUpdate::Log(format!("[ERROR] NoExcuse-FG package not available in cache for {}", g.name)));
                                    game_ok = false;
                                }
                            }
                        }
                        if do_opti_fg {
                            match rel_fg.cached_path {
                                Some(ref pdir) => {
                                    let _ = tx.send(JobUpdate::Log(format!("--- Updating NoExcuse-FG (OptiScaler plugin) in {} ---", g.name)));
                                    if let Err(e) = updater::install_optiscaler_plugin(&client, pdir, &target_dir, true, is_rdna4, &tx).await {
                                        let _ = tx.send(JobUpdate::Log(format!("[ERROR] FG OptiScaler update failed: {e}")));
                                        game_ok = false;
                                    }
                                }
                                None => {
                                    let _ = tx.send(JobUpdate::Log(format!("[ERROR] NoExcuse-FG package not available in cache for {}", g.name)));
                                    game_ok = false;
                                }
                            }
                        }
                        if do_sr {
                            match rel_sr.cached_path {
                                Some(ref pdir) => {
                                    let _ = tx.send(JobUpdate::Log(format!("--- Updating NoExcuse-SR in {} ---", g.name)));
                                    if let Err(e) = updater::run_install_script(pdir, &target_dir, false, false, &tx).await {
                                        let _ = tx.send(JobUpdate::Log(format!("[ERROR] SR update failed: {e}")));
                                        game_ok = false;
                                    }
                                }
                                None => {
                                    let _ = tx.send(JobUpdate::Log(format!("[ERROR] NoExcuse-SR package not available in cache for {}", g.name)));
                                    game_ok = false;
                                }
                            }
                        }
                        if do_opti_sr {
                            match rel_sr.cached_path {
                                Some(ref pdir) => {
                                    let _ = tx.send(JobUpdate::Log(format!("--- Updating NoExcuse-SR (OptiScaler plugin) in {} ---", g.name)));
                                    if let Err(e) = updater::install_optiscaler_plugin(&client, pdir, &target_dir, false, is_rdna4, &tx).await {
                                        let _ = tx.send(JobUpdate::Log(format!("[ERROR] SR OptiScaler update failed: {e}")));
                                        game_ok = false;
                                    }
                                }
                                None => {
                                    let _ = tx.send(JobUpdate::Log(format!("[ERROR] NoExcuse-SR package not available in cache for {}", g.name)));
                                    game_ok = false;
                                }
                            }
                        }
                        if game_ok {
                            ok_count += 1;
                        } else {
                            fail_count += 1;
                        }
                    }

                    let ac_suffix = if skipped_ac.is_empty() {
                        String::new()
                    } else {
                        format!(", {} skipped (Anti-Cheat)", skipped_ac.len())
                    };
                    let _ = tx.send(JobUpdate::Finished {
                        ok: fail_count == 0,
                        summary: format!(
                            "Update All finished: {ok_count} updated, {fail_count} failed{ac_suffix}"
                        ),
                    });
                });

                Task::none()
            }
            Message::RunSelfUpdate => {
                if self.activity.running {
                    return Task::none();
                }
                let pkg_dir = self.paths.packages_dir.clone();
                let include_pre = self.settings.include_prereleases;
                let mut rel_ln = self.rel_launcher.clone();
                let tx = self.job_tx.clone();
                let _ = tx.send(JobUpdate::Started {
                    title: format!("Updating NoExcuse Launcher {}...", rel_ln.latest_tag),
                });
                tokio::spawn(async move {
                    let client = updater::build_http_client();
                    if rel_ln.setup_url.is_empty() {
                        rel_ln = updater::fetch_latest_release(
                            &client,
                            "launcher",
                            LAUNCHER_REPO,
                            &pkg_dir,
                            include_pre,
                        )
                        .await;
                    }
                    match updater::download_launcher_setup(&client, &mut rel_ln, &pkg_dir, &tx)
                        .await
                    {
                        Ok(setup_path) => {
                            let _ = tx.send(JobUpdate::Log(format!(
                                "[OK] Launching silent updater: {}",
                                setup_path.display()
                            )));
                            let _ = tx.send(JobUpdate::SelfUpdateReady(setup_path));
                        }
                        Err(e) => {
                            let _ = tx.send(JobUpdate::Log(format!("[ERROR] {e}")));
                            let _ = tx.send(JobUpdate::Finished {
                                ok: false,
                                summary: format!("Self-update failed: {e}"),
                            });
                        }
                    }
                });
                Task::none()
            }
            Message::OpenGameDrawer(id) => {
                if let Some(g) = self.games.iter_mut().find(|x| x.id == id) {
                    let fg_installed = g.fg_installed || g.opti_fg_installed;
                    let sr_installed = g.sr_installed || g.opti_sr_installed;
                    // Default to OptiScaler Plugin mode whenever OptiScaler v10+ is detected and
                    // Standalone FG/SR isn't already installed — prevents accidental double-proxy
                    // (Zero-Touch + OptiScaler) launch crashes in monolithic games like Spider-Man 2!
                    let default_opti = g.has_optiscaler
                        && (g.layout == "optiscaler"
                            || g.opti_fg_installed
                            || g.opti_sr_installed
                            || (!g.fg_installed && !g.sr_installed));
                    let (live_fg, live_sr) = ini_editor::load_game_configs_for_mode(
                        &PathBuf::from(&g.dll_dir),
                        default_opti,
                    );
                    g.fg_config = live_fg.clone();
                    g.sr_config = live_sr.clone();

                    self.selected_game_id = Some(id.clone());
                    self.drawer_open = true;
                    self.drawer_want_fg = fg_installed || !sr_installed;
                    self.drawer_want_sr = sr_installed || !fg_installed;
                    self.drawer_optiscaler_mode = default_opti;
                    self.drawer_legacy_monolithic =
                        g.fg_installed && g.fg_is_monolithic && g.fg_proxy_dll.is_empty();
                    self.drawer_dfg_target_text = live_fg.dfg_target.to_string();
                    self.drawer_manual_hz_text = live_fg.manual_hz.to_string();
                    self.drawer_target_base_fps_text = live_fg.target_base_fps.to_string();
                    self.drawer_fg_edit = Some(live_fg);
                    self.drawer_sr_edit = Some(live_sr);
                    self.drawer_fg_dirty = false;
                    self.drawer_sr_dirty = false;
                    self.drawer_saving = false;
                    self.drawer_name_edit = self
                        .settings
                        .game_override_str(&id, "customName")
                        .unwrap_or_default();
                    self.drawer_args_edit = self
                        .settings
                        .game_override_str(&id, "launchArgs")
                        .unwrap_or_default();
                    self.drawer_show_customize = false;
                    self.drawer_status_msg = None;
                    if self.settings.reduce_motion {
                        self.drawer_anim = 1.0;
                    } else {
                        self.last_frame = Some(Instant::now());
                    }
                }
                Task::none()
            }
            Message::CloseGameDrawer => {
                self.drawer_open = false;
                if self.settings.reduce_motion {
                    self.drawer_anim = 0.0;
                    self.selected_game_id = None;
                } else {
                    self.last_frame = Some(Instant::now());
                }
                Task::none()
            }
            Message::LaunchGame(id) => {
                if let Some(g) = self.games.iter().find(|x| x.id == id) {
                    let custom_exe = self.settings.game_override_str(&id, "customExe");
                    let custom_args = self.settings.game_override_str(&id, "launchArgs");

                    // For Steam games with no custom .exe/args override, launch via steam://rungameid/
                    // so Steamworks / PlayStation PC SDK titles (e.g. Spider-Man 2) initialize properly.
                    let try_steam_uri = custom_exe.as_deref().unwrap_or("").is_empty()
                        && custom_args.as_deref().unwrap_or("").is_empty()
                        && g.source.eq_ignore_ascii_case("Steam")
                        && !g.steam_app_id.is_empty()
                        && g.steam_app_id.chars().all(|c| c.is_ascii_digit());

                    if try_steam_uri {
                        let uri = format!("steam://rungameid/{}", g.steam_app_id);
                        if open_uri_shell(&uri) {
                            self.drawer_status_msg = None;
                            return Task::none();
                        }
                    }

                    let exe_str = custom_exe
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&g.exe_path);
                    if exe_str.is_empty() {
                        self.drawer_status_msg =
                            Some((false, "No executable configured for this game.".into()));
                    } else {
                        let exe = PathBuf::from(exe_str);
                        if scanner::is_excluded_path(&exe) {
                            self.drawer_status_msg =
                                Some((false, "Access to this path is restricted.".into()));
                        } else {
                            let mut cmd = std::process::Command::new(&exe);
                            if let Some(parent) = exe.parent() {
                                cmd.current_dir(parent);
                            }
                            if let Some(args_str) = custom_args {
                                for arg in split_launch_args(&args_str) {
                                    cmd.arg(arg);
                                }
                            }
                            match cmd.spawn() {
                                Ok(_) => {
                                    self.drawer_status_msg = None;
                                }
                                Err(e) => {
                                    let msg = format!("Failed to launch {}: {e}", exe.display());
                                    crate::config::append_log(
                                        &self.paths.log_path,
                                        &format!("[ERROR] {msg}"),
                                    );
                                    self.drawer_status_msg = Some((false, msg));
                                }
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::OpenGameFolder(id) => {
                if let Some(g) = self.games.iter().find(|x| x.id == id) {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(&g.dll_dir)
                        .spawn();
                }
                Task::none()
            }
            Message::ToggleGameFavorite(id) => {
                let cur = self.settings.game_override_bool(&id, "favorite");
                self.settings.set_game_override_bool(&id, "favorite", !cur);
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::ToggleGameHidden(id) => {
                let cur = self.settings.game_override_bool(&id, "hidden");
                self.settings.set_game_override_bool(&id, "hidden", !cur);
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::ToggleAntiCheatConfirm(id, val) => {
                self.settings
                    .set_game_override_bool(&id, "antiCheatConfirmed", val);
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::DrawerToggleWantFg(v) => {
                self.drawer_want_fg = v;
                Task::none()
            }
            Message::DrawerToggleWantSr(v) => {
                self.drawer_want_sr = v;
                Task::none()
            }
            Message::DrawerSetOptiScalerMode(v) => {
                self.drawer_optiscaler_mode = v;
                if let Some(ref sel_id) = self.selected_game_id {
                    if let Some(g) = self.games.iter().find(|x| &x.id == sel_id) {
                        let (live_fg, live_sr) = ini_editor::load_game_configs_for_mode(
                            &PathBuf::from(&g.dll_dir),
                            v && g.has_optiscaler,
                        );
                        if !self.drawer_fg_dirty {
                            self.drawer_dfg_target_text = live_fg.dfg_target.to_string();
                            self.drawer_manual_hz_text = live_fg.manual_hz.to_string();
                            self.drawer_target_base_fps_text = live_fg.target_base_fps.to_string();
                            self.drawer_fg_edit = Some(live_fg);
                        }
                        if !self.drawer_sr_dirty {
                            self.drawer_sr_edit = Some(live_sr);
                        }
                    }
                }
                Task::none()
            }
            Message::DrawerSetLegacyMonolithic(v) => {
                self.drawer_legacy_monolithic = v;
                Task::none()
            }
            Message::DrawerToggleAdvanced => {
                self.drawer_show_advanced = !self.drawer_show_advanced;
                Task::none()
            }
            Message::DrawerToggleCustomize => {
                self.drawer_show_customize = !self.drawer_show_customize;
                Task::none()
            }
            Message::DrawerNameChanged(v) => {
                self.drawer_name_edit = v;
                self.drawer_status_msg = None;
                Task::none()
            }
            Message::DrawerArgsChanged(v) => {
                self.drawer_args_edit = v;
                self.drawer_status_msg = None;
                Task::none()
            }
            Message::SaveDrawerCustomization(id) => {
                let s = i18n::t(self.settings.language);
                self.settings
                    .set_game_override_str(&id, "customName", &self.drawer_name_edit);
                self.settings
                    .set_game_override_str(&id, "launchArgs", &self.drawer_args_edit);
                self.settings.save(&self.paths.settings_path);
                self.drawer_status_msg = Some((true, s.drawer_settings_saved.to_string()));
                Task::none()
            }
            Message::PickGameCover(id) => Task::perform(
                async move {
                    let picked = tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                            .pick_file()
                    })
                    .await
                    .ok()
                    .flatten();
                    (id, false, picked)
                },
                |(id, is_hero, path)| Message::GameArtworkPicked(id, is_hero, path),
            ),
            Message::PickGameHero(id) => Task::perform(
                async move {
                    let picked = tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                            .pick_file()
                    })
                    .await
                    .ok()
                    .flatten();
                    (id, true, picked)
                },
                |(id, is_hero, path)| Message::GameArtworkPicked(id, is_hero, path),
            ),
            Message::GameArtworkPicked(id, is_hero, Some(src)) => {
                match diagnostics::install_custom_artwork(&self.paths.covers_dir, &id, &src, is_hero)
                {
                    Ok(dst) => {
                        if is_hero {
                            if let Some(hero_h) =
                                theme::load_rounded_cover_handle(&dst, 420, 136, 14.0, true)
                            {
                                self.hero_handles.insert(id.clone(), hero_h);
                            }
                            if let Some(g) = self.games.iter_mut().find(|x| x.id == id) {
                                g.hero_path = Some(dst);
                            }
                        } else {
                            let cover_h =
                                theme::load_rounded_cover_handle(&dst, 340, 510, 22.0, false)
                                    .unwrap_or_else(|| iced_image::Handle::from_path(&dst));
                            let thumb_h =
                                theme::load_rounded_cover_handle(&dst, 160, 230, 18.0, true)
                                    .unwrap_or_else(|| iced_image::Handle::from_path(&dst));
                            self.cover_handles.insert(id.clone(), cover_h);
                            self.thumb_handles.insert(id.clone(), thumb_h);
                            if let Some(g) = self.games.iter_mut().find(|x| x.id == id) {
                                g.cover_path = Some(dst);
                            }
                        }
                        self.drawer_status_msg = Some((
                            true,
                            i18n::t(self.settings.language)
                                .drawer_settings_saved
                                .to_string(),
                        ));
                    }
                    Err(e) => {
                        self.drawer_status_msg = Some((false, e));
                    }
                }
                Task::none()
            }
            Message::GameArtworkPicked(_, _, None) => Task::none(),
            Message::ResetGameArt(id) => {
                diagnostics::reset_custom_artwork(&self.paths.covers_dir, &id);
                self.cover_handles.remove(&id);
                self.thumb_handles.remove(&id);
                self.hero_handles.remove(&id);
                self.spawn_rescan()
            }
            Message::PickGameCustomExe(id) => {
                let init_dir = self
                    .games
                    .iter()
                    .find(|x| x.id == id)
                    .map(|g| PathBuf::from(&g.dll_dir));
                Task::perform(
                    async move {
                        let picked = tokio::task::spawn_blocking(move || {
                            let mut dlg = rfd::FileDialog::new()
                                .add_filter("Executable", &["exe"]);
                            if let Some(d) = init_dir {
                                if d.is_dir() {
                                    dlg = dlg.set_directory(d);
                                }
                            }
                            dlg.pick_file()
                        })
                        .await
                        .ok()
                        .flatten();
                        (id, picked)
                    },
                    |(id, path)| Message::GameCustomExePicked(id, path),
                )
            }
            Message::GameCustomExePicked(id, Some(path)) => {
                if !scanner::is_excluded_path(&path) {
                    let norm = scanner::normalize_slashes(&path.to_string_lossy());
                    self.settings.set_game_override_str(&id, "customExe", &norm);
                    self.settings.save(&self.paths.settings_path);
                    self.drawer_status_msg = Some((
                        true,
                        i18n::t(self.settings.language)
                            .drawer_settings_saved
                            .to_string(),
                    ));
                } else {
                    self.drawer_status_msg =
                        Some((false, "Access to this path is restricted.".into()));
                }
                Task::none()
            }
            Message::GameCustomExePicked(_, None) => Task::none(),
            Message::ClearGameCustomExe(id) => {
                self.settings.set_game_override_str(&id, "customExe", "");
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::DrawerSetFgMode(mode) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    if let Some(m) = mode.strip_suffix('x').and_then(|n| n.parse::<i32>().ok()) {
                        fg.multiplier = m.clamp(2, 6);
                    }
                    fg.mode = mode;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetDfgAdaptive(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.dfg_adaptive = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetDfgAuto(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.dfg_auto = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetDfgTarget(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    let clamped = v.clamp(40, 600);
                    fg.dfg_target = clamped;
                    self.drawer_dfg_target_text = clamped.to_string();
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetDfgTargetText(raw) => {
                let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(3).collect();
                self.drawer_dfg_target_text = digits.clone();
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    if let Ok(v) = digits.parse::<i32>() {
                        fg.dfg_target = v.clamp(40, 600);
                    }
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetTargetBaseFps(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    let clamped = v.clamp(0, 360);
                    fg.target_base_fps = clamped;
                    self.drawer_target_base_fps_text = clamped.to_string();
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetTargetBaseFpsText(raw) => {
                let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(3).collect();
                self.drawer_target_base_fps_text = digits.clone();
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    if digits.is_empty() {
                        fg.target_base_fps = 0;
                    } else if let Ok(v) = digits.parse::<i32>() {
                        fg.target_base_fps = v.clamp(0, 360);
                    }
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetQueueCut(mode) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.queue_cut = ini_editor::normalize_queue_cut(&mode);
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetUpgradeFsr31(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.upgrade_fsr31 = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetSrMode(mode) => {
                if let Some(ref mut sr) = self.drawer_sr_edit {
                    sr.mode = mode;
                    self.drawer_sr_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetSrSharpness(sh) => {
                if let Some(ref mut sr) = self.drawer_sr_edit {
                    sr.sharpness = sh;
                    self.drawer_sr_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetVrrMode(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.vrr_mode = v.clamp(0, 2);
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetManualHz(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    let clamped = v.clamp(30, 600);
                    fg.manual_hz = clamped;
                    self.drawer_manual_hz_text = clamped.to_string();
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetManualHzText(raw) => {
                let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(3).collect();
                self.drawer_manual_hz_text = digits.clone();
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    if let Ok(v) = digits.parse::<i32>() {
                        fg.manual_hz = v.clamp(30, 600);
                    }
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetTelemetry(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.telemetry = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetFpsCounter(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.fps_counter = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetDepthAware(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.depth_aware = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetFgGuard(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.fg_guard = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetAntiGhost(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.anti_ghost_mfg = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetHudFix(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.hud_fix = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetDisableHudless(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.disable_hudless = v.clamp(0, 2);
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetNeuralScale(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.neural_scale = if matches!(v, 50 | 75 | 100) { v } else { 0 };
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetRdna2Int8(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.rdna2_int8 = v.clamp(0, 3);
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetHighPrioQueue(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.high_prio_present_queue = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetTearFree(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.tear_free = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetBlockInput(v) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.block_input = v;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::DrawerSetOverlayTheme(theme_id) => {
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.theme = theme_id;
                    self.drawer_fg_dirty = true;
                    self.drawer_status_msg = None;
                }
                Task::none()
            }
            Message::SaveDrawerConfigs(id) => {
                if self.drawer_saving {
                    return Task::none();
                }
                let s = i18n::t(self.settings.language);
                let Some(g) = self.games.iter().find(|x| x.id == id) else {
                    return Task::none();
                };
                let dll_dir = PathBuf::from(&g.dll_dir);
                if let Some(ref mut fg) = self.drawer_fg_edit {
                    fg.dfg_target = fg.dfg_target.clamp(40, 600);
                    fg.manual_hz = fg.manual_hz.clamp(30, 600);
                    fg.target_base_fps = fg.target_base_fps.clamp(0, 360);
                    fg.queue_cut = ini_editor::normalize_queue_cut(&fg.queue_cut);
                    self.drawer_dfg_target_text = fg.dfg_target.to_string();
                    self.drawer_manual_hz_text = fg.manual_hz.to_string();
                    self.drawer_target_base_fps_text = fg.target_base_fps.to_string();
                }
                let opti_mode = self.drawer_optiscaler_mode && g.has_optiscaler;
                let fg_to_save = if self.drawer_fg_edit.is_some()
                    && (g.fg_installed
                        || g.opti_fg_installed
                        || Path::new(&g.dll_dir).join("rdna3_mlfg.ini").is_file()
                        || self.drawer_fg_dirty)
                {
                    self.drawer_fg_edit.clone()
                } else {
                    None
                };
                let sr_to_save = if self.drawer_sr_edit.is_some()
                    && (g.sr_installed
                        || g.opti_sr_installed
                        || Path::new(&g.dll_dir).join("noexcuse_sr.ini").is_file()
                        || self.drawer_sr_dirty)
                {
                    self.drawer_sr_edit.clone()
                } else {
                    None
                };

                if fg_to_save.is_none() && sr_to_save.is_none() {
                    self.drawer_status_msg = Some((true, s.drawer_settings_saved.to_string()));
                    return Task::none();
                }

                self.drawer_saving = true;
                self.drawer_status_msg = Some((true, s.drawer_saving.to_string()));

                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            if let Some(ref fg) = fg_to_save {
                                if let Err(e) =
                                    ini_editor::save_fg_config_for_mode(&dll_dir, fg, opti_mode)
                                {
                                    return (id, fg_to_save, sr_to_save, Err(e));
                                }
                            }
                            if let Some(ref sr) = sr_to_save {
                                if let Err(e) =
                                    ini_editor::save_sr_config_for_mode(&dll_dir, sr, opti_mode)
                                {
                                    return (id, fg_to_save, sr_to_save, Err(e));
                                }
                            }
                            (id, fg_to_save, sr_to_save, Ok(()))
                        })
                        .await
                        .unwrap_or_else(|e| (String::new(), None, None, Err(format!("Task error: {e}"))))
                    },
                    |(gid, fg, sr, res)| Message::DrawerConfigsSaved(gid, fg, sr, res),
                )
            }
            Message::DrawerConfigsSaved(id, saved_fg, saved_sr, res) => {
                self.drawer_saving = false;
                let s = i18n::t(self.settings.language);
                match res {
                    Ok(()) => {
                        if let Some(g) = self.games.iter_mut().find(|x| x.id == id) {
                            if let Some(fg) = saved_fg {
                                g.fg_config = fg;
                            }
                            if let Some(sr) = saved_sr {
                                g.sr_config = sr;
                            }
                        }
                        self.drawer_fg_dirty = false;
                        self.drawer_sr_dirty = false;
                        self.drawer_status_msg = Some((true, s.drawer_settings_saved.to_string()));
                    }
                    Err(e) => {
                        self.drawer_status_msg = Some((false, e));
                    }
                }
                Task::none()
            }
            Message::InstallSelectedForGame(id) => {
                if self.activity.running {
                    return Task::none();
                }
                let Some(g) = self.games.iter().find(|x| x.id == id).cloned() else {
                    return Task::none();
                };
                let want_fg = self.drawer_want_fg;
                let want_sr = self.drawer_want_sr;
                let opti_mode = self.drawer_optiscaler_mode && g.has_optiscaler;
                let legacy_monolithic = self.drawer_legacy_monolithic;
                let is_rdna4 = self.gpu_info.is_rdna4;
                let mut rel_fg = self.rel_fg.clone();
                let mut rel_sr = self.rel_sr.clone();
                let pkg_dir = self.paths.packages_dir.clone();
                let tx = self.job_tx.clone();

                let _ = tx.send(JobUpdate::Started {
                    title: if opti_mode {
                        format!("Installing OptiScaler Plugins → {}...", g.name)
                    } else {
                        format!("Installing / Updating {}...", g.name)
                    },
                });

                let include_pre = self.settings.include_prereleases;
                tokio::spawn(async move {
                    let client = updater::build_http_client();
                    let target_dir = PathBuf::from(&g.dll_dir);

                    // Prevent double-proxy / hook crashes when switching a game with existing Standalone
                    // NoExcuse proxies over to OptiScaler Plugin mode!
                    if opti_mode && (g.fg_installed || g.sr_installed) {
                        let _ = tx.send(JobUpdate::Log(
                            "[INFO] Removing conflicting Standalone NoExcuse files before OptiScaler plugin install..."
                                .into(),
                        ));
                        if let Err(e) = updater::uninstall_standalone_direct(
                            &target_dir,
                            g.fg_installed,
                            g.sr_installed,
                            &tx,
                        )
                        .await
                        {
                            let _ = tx.send(JobUpdate::Log(format!("[WARN] Conflict cleanup warning: {e}")));
                        }
                    }

                    // If both FG + SR OptiScaler plugins are being installed and either core is missing,
                    // download AMD FidelityFX SDK v2.4.0 once to extract both cores in a single pass.
                    if opti_mode && want_fg && want_sr {
                        if let Err(e) = updater::ensure_official_sdk_cores(&client, true, true, &tx).await {
                            let _ = tx.send(JobUpdate::Log(format!("[ERROR] {e}")));
                            let _ = tx.send(JobUpdate::Finished { ok: false, summary: e });
                            return;
                        }
                    }

                    if want_fg {
                        if !rel_fg.is_cached {
                            rel_fg = updater::fetch_latest_release(&client, "fg", FG_REPO, &pkg_dir, include_pre).await;
                            if !rel_fg.is_cached {
                                if let Err(e) = updater::download_and_verify_package(&client, &mut rel_fg, &pkg_dir, &tx, 5.0, 30.0).await {
                                    let _ = tx.send(JobUpdate::Log(format!("[ERROR] {e}")));
                                    let _ = tx.send(JobUpdate::Finished { ok: false, summary: e });
                                    return;
                                }
                            }
                        }
                        match rel_fg.cached_path {
                            Some(ref pdir) => {
                                let _ = tx.send(JobUpdate::Progress {
                                    progress: 42.0,
                                    title: Some(if opti_mode {
                                        format!("Installing NoExcuse-FG (OptiScaler) → {}", g.name)
                                    } else {
                                        format!("Installing NoExcuse-FG → {}", g.name)
                                    }),
                                });
                                let res = if opti_mode {
                                    updater::install_optiscaler_plugin(&client, pdir, &target_dir, true, is_rdna4, &tx).await
                                } else {
                                    updater::run_install_script(pdir, &target_dir, false, legacy_monolithic, &tx).await
                                };
                                if let Err(e) = res {
                                    let _ = tx.send(JobUpdate::Log(format!("[ERROR] {e}")));
                                    let _ = tx.send(JobUpdate::Finished { ok: false, summary: e });
                                    return;
                                }
                            }
                            None => {
                                let msg = "NoExcuse-FG package not available in cache".to_string();
                                let _ = tx.send(JobUpdate::Log(format!("[ERROR] {msg}")));
                                let _ = tx.send(JobUpdate::Finished { ok: false, summary: msg });
                                return;
                            }
                        }
                    }

                    if want_sr {
                        if !rel_sr.is_cached {
                            rel_sr = updater::fetch_latest_release(&client, "sr", SR_REPO, &pkg_dir, include_pre).await;
                            if !rel_sr.is_cached {
                                if let Err(e) = updater::download_and_verify_package(&client, &mut rel_sr, &pkg_dir, &tx, 50.0, 25.0).await {
                                    let _ = tx.send(JobUpdate::Log(format!("[ERROR] {e}")));
                                    let _ = tx.send(JobUpdate::Finished { ok: false, summary: e });
                                    return;
                                }
                            }
                        }
                        match rel_sr.cached_path {
                            Some(ref pdir) => {
                                let _ = tx.send(JobUpdate::Progress {
                                    progress: 80.0,
                                    title: Some(if opti_mode {
                                        format!("Installing NoExcuse-SR (OptiScaler) → {}", g.name)
                                    } else {
                                        format!("Installing NoExcuse-SR → {}", g.name)
                                    }),
                                });
                                let res = if opti_mode {
                                    updater::install_optiscaler_plugin(&client, pdir, &target_dir, false, is_rdna4, &tx).await
                                } else {
                                    updater::run_install_script(pdir, &target_dir, false, false, &tx).await
                                };
                                if let Err(e) = res {
                                    let _ = tx.send(JobUpdate::Log(format!("[ERROR] {e}")));
                                    let _ = tx.send(JobUpdate::Finished { ok: false, summary: e });
                                    return;
                                }
                            }
                            None => {
                                let msg = "NoExcuse-SR package not available in cache".to_string();
                                let _ = tx.send(JobUpdate::Log(format!("[ERROR] {msg}")));
                                let _ = tx.send(JobUpdate::Finished { ok: false, summary: msg });
                                return;
                            }
                        }
                    }

                    let _ = tx.send(JobUpdate::Finished {
                        ok: true,
                        summary: if opti_mode {
                            format!(
                                "OptiScaler plugins installed in {}! In OptiScaler menu: pick NoExcuse-FG (FSR FG Provider + Frame Gen ON) / NoExcuse-SR.",
                                g.name
                            )
                        } else {
                            format!("{} updated cleanly!", g.name)
                        },
                    });
                });

                Task::none()
            }
            Message::UninstallSelectedForGame(id) => {
                if self.activity.running {
                    return Task::none();
                }
                let Some(g) = self.games.iter().find(|x| x.id == id).cloned() else {
                    return Task::none();
                };
                let opti_mode = self.drawer_optiscaler_mode && g.has_optiscaler;
                let want_fg = self.drawer_want_fg && if opti_mode { g.opti_fg_installed } else { g.fg_installed };
                let want_sr = self.drawer_want_sr && if opti_mode { g.opti_sr_installed } else { g.sr_installed };
                if !want_fg && !want_sr {
                    return Task::none();
                }
                let rel_fg = self.rel_fg.clone();
                let rel_sr = self.rel_sr.clone();
                let tx = self.job_tx.clone();

                let _ = tx.send(JobUpdate::Started {
                    title: if opti_mode {
                        format!("Removing OptiScaler Plugins from {}...", g.name)
                    } else {
                        format!("Uninstalling from {}...", g.name)
                    },
                });

                tokio::spawn(async move {
                    let target_dir = PathBuf::from(&g.dll_dir);
                    let mut errors: Vec<String> = Vec::new();

                    if opti_mode {
                        if want_fg {
                            let _ = tx.send(JobUpdate::Progress {
                                progress: 45.0,
                                title: Some(format!("Removing NoExcuse-FG (OptiScaler) from {}...", g.name)),
                            });
                            if let Err(e) = updater::uninstall_optiscaler_plugin(&target_dir, true, &tx).await {
                                let _ = tx.send(JobUpdate::Log(format!("[ERROR] FG OptiScaler uninstall failed: {e}")));
                                errors.push(format!("FG OptiScaler uninstall: {e}"));
                            }
                        }
                        if want_sr {
                            let _ = tx.send(JobUpdate::Progress {
                                progress: 80.0,
                                title: Some(format!("Removing NoExcuse-SR (OptiScaler) from {}...", g.name)),
                            });
                            if let Err(e) = updater::uninstall_optiscaler_plugin(&target_dir, false, &tx).await {
                                let _ = tx.send(JobUpdate::Log(format!("[ERROR] SR OptiScaler uninstall failed: {e}")));
                                errors.push(format!("SR OptiScaler uninstall: {e}"));
                            }
                        }
                    } else {
                        if want_fg {
                            let _ = tx.send(JobUpdate::Progress {
                                progress: 45.0,
                                title: Some(format!("Uninstalling NoExcuse-FG from {}...", g.name)),
                            });
                            let res = if let Some(ref pdir) = rel_fg.cached_path {
                                updater::run_install_script(pdir, &target_dir, true, false, &tx).await
                            } else {
                                let _ = tx.send(JobUpdate::Log(
                                    "[INFO] Using offline direct uninstall for NoExcuse-FG...".into(),
                                ));
                                updater::uninstall_standalone_direct(&target_dir, true, false, &tx).await
                            };
                            if let Err(e) = res {
                                let _ = tx.send(JobUpdate::Log(format!("[ERROR] FG uninstall failed: {e}")));
                                errors.push(format!("FG uninstall: {e}"));
                            }
                        }
                        if want_sr {
                            let _ = tx.send(JobUpdate::Progress {
                                progress: 80.0,
                                title: Some(format!("Uninstalling NoExcuse-SR from {}...", g.name)),
                            });
                            let res = if let Some(ref pdir) = rel_sr.cached_path {
                                updater::run_install_script(pdir, &target_dir, true, false, &tx).await
                            } else {
                                let _ = tx.send(JobUpdate::Log(
                                    "[INFO] Using offline direct uninstall for NoExcuse-SR...".into(),
                                ));
                                updater::uninstall_standalone_direct(&target_dir, false, true, &tx).await
                            };
                            if let Err(e) = res {
                                let _ = tx.send(JobUpdate::Log(format!("[ERROR] SR uninstall failed: {e}")));
                                errors.push(format!("SR uninstall: {e}"));
                            }
                        }
                    }

                    if errors.is_empty() {
                        let _ = tx.send(JobUpdate::Finished {
                            ok: true,
                            summary: if opti_mode {
                                format!("Removed OptiScaler plugins from {}", g.name)
                            } else {
                                format!("Restored original files in {}", g.name)
                            },
                        });
                    } else {
                        let _ = tx.send(JobUpdate::Finished {
                            ok: false,
                            summary: format!("Uninstall failed for {}: {}", g.name, errors.join("; ")),
                        });
                    }
                });

                Task::none()
            }
            Message::PickCustomFolder => Task::perform(
                async move {
                    tokio::task::spawn_blocking(|| rfd::FileDialog::new().pick_folder())
                        .await
                        .ok()
                        .flatten()
                },
                Message::CustomFolderPicked,
            ),
            Message::CustomFolderPicked(Some(path)) => {
                if !scanner::is_excluded_path(&path) {
                    let s = scanner::normalize_slashes(&path.to_string_lossy());
                    if !self
                        .settings
                        .custom_folders
                        .iter()
                        .any(|x| x.eq_ignore_ascii_case(&s))
                    {
                        self.settings.custom_folders.push(s);
                        self.settings.save(&self.paths.settings_path);
                        return self.spawn_rescan();
                    }
                }
                Task::none()
            }
            Message::CustomFolderPicked(None) => Task::none(),
            Message::RemoveCustomFolder(path) => {
                self.settings
                    .custom_folders
                    .retain(|x| !x.eq_ignore_ascii_case(&path));
                self.settings.save(&self.paths.settings_path);
                self.spawn_rescan()
            }
            Message::JobEvent(ev) => match ev {
                JobUpdate::Started { title } => {
                    self.activity = ActivityState {
                        active: true,
                        running: true,
                        ok: true,
                        title,
                        target_progress: 6.0,
                        display_progress: 0.0,
                        expanded: false, // Compact by default! User clicks expand button if they want logs
                        log_height_anim: 0.0,
                        logs: Vec::new(),
                    };
                    self.last_frame = Some(Instant::now());
                    Task::none()
                }
                JobUpdate::Progress { progress, title } => {
                    self.activity.target_progress = progress.clamp(0.0, 100.0);
                    if let Some(t) = title {
                        self.activity.title = t;
                    }
                    self.last_frame = Some(Instant::now());
                    Task::none()
                }
                JobUpdate::Log(line) => {
                    if self.activity.logs.len() >= 400 {
                        self.activity.logs.remove(0);
                    }
                    self.activity.logs.push(line);
                    Task::none()
                }
                JobUpdate::Finished { ok, summary } => {
                    self.activity.running = false;
                    self.activity.ok = ok;
                    self.activity.title = summary;
                    if ok {
                        self.activity.target_progress = 100.0;
                    }
                    self.last_frame = Some(Instant::now());
                    // Rescan games & refresh release cache status cleanly
                    let scan = self.spawn_rescan();
                    let check = self.update(Message::CheckUpdates);
                    Task::batch([scan, check])
                }
                JobUpdate::SelfUpdateReady(setup_path) => {
                    crate::config::append_log(
                        &self.paths.log_path,
                        &format!("Launching self-update installer: {}", setup_path.display()),
                    );
                    match updater::launch_silent_self_update(&setup_path) {
                        Ok(()) => {
                            self.activity.running = false;
                            self.activity.ok = true;
                            self.activity.title = "Restarting for update...".into();
                            iced::exit()
                        }
                        Err(e) => {
                            self.activity.running = false;
                            self.activity.ok = false;
                            self.activity.title = format!("Self-update launch failed: {e}");
                            Task::none()
                        }
                    }
                }
            },
            Message::AnimFrame(now) => {
                let dt = self
                    .last_frame
                    .map(|prev| now.saturating_duration_since(prev).as_secs_f32().min(0.05))
                    .unwrap_or(1.0 / 60.0);
                self.last_frame = Some(now);

                if self.tab_anim < 1.0 {
                    self.tab_anim = (self.tab_anim + dt / 0.18).min(1.0);
                }
                if self.theme_blend < 1.0 {
                    self.theme_blend = (self.theme_blend + dt / 0.18).min(1.0);
                    if self.theme_blend >= 0.996 {
                        self.theme_blend = 1.0;
                        self.prev_theme = None;
                    }
                    self.refresh_ambient_bg();
                }

                // Smooth linear-progress drawer timer (eased with ease_out_quart in view, ~200ms)
                let drawer_dur = 0.20;
                if self.drawer_open {
                    self.drawer_anim = (self.drawer_anim + dt / drawer_dur).min(1.0);
                } else {
                    self.drawer_anim = (self.drawer_anim - dt / drawer_dur).max(0.0);
                    if self.drawer_anim <= 0.002 {
                        self.drawer_anim = 0.0;
                        self.selected_game_id = None;
                    }
                }

                let log_target = if self.activity.expanded { 1.0 } else { 0.0 };
                let diff = log_target - self.activity.log_height_anim;
                if diff.abs() <= 0.004 {
                    self.activity.log_height_anim = log_target;
                } else {
                    let step = (dt / 0.14).min(1.0);
                    self.activity.log_height_anim +=
                        diff * (1.0 - (1.0 - step).powi(3)).max(step * 2.4).min(1.0);
                }

                let p_diff = self.activity.target_progress - self.activity.display_progress;
                if p_diff.abs() <= 0.15 {
                    self.activity.display_progress = self.activity.target_progress;
                } else {
                    self.activity.display_progress += p_diff * (dt * 11.0).min(1.0);
                }

                if !self.has_active_animation() {
                    self.last_frame = None;
                }
                Task::none()
            }
            Message::ToggleActivityLog => {
                self.activity.expanded = !self.activity.expanded;
                if self.settings.reduce_motion {
                    self.activity.log_height_anim = if self.activity.expanded { 1.0 } else { 0.0 };
                } else {
                    self.last_frame = Some(Instant::now());
                }
                Task::none()
            }
            Message::DismissActivity => {
                if !self.activity.running {
                    self.activity.active = false;
                    self.activity.expanded = false;
                    self.activity.log_height_anim = 0.0;
                }
                Task::none()
            }
            Message::StartWithWindowsToggled(enable) => {
                let ok = diagnostics::set_run_at_startup(enable);
                if ok {
                    self.settings.start_with_windows = enable;
                    self.settings.save(&self.paths.settings_path);
                    self.system_status_msg = Some((
                        true,
                        if enable {
                            "Windows startup enabled.".into()
                        } else {
                            "Windows startup disabled.".into()
                        },
                    ));
                } else {
                    self.system_status_msg =
                        Some((false, "Failed to update Windows startup registry key.".into()));
                }
                Task::none()
            }
            Message::AutoCheckUpdatesToggled(enable) => {
                self.settings.auto_check_updates = enable;
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::IncludePrereleasesToggled(enable) => {
                if self.settings.include_prereleases == enable {
                    return Task::none();
                }
                self.settings.include_prereleases = enable;
                self.settings.save(&self.paths.settings_path);
                self.update(Message::CheckUpdates)
            }
            Message::ReduceMotionToggled(enable) => {
                self.settings.reduce_motion = enable;
                self.settings.save(&self.paths.settings_path);
                Task::none()
            }
            Message::RefreshCacheInfo => {
                let paths = self.paths.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || diagnostics::compute_cache_info(&paths))
                            .await
                            .unwrap_or_default()
                    },
                    Message::CacheInfoLoaded,
                )
            }
            Message::CacheInfoLoaded(info) => {
                self.cache_info = info;
                Task::none()
            }
            Message::ClearCache(target) => {
                if self.system_busy || (matches!(target, CacheTarget::PackagesAll) && self.activity.running) {
                    return Task::none();
                }
                self.system_busy = true;
                let paths = self.paths.clone();
                Task::perform(
                    async move {
                        let res = tokio::task::spawn_blocking(move || {
                            diagnostics::clear_cache_target(&paths, target)
                        })
                        .await
                        .unwrap_or_else(|e| Err(format!("Task error: {e}")));
                        (res, target)
                    },
                    |(res, t)| Message::CacheCleared(res, t),
                )
            }
            Message::CacheCleared(res, target) => {
                self.system_busy = false;
                match res {
                    Ok(info) => {
                        self.cache_info = info;
                        self.system_status_msg = Some((true, "Cache cleaned cleanly.".into()));
                        if matches!(target, CacheTarget::PackagesAll) {
                            self.rel_fg.is_cached = false;
                            self.rel_fg.cached_path = None;
                            self.rel_sr.is_cached = false;
                            self.rel_sr.cached_path = None;
                            self.rel_launcher.is_cached = false;
                            self.rel_launcher.cached_path = None;
                        } else if matches!(target, CacheTarget::Covers) {
                            self.cover_handles.clear();
                            self.thumb_handles.clear();
                            self.hero_handles.clear();
                            self.pending_cache_refresh = true;
                            return self.spawn_rescan();
                        }
                    }
                    Err(e) => {
                        self.system_status_msg = Some((false, e));
                    }
                }
                Task::none()
            }
            Message::CreateSupportBundle(filter_gid) => {
                if self.system_busy {
                    return Task::none();
                }
                self.system_busy = true;
                let from_drawer = filter_gid.is_some();
                let paths = self.paths.clone();
                let settings = self.settings.clone();
                let gpu_info = self.gpu_info.clone();
                let games = self.games.clone();
                Task::perform(
                    async move {
                        let res = tokio::task::spawn_blocking(move || {
                            diagnostics::create_support_bundle(
                                &paths,
                                &settings,
                                &gpu_info,
                                &games,
                                filter_gid.as_deref(),
                            )
                        })
                        .await
                        .unwrap_or_else(|e| Err(format!("Task error: {e}")));
                        (from_drawer, res)
                    },
                    |(from_drawer, res)| Message::SupportBundleCreated(from_drawer, res),
                )
            }
            Message::SupportBundleCreated(from_drawer, res) => {
                self.system_busy = false;
                match res {
                    Ok((zip_path, size)) => {
                        let msg = format!(
                            "ZIP ready: {} ({})",
                            zip_path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("NoExcuse_Diag.zip"),
                            diagnostics::format_bytes(size)
                        );
                        crate::config::append_log(
                            &self.paths.log_path,
                            &format!("Created support bundle: {}", zip_path.display()),
                        );
                        if from_drawer {
                            self.drawer_status_msg = Some((true, msg));
                        } else {
                            self.system_status_msg = Some((true, msg));
                        }
                    }
                    Err(e) => {
                        if from_drawer {
                            self.drawer_status_msg = Some((false, e));
                        } else {
                            self.system_status_msg = Some((false, e));
                        }
                    }
                }
                Task::none()
            }
            Message::OpenDataFolder => {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(&self.paths.data_dir)
                    .spawn();
                Task::none()
            }
            Message::ExportProfile => Task::perform(
                async move {
                    tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .set_file_name("noexcuse_launcher_profile.json")
                            .add_filter("JSON Profile", &["json"])
                            .save_file()
                    })
                    .await
                    .ok()
                    .flatten()
                },
                Message::ProfileExportPicked,
            ),
            Message::ProfileExportPicked(Some(path)) => {
                if scanner::is_excluded_path(&path) {
                    self.system_status_msg = Some((false, "Access to this path is restricted.".into()));
                } else {
                    match self.settings.export_profile(&path) {
                        Ok(()) => {
                            self.system_status_msg = Some((
                                true,
                                format!("Profile exported: {}", path.display()),
                            ));
                        }
                        Err(e) => {
                            self.system_status_msg = Some((false, e));
                        }
                    }
                }
                Task::none()
            }
            Message::ProfileExportPicked(None) => Task::none(),
            Message::ImportProfile => Task::perform(
                async move {
                    tokio::task::spawn_blocking(|| {
                        rfd::FileDialog::new()
                            .add_filter("JSON Profile", &["json"])
                            .pick_file()
                    })
                    .await
                    .ok()
                    .flatten()
                },
                Message::ProfileImportPicked,
            ),
            Message::ProfileImportPicked(Some(path)) => {
                if scanner::is_excluded_path(&path) {
                    self.system_status_msg = Some((false, "Access to this path is restricted.".into()));
                } else {
                    let old_folders = self.settings.custom_folders.clone();
                    match self.settings.import_profile(&path) {
                        Ok(()) => {
                            let _ = diagnostics::set_run_at_startup(self.settings.start_with_windows);
                            self.settings.save(&self.paths.settings_path);
                            self.begin_theme_transition();
                            self.refresh_ambient_bg();
                            self.theme_sync.write(
                                &self.paths.theme_sync_path,
                                self.settings.sync_theme_with_overlay,
                                &self.settings.theme,
                            );
                            if self.settings.sync_theme_with_overlay {
                                self.propagate_overlay_theme_to_games();
                            }
                            self.system_status_msg = Some((
                                true,
                                format!("Profile imported: {}", path.display()),
                            ));
                            if self.settings.custom_folders != old_folders {
                                return self.spawn_rescan();
                            }
                        }
                        Err(e) => {
                            self.system_status_msg = Some((false, e));
                        }
                    }
                }
                Task::none()
            }
            Message::ProfileImportPicked(None) => Task::none(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let open_sub = window::open_events().map(Message::WindowOpened);
        let close_sub = window::close_requests().map(Message::WindowCloseRequested);
        let resize_sub = window::resize_events().map(|(id, sz)| Message::WindowResized(id, sz));
        let keys_sub = keyboard::on_key_press(|key, mods| Some(Message::KeyPressed(key, mods)));
        let theme_poll = iced::time::every(Duration::from_secs(2)).map(|_| Message::PollThemeSync);

        let rx_holder = Arc::clone(&self.tray_rx);
        let tray_sub = Subscription::run_with_id(
            "tray-events",
            iced::stream::channel(32, move |mut output| async move {
                let maybe_rx = rx_holder.lock().ok().and_then(|mut g| g.take());
                if let Some(mut rx) = maybe_rx {
                    while let Some(cmd) = rx.recv().await {
                        let _ = output.send(Message::TrayEvent(cmd)).await;
                    }
                }
                std::future::pending::<()>().await;
            }),
        );

        let job_holder = Arc::clone(&self.job_rx);
        let job_sub = Subscription::run_with_id(
            "job-events",
            iced::stream::channel(64, move |mut output| async move {
                let maybe_rx = job_holder.lock().ok().and_then(|mut g| g.take());
                if let Some(mut rx) = maybe_rx {
                    while let Some(ev) = rx.recv().await {
                        let _ = output.send(Message::JobEvent(ev)).await;
                    }
                }
                std::future::pending::<()>().await;
            }),
        );

        let mut subs = vec![
            open_sub, close_sub, resize_sub, keys_sub, theme_poll, tray_sub, job_sub,
        ];
        if self.has_active_animation() {
            subs.push(window::frames().map(Message::AnimFrame));
        }

        Subscription::batch(subs)
    }

    pub fn view<'a>(&'a self) -> Element<'a, Message> {
        let rt = self.resolved_theme();
        let s = i18n::t(self.settings.language);

        let sidebar = self.view_sidebar(rt, s);
        let topbar = self.view_library_topbar(rt, s);

        let tab_body = match self.tab {
            NavTab::Library => ui::library::view_library_body(self, rt, s),
            NavTab::Updates => ui::updates::view_updates(self, rt, s),
            NavTab::Customize => self.view_customize(rt, s),
            NavTab::Folders => ui::folders::view_folders(self, rt, s),
            NavTab::System => ui::system::view_system(self, rt, s),
        };

        let fluid_progress = ease_out_quint(self.tab_anim);
        let glide_x = (1.0 - fluid_progress) * 20.0;
        let animated_body = container(tab_body)
            .padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: glide_x,
            })
            .width(Length::Fill)
            .height(Length::Fill);

        // Persistent glass topbar across ALL tabs!
        let right_pane = column![topbar, animated_body]
            .width(Length::Fill)
            .height(Length::Fill);

        let body_row = row![sidebar, right_pane]
            .width(Length::Fill)
            .height(Length::Fill);

        let mut base_col = column![body_row].width(Length::Fill).height(Length::Fill);
        if self.activity.active {
            base_col = base_col.push(self.view_activity_bar(rt, s));
        }

        let win_btn = |icon: Element<'a, Message>, is_close: bool, msg: Message| {
            button(
                container(icon)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(46)
            .height(34)
            .padding(0)
            .style(move |_, st| {
                let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
                let bg = if hovered {
                    if is_close {
                        rt.danger
                    } else {
                        Color { a: 0.14, ..rt.text_primary }
                    }
                } else {
                    Color::TRANSPARENT
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: if hovered && is_close {
                        Color::WHITE
                    } else {
                        rt.text_muted
                    },
                    border: Border::default(),
                    ..Default::default()
                }
            })
            .on_press(msg)
        };

        let make_win_controls = || {
            container(
                row![
                    win_btn(icons::win_min(rt.text_muted).into(), false, Message::MinimizeWindow),
                    win_btn(icons::win_max(rt.text_muted).into(), false, Message::ToggleMaximizeWindow),
                    win_btn(icons::win_close(rt.text_muted).into(), true, Message::CloseOrTrayWindow),
                ]
                .spacing(0),
            )
            .width(Length::Fill)
            .align_x(Alignment::End)
        };

        let edge = 3.0;
        let corner = 8.0;
        let resize_handle = |dir: ResizeDir, w: Length, h: Length, cursor: Interaction| {
            mouse_area(container(text("")).width(w).height(h))
                .on_press(Message::ResizeWindow(dir))
                .interaction(cursor)
        };

        let top_resize = row![
            resize_handle(ResizeDir::NorthWest, Length::Fixed(corner), Length::Fixed(edge), Interaction::ResizingDiagonallyDown),
            resize_handle(ResizeDir::North, Length::Fill, Length::Fixed(edge), Interaction::ResizingVertically),
            horizontal_space().width(Length::Fixed(138.0)),
        ];
        let bottom_resize = row![
            resize_handle(ResizeDir::SouthWest, Length::Fixed(corner), Length::Fixed(edge), Interaction::ResizingDiagonallyUp),
            resize_handle(ResizeDir::South, Length::Fill, Length::Fixed(edge), Interaction::ResizingVertically),
            resize_handle(ResizeDir::SouthEast, Length::Fixed(corner), Length::Fixed(edge), Interaction::ResizingDiagonallyDown),
        ];
        let left_resize = container(resize_handle(
            ResizeDir::West,
            Length::Fixed(edge),
            Length::Fill,
            Interaction::ResizingHorizontally,
        ))
        .padding(iced::Padding { top: corner, right: 0.0, bottom: corner, left: 0.0 });
        let right_resize = container(resize_handle(
            ResizeDir::East,
            Length::Fixed(edge),
            Length::Fill,
            Interaction::ResizingHorizontally,
        ))
        .padding(iced::Padding { top: 34.0, right: 0.0, bottom: corner, left: 0.0 });

        let ambient_bg = iced_image(self.ambient_bg_handle.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Fill);

        let base_window = stack![
            ambient_bg,
            base_col,
            column![top_resize, vertical_space(), bottom_resize]
                .width(Length::Fill)
                .height(Length::Fill),
            row![left_resize, horizontal_space(), right_resize]
                .width(Length::Fill)
                .height(Length::Fill),
            make_win_controls(),
        ];

        // True iced top-level Overlay pass for the animated slide-over Game Detail Drawer:
        // renders strictly AFTER all scrollables/buttons in base_window (ZERO bleed-through!)
        let drawer_modal: Option<Element<'a, Message>> = if self.drawer_anim > 0.01 {
            self.selected_game_id
                .as_ref()
                .and_then(|sel_id| self.games.iter().find(|g| &g.id == sel_id))
                .map(|game| {
                    stack![
                        ui::game_drawer::view_game_drawer(self, game, rt, s, self.drawer_anim),
                        make_win_controls(),
                    ]
                    .into()
                })
        } else {
            None
        };

        modal_layer(base_window, drawer_modal)
    }

    fn view_library_topbar<'a>(
        &'a self,
        rt: ResolvedTheme,
        s: &'static i18n::Strings,
    ) -> Element<'a, Message> {
        let compact_topbar = self.window_width < 1240.0;

        let search_box = container(
            row![
                icons::search(rt.text_muted),
                text_input(s.search_placeholder, &self.search_query)
                    .id(search_input_id())
                    .on_input(Message::SearchChanged)
                    .padding([6, 4])
                    .size(13)
                    .width(Length::Fill)
                    .style(move |_, _| text_input::Style {
                        background: Background::Color(Color::TRANSPARENT),
                        border: Border::default(),
                        icon: rt.text_muted,
                        placeholder: rt.text_muted,
                        value: rt.text_primary,
                        selection: Color { a: 0.35, ..rt.accent },
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([3, 12])
        .width(if compact_topbar {
            Length::Fill
        } else {
            Length::Fixed(240.0)
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.72, ..rt.bg_surface })),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        });

        let pill_btn = |label: &'static str, f: LibraryFilter| {
            let active = self.filter == f;
            let btn = button(text(label).size(12).wrapping(text::Wrapping::None))
                .padding(if compact_topbar { [5, 10] } else { [6, 12] })
                .style(move |_, st| {
                    if active {
                        let mut style = rt.primary_button(st);
                        style.border.radius = 999.0.into();
                        style
                    } else {
                        let hovered = matches!(st, button::Status::Hovered);
                        button::Style {
                            background: Some(Background::Color(if hovered {
                                Color { a: 0.08, ..rt.text_primary }
                            } else {
                                Color::TRANSPARENT
                            })),
                            text_color: if hovered { rt.text_primary } else { rt.text_muted },
                            border: Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }
                    }
                })
                .on_press(Message::FilterChanged(f));
            ripple(btn, 999.0, rt.preset.is_light)
        };

        let filter_group = container(
            row![
                pill_btn(s.filter_all, LibraryFilter::All),
                pill_btn(s.filter_installed, LibraryFilter::Installed),
                pill_btn(s.filter_updates, LibraryFilter::Updates),
                pill_btn(s.filter_favorites, LibraryFilter::Favorites),
                pill_btn(s.filter_hidden, LibraryFilter::Hidden),
            ]
            .spacing(2)
            .align_y(Alignment::Center),
        )
        .padding(3)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.72, ..rt.bg_surface })),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        });

        let view_toggle = container(
            row![
                ripple(
                    button(icons::grid(if self.settings.view_mode == ViewMode::Grid { rt.text_primary } else { rt.text_muted }))
                        .padding([6, 8])
                        .style(move |_, st| rt.nav_button(self.settings.view_mode == ViewMode::Grid, st))
                        .on_press(Message::ViewModeChanged(ViewMode::Grid)),
                    10.0,
                    rt.preset.is_light,
                ),
                ripple(
                    button(icons::list(if self.settings.view_mode == ViewMode::List { rt.text_primary } else { rt.text_muted }))
                        .padding([6, 8])
                        .style(move |_, st| rt.nav_button(self.settings.view_mode == ViewMode::List, st))
                        .on_press(Message::ViewModeChanged(ViewMode::List)),
                    10.0,
                    rt.preset.is_light,
                ),
            ]
            .spacing(2),
        )
        .padding(3)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.72, ..rt.bg_surface })),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        });

        let pending_count = self.pending_update_games().len();
        let update_label = if pending_count > 0 {
            format!("{} ({pending_count})", s.btn_update_all)
        } else {
            s.btn_update_all.to_string()
        };
        let mut update_raw = button(
            row![
                icons::download(if pending_count > 0 { rt.accent } else { rt.text_primary }),
                text(update_label)
                    .size(13)
                    .wrapping(text::Wrapping::None)
                    .color(if pending_count > 0 { rt.accent } else { rt.text_primary }),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding(if compact_topbar { [7, 12] } else { [8, 15] })
        .style(move |_, st| rt.secondary_button(st));
        if !self.activity.running {
            update_raw = update_raw.on_press(Message::RunUpdateAll);
        }

        let update_all_btn = ripple(update_raw, 10.0, rt.preset.is_light);

        let topbar_inner: Element<'a, Message> = if compact_topbar {
            // Two-row responsive topbar for narrow windows / 720p-1080p high-DPI screens:
            // Row 1 keeps clear of the 138px window controls; Row 2 uses full width for filter pills.
            column![
                container(
                    row![search_box, view_toggle, update_all_btn]
                        .spacing(8)
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                )
                .padding(iced::Padding {
                    top: 10.0,
                    right: 144.0,
                    bottom: 0.0,
                    left: 22.0,
                })
                .width(Length::Fill),
                container(
                    row![filter_group, horizontal_space()]
                        .align_y(Alignment::Center)
                        .width(Length::Fill),
                )
                .padding(iced::Padding {
                    top: 6.0,
                    right: 22.0,
                    bottom: 6.0,
                    left: 22.0,
                })
                .width(Length::Fill),
            ]
            .width(Length::Fill)
            .into()
        } else {
            container(
                row![
                    search_box,
                    horizontal_space(),
                    filter_group,
                    view_toggle,
                    update_all_btn,
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .padding(iced::Padding {
                top: 10.0,
                right: 144.0,
                bottom: 6.0,
                left: 22.0,
            })
            .width(Length::Fill)
            .into()
        };

        mouse_area(topbar_inner)
            .on_press(Message::DragWindow)
            .into()
    }

    fn view_sidebar<'a>(&'a self, rt: ResolvedTheme, s: &'static i18n::Strings) -> Element<'a, Message> {
        let visible_games_count = self
            .games
            .iter()
            .filter(|g| !self.settings.game_override_bool(&g.id, "hidden"))
            .count();
        let pending_updates_count = self.pending_update_games().len();

        let nav_item = |label: &'static str, icon: Element<'a, Message>, tab: NavTab, badge: Option<(String, bool)>| {
            let active = self.tab == tab;
            let mut r = row![
                icon,
                text(label)
                    .size(14)
                    .color(if active { rt.text_primary } else { rt.text_muted }),
            ]
            .spacing(11)
            .align_y(Alignment::Center);

            if let Some((b_txt, highlight)) = badge {
                r = r.push(horizontal_space()).push(
                    container(
                        text(b_txt)
                            .size(11)
                            .color(if highlight { Color::WHITE } else { rt.text_muted }),
                    )
                    .padding([2, 8])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if highlight {
                            rt.accent
                        } else {
                            Color { a: 0.14, ..rt.text_primary }
                        })),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                );
            }

            ripple(
                button(r)
                    .width(Length::Fill)
                    .padding([10, 14])
                    .style(move |_, st| rt.nav_button(active, st))
                    .on_press(Message::SelectTab(tab)),
                12.0,
                rt.preset.is_light,
            )
        };

        let mut brand_row = Row::new().spacing(12).align_y(Alignment::Center);
        if let Some(ref handle) = self.logo_handle {
            brand_row = brand_row.push(iced_image(handle.clone()).width(38).height(38));
        }
        brand_row = brand_row.push(
            column![
                text("NoExcuse").size(18).color(rt.text_primary),
                text(format!("Launcher v{}", env!("CARGO_PKG_VERSION")))
                    .size(11)
                    .color(rt.text_muted),
            ]
            .spacing(1),
        );

        let brand = mouse_area(
            container(brand_row)
                .padding(iced::Padding {
                    top: 16.0,
                    right: 16.0,
                    bottom: 12.0,
                    left: 16.0,
                })
                .width(Length::Fill),
        )
        .on_press(Message::DragWindow);

        let nav_color = |tab: NavTab| {
            if self.tab == tab { rt.text_primary } else { rt.text_muted }
        };

        let update_badge = if pending_updates_count > 0 {
            Some((pending_updates_count.to_string(), true))
        } else {
            None
        };

        let nav = column![
            nav_item(
                s.nav_library,
                icons::library(nav_color(NavTab::Library)).into(),
                NavTab::Library,
                Some((visible_games_count.to_string(), false)),
            ),
            nav_item(
                s.nav_updates,
                icons::updates(nav_color(NavTab::Updates)).into(),
                NavTab::Updates,
                update_badge,
            ),
            nav_item(s.nav_customize, icons::customize(nav_color(NavTab::Customize)).into(), NavTab::Customize, None),
            nav_item(s.nav_folders, icons::folders(nav_color(NavTab::Folders)).into(), NavTab::Folders, None),
            nav_item(s.nav_system, icons::system(nav_color(NavTab::System)).into(), NavTab::System, None),
        ]
        .spacing(6);

        let gpu_chip = container(
            row![
                container(text(""))
                    .width(8)
                    .height(8)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(rt.success)),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                text(&self.gpu_info.name)
                    .size(12)
                    .color(rt.text_muted)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([9, 12])
        .width(Length::Fill)
        .clip(true)
        .style(move |_| rt.elevated_card_style());

        let lang_label = match self.settings.language {
            Language::Tr => "TR",
            Language::En => "EN",
        };
        let mut scan_btn_raw = button(
            row![
                icons::scan(rt.text_primary),
                text(if self.scanning { s.btn_scanning } else { s.btn_scan }).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .width(Length::Fill)
        .style(move |_, st| rt.secondary_button(st));
        if !self.scanning {
            scan_btn_raw = scan_btn_raw.on_press(Message::RescanGames);
        }
        let footer_actions = row![
            ripple(scan_btn_raw, (rt.radius * 0.75).max(8.0), rt.preset.is_light),
            ripple(
                button(text(lang_label).size(12))
                    .padding([8, 14])
                    .style(move |_, st| rt.secondary_button(st))
                    .on_press(Message::ToggleLanguage),
                (rt.radius * 0.75).max(8.0),
                rt.preset.is_light,
            ),
        ]
        .spacing(8);

        let sidebar_body = column![
            nav,
            vertical_space(),
            gpu_chip,
            footer_actions,
        ]
        .spacing(12)
        .padding(iced::Padding {
            top: 8.0,
            right: 16.0,
            bottom: 16.0,
            left: 16.0,
        })
        .height(Length::Fill);

        container(column![brand, sidebar_body].height(Length::Fill))
            .width(232)
            .height(Length::Fill)
            .style(move |_| rt.sidebar_style())
            .into()
    }

    fn view_customize<'a>(&'a self, rt: ResolvedTheme, s: &'static i18n::Strings) -> Element<'a, Message> {
        let header = column![
            text(s.customize_title).size(22).color(rt.text_primary),
            text(s.customize_sub).size(13).color(rt.text_muted),
        ]
        .spacing(4);

        let theme_cols = if self.window_width < 1040.0 {
            3usize
        } else if self.window_width >= 1800.0 {
            6usize
        } else {
            4usize
        };
        let mut palette_rows = Column::new().spacing(12);
        for chunk in THEME_PRESETS.chunks(theme_cols) {
            let mut r = Row::new().spacing(12);
            for preset in chunk {
                let selected = self.settings.theme.eq_ignore_ascii_case(preset.id);
                let bg_c = theme::rgba(preset.bg_surface, 0.86);
                let bg_hover = theme::rgba(preset.bg_elevated, 0.94);
                let acc_c = theme::rgb(preset.accent);
                let txt_c = theme::rgb(preset.text_primary);
                let grad = theme::preset_preview_gradient(preset);

                let preview_bar = container(text(""))
                    .width(Length::Fill)
                    .height(52)
                    .style(move |_| container::Style {
                        background: Some(grad),
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: (rt.radius * 0.65).max(8.0).into(),
                        },
                        ..Default::default()
                    });

                let card = ripple(
                    button(
                        column![
                            preview_bar,
                            container(text(preset.label).size(13).color(txt_c))
                                .width(Length::Fill)
                                .center_x(Length::Fill),
                        ]
                        .spacing(9),
                    )
                    .width(Length::Fill)
                    .padding(10)
                    .style(move |_, st| {
                        let hovered = matches!(st, button::Status::Hovered);
                        button::Style {
                            background: Some(Background::Color(if selected || hovered { bg_hover } else { bg_c })),
                            text_color: txt_c,
                            border: Border {
                                color: if selected { acc_c } else { Color::TRANSPARENT },
                                width: if selected { 2.0 } else { 0.0 },
                                radius: rt.radius.into(),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::SelectTheme(preset.id.to_string())),
                    rt.radius,
                    preset.is_light,
                );

                r = r.push(container(card).width(Length::FillPortion(1)));
            }
            palette_rows = palette_rows.push(r);
        }

        let palettes_section = container(
            column![
                text(s.theme_palettes).size(15).color(rt.text_primary),
                palette_rows,
            ]
            .spacing(12),
        )
        .padding(18)
        .width(Length::Fill)
        .style(move |_| rt.card_style());

        let swatch_per_row = if self.window_width < 1180.0 { 4usize } else { ACCENT_SWATCHES.len() };
        let mut swatch_col = Column::new().spacing(8);
        for chunk in ACCENT_SWATCHES.chunks(swatch_per_row) {
            let mut r = Row::new().spacing(8).align_y(Alignment::Center);
            for (label, hex) in chunk {
                let active = self.settings.accent_color.eq_ignore_ascii_case(hex);
                let swatch_color = theme::parse_hex_color(hex).unwrap_or(rt.accent);
                let btn = ripple(
                    button(
                        row![
                            container(text("")).width(10).height(10).style(move |_| container::Style {
                                background: Some(Background::Color(swatch_color)),
                                border: Border { radius: 999.0.into(), ..Default::default() },
                                ..Default::default()
                            }),
                            text(*label).size(12).wrapping(text::Wrapping::None),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 10])
                    .style(move |_, st| rt.nav_button(active, st))
                    .on_press(Message::PickAccentSwatch((*hex).to_string())),
                    12.0,
                    rt.preset.is_light,
                );
                r = r.push(btn);
            }
            swatch_col = swatch_col.push(r);
        }
        let swatch_row = swatch_col;

        let accent_input = text_input(s.accent_hex_placeholder, &self.settings.accent_color)
            .on_input(Message::AccentHexChanged)
            .padding([8, 12])
            .width(Length::Fixed(260.0))
            .style(move |_, st| rt.text_input_style(st));

        let radius_row = row![
            text(format!("{}: {:.0}px", s.corner_radius, self.settings.corner_radius))
                .size(13)
                .width(Length::Fixed(200.0))
                .color(rt.text_primary),
            slider(4.0..=20.0, self.settings.corner_radius, Message::RadiusChanged)
                .width(Length::Fixed(220.0)),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let opacity_row = row![
            text(format!("{}: {}%", s.surface_opacity, self.settings.surface_opacity))
                .size(13)
                .width(Length::Fixed(200.0))
                .color(rt.text_primary),
            slider(60..=100, self.settings.surface_opacity, Message::OpacityChanged)
                .width(Length::Fixed(220.0)),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let card_size_row = row![
            text(s.card_size)
                .size(13)
                .width(Length::Fixed(200.0))
                .color(rt.text_primary),
            ripple(
                button(text(s.card_compact).size(12))
                    .padding([6, 12])
                    .style(move |_, st| rt.nav_button(self.settings.card_size == CardSize::Compact, st))
                    .on_press(Message::CardSizeChanged(CardSize::Compact)),
                12.0,
                rt.preset.is_light,
            ),
            ripple(
                button(text(s.card_normal).size(12))
                    .padding([6, 12])
                    .style(move |_, st| rt.nav_button(self.settings.card_size == CardSize::Normal, st))
                    .on_press(Message::CardSizeChanged(CardSize::Normal)),
                12.0,
                rt.preset.is_light,
            ),
            ripple(
                button(text(s.card_large).size(12))
                    .padding([6, 12])
                    .style(move |_, st| rt.nav_button(self.settings.card_size == CardSize::Large, st))
                    .on_press(Message::CardSizeChanged(CardSize::Large)),
                12.0,
                rt.preset.is_light,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let sync_row = row![
            column![
                text(s.theme_sync_label).size(13).color(rt.text_primary),
                text(s.theme_sync_desc).size(11).color(rt.text_muted),
            ]
            .spacing(2),
            horizontal_space(),
            toggler(self.settings.sync_theme_with_overlay).on_toggle(Message::ThemeSyncToggled),
        ]
        .align_y(Alignment::Center);

        let fine_tune = container(
            column![
                text(s.accent_override).size(15).color(rt.text_primary),
                swatch_row,
                accent_input,
                vertical_space().height(6),
                radius_row,
                opacity_row,
                card_size_row,
                vertical_space().height(6),
                sync_row,
            ]
            .spacing(12),
        )
        .padding(18)
        .width(Length::Fill)
        .style(move |_| rt.card_style());

        scrollable(
            column![header, palettes_section, fine_tune]
                .spacing(16)
                .padding(iced::Padding {
                    top: 6.0,
                    right: 22.0,
                    bottom: 24.0,
                    left: 22.0,
                })
                .width(Length::Fill),
        )
        .style(move |_, st| rt.scrollable_style(st))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_activity_bar<'a>(&'a self, rt: ResolvedTheme, s: &'static i18n::Strings) -> Element<'a, Message> {
        let expand_label = if self.activity.expanded {
            s.activity_hide_log
        } else {
            s.activity_expand_log
        };

        let status_color = if self.activity.running {
            rt.accent
        } else if self.activity.ok {
            rt.success
        } else {
            rt.danger
        };

        let mut compact_row = row![
            text(&self.activity.title).size(12).color(rt.text_primary),
            progress_bar(0.0..=100.0, self.activity.display_progress)
                .width(Length::Fixed(180.0))
                .height(6),
            text(format!("{:.0}%", self.activity.display_progress))
                .size(12)
                .color(status_color),
            horizontal_space(),
            ripple(
                button(text(expand_label).size(12))
                    .padding([5, 11])
                    .style(move |_, st| rt.secondary_button(st))
                    .on_press(Message::ToggleActivityLog),
                (rt.radius * 0.75).max(8.0),
                rt.preset.is_light,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        if !self.activity.running {
            compact_row = compact_row.push(ripple(
                button(icons::win_close(rt.text_muted))
                    .padding([6, 8])
                    .style(move |_, st| rt.secondary_button(st))
                    .on_press(Message::DismissActivity),
                (rt.radius * 0.75).max(8.0),
                rt.preset.is_light,
            ));
        }

        let mut bar_col = column![compact_row].spacing(10);

        if self.activity.log_height_anim > 0.01 {
            let h = 164.0 * ease_out_cubic(self.activity.log_height_anim);
            let log_lines: Column<'_, Message> = self.activity.logs.iter().fold(
                Column::new().spacing(4),
                |col, line| col.push(text(line).size(12).color(rt.text_muted)),
            );

            let log_box = container(
                scrollable(log_lines)
                    .height(Length::Fixed(h))
                    .width(Length::Fill)
                    .style(move |_, st| rt.scrollable_style(st)),
            )
            .padding(10)
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(rt.bg_1)),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            });

            bar_col = bar_col.push(log_box);
        }

        container(bar_col)
            .padding([10, 18])
            .width(Length::Fill)
            .style(move |_| rt.activity_bar_style())
            .into()
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(3)
}

fn ease_out_quint(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(5)
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn lerp_resolved_theme(a: ResolvedTheme, b: ResolvedTheme, t: f32) -> ResolvedTheme {
    ResolvedTheme {
        preset: b.preset,
        bg_1: lerp_color(a.bg_1, b.bg_1, t),
        bg_2: lerp_color(a.bg_2, b.bg_2, t),
        bg_3: lerp_color(a.bg_3, b.bg_3, t),
        bg_sidebar: lerp_color(a.bg_sidebar, b.bg_sidebar, t),
        bg_surface: lerp_color(a.bg_surface, b.bg_surface, t),
        bg_elevated: lerp_color(a.bg_elevated, b.bg_elevated, t),
        border: lerp_color(a.border, b.border, t),
        text_primary: lerp_color(a.text_primary, b.text_primary, t),
        text_muted: lerp_color(a.text_muted, b.text_muted, t),
        accent: lerp_color(a.accent, b.accent, t),
        accent_secondary: lerp_color(a.accent_secondary, b.accent_secondary, t),
        success: lerp_color(a.success, b.success, t),
        warning: lerp_color(a.warning, b.warning, t),
        danger: lerp_color(a.danger, b.danger, t),
        radius: a.radius + (b.radius - a.radius) * t,
    }
}

#[cfg(windows)]
fn open_uri_shell(uri: &str) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize
    };
    res > 32
}

#[cfg(not(windows))]
fn open_uri_shell(_uri: &str) -> bool {
    false
}

fn split_launch_args(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut token_started = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                let mut slashes = 1usize;
                while matches!(chars.peek(), Some('\\')) {
                    chars.next();
                    slashes += 1;
                }
                if matches!(chars.peek(), Some('"')) {
                    for _ in 0..(slashes / 2) {
                        cur.push('\\');
                    }
                    if slashes % 2 == 1 {
                        chars.next();
                        cur.push('"');
                        token_started = true;
                    } else if slashes > 0 {
                        token_started = true;
                    }
                } else {
                    for _ in 0..slashes {
                        cur.push('\\');
                    }
                    token_started = true;
                }
            }
            '"' => {
                in_quotes = !in_quotes;
                token_started = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if token_started {
                    out.push(std::mem::take(&mut cur));
                    token_started = false;
                }
            }
            c => {
                cur.push(c);
                token_started = true;
            }
        }
    }
    if token_started {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::split_launch_args;

    #[test]
    fn split_launch_args_basic_and_quotes() {
        assert_eq!(
            split_launch_args("-dx12 -skipintro"),
            vec!["-dx12", "-skipintro"]
        );
        assert_eq!(
            split_launch_args(r#"-path "C:\My Games\Test Game" -fullscreen"#),
            vec!["-path", r"C:\My Games\Test Game", "-fullscreen"]
        );
    }

    #[test]
    fn split_launch_args_escaped_quotes_and_trailing_slashes() {
        assert_eq!(
            split_launch_args(r#"-title "Hello \"World\"" -dir "C:\Games\\""#),
            vec!["-title", r#"Hello "World""#, "-dir", r"C:\Games\"]
        );
        assert_eq!(
            split_launch_args(r#"  -flag=""   \"raw\" "#),
            vec!["-flag=", r#""raw""#]
        );
    }
}
