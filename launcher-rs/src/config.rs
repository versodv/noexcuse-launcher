use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrayBehavior {
    CloseToTray,
    MinimizeToTray,
    Disabled,
}

impl Default for TrayBehavior {
    fn default() -> Self {
        Self::CloseToTray
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Tr,
}

impl Default for Language {
    fn default() -> Self {
        Self::Tr
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardSize {
    Compact,
    Normal,
    Large,
}

impl Default for CardSize {
    fn default() -> Self {
        Self::Normal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    Grid,
    List,
}

impl Default for ViewMode {
    fn default() -> Self {
        Self::Grid
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowBounds {
    #[serde(default = "default_win_w")]
    pub w: f32,
    #[serde(default = "default_win_h")]
    pub h: f32,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub valid: bool,
}

fn default_win_w() -> f32 {
    1280.0
}
fn default_win_h() -> f32 {
    820.0
}

impl WindowBounds {
    /// Returns a safe normal (non-maximized) startup window size.
    /// Guards against older builds that accidentally persisted maximized
    /// fullscreen dimensions (e.g. 2560x1392) into `w`/`h`.
    pub fn initial_size(&self) -> (f32, f32) {
        let (mut w, mut h) = if self.valid {
            (self.w, self.h)
        } else {
            (default_win_w(), default_win_h())
        };

        // Guard against older builds that accidentally persisted maximized
        // fullscreen dimensions (e.g. 2560x1392) AND ensure the startup window
        // fits comfortably on smaller monitors (1366x768, 720p, high-DPI 1080p).
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::RECT;
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SystemParametersInfoW, SPI_GETWORKAREA,
            };
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let ok = unsafe {
                SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    &mut rc as *mut RECT as *mut _,
                    0,
                ) != 0
            };
            if ok {
                let work_w = (rc.right - rc.left) as f32;
                let work_h = (rc.bottom - rc.top) as f32;
                if work_w > 0.0 && work_h > 0.0 {
                    if self.valid && (w >= work_w * 0.92 || h >= work_h * 0.92) {
                        w = default_win_w();
                        h = default_win_h();
                    }
                    let max_w = (work_w - 40.0).max(920.0);
                    let max_h = (work_h - 40.0).max(620.0);
                    w = w.min(max_w);
                    h = h.min(max_h);
                }
            }
        }
        (w.clamp(920.0, 2200.0), h.clamp(620.0, 1400.0))
    }
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            w: default_win_w(),
            h: default_win_h(),
            x: 0,
            y: 0,
            maximized: false,
            valid: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_true")]
    pub sync_theme_with_overlay: bool,
    #[serde(default)]
    pub accent_color: String,
    #[serde(default)]
    pub card_size: CardSize,
    #[serde(default)]
    pub view_mode: ViewMode,
    #[serde(default = "default_radius")]
    pub corner_radius: f32,
    #[serde(default = "default_surface_opacity")]
    pub surface_opacity: u8,
    #[serde(default)]
    pub language: Language,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub auto_download_updates: bool,
    #[serde(default)]
    pub include_prereleases: bool,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default)]
    pub tray_behavior: TrayBehavior,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default)]
    pub custom_folders: Vec<String>,
    #[serde(default)]
    pub window_bounds: WindowBounds,

    /// Preserve v1 fields (gameOverrides, defaultFgConfig, defaultSrConfig, etc.) untouched
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

fn default_theme() -> String {
    "vice".to_string()
}
fn default_true() -> bool {
    true
}
fn default_radius() -> f32 {
    12.0
}
fn default_surface_opacity() -> u8 {
    92
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            sync_theme_with_overlay: true,
            accent_color: String::new(),
            card_size: CardSize::Normal,
            view_mode: ViewMode::Grid,
            corner_radius: default_radius(),
            surface_opacity: default_surface_opacity(),
            language: Language::Tr,
            auto_check_updates: true,
            auto_download_updates: false,
            include_prereleases: false,
            reduce_motion: false,
            tray_behavior: TrayBehavior::CloseToTray,
            start_with_windows: false,
            custom_folders: Vec::new(),
            window_bounds: WindowBounds::default(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub covers_dir: PathBuf,
    pub packages_dir: PathBuf,
    pub settings_path: PathBuf,
    pub theme_sync_path: PathBuf,
    pub log_path: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Self {
        let base = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("NoExcuseLauncher");
        let covers_dir = base.join("covers");
        let packages_dir = base.join("packages");
        let settings_path = base.join("settings.json");
        let theme_sync_path = base.join("theme_sync.ini");
        let log_path = base.join("launcher.log");

        let _ = fs::create_dir_all(&covers_dir);
        let _ = fs::create_dir_all(&packages_dir);

        Self {
            data_dir: base,
            covers_dir,
            packages_dir,
            settings_path,
            theme_sync_path,
            log_path,
        }
    }
}

impl AppSettings {
    pub fn game_override_bool(&self, game_id: &str, field: &str) -> bool {
        self.extra
            .get("gameOverrides")
            .and_then(|v| v.as_object())
            .and_then(|m| m.get(game_id))
            .and_then(|g| g.as_object())
            .and_then(|o| o.get(field))
            .and_then(|b| b.as_bool())
            .unwrap_or(false)
    }

    pub fn game_override_str(&self, game_id: &str, field: &str) -> Option<String> {
        self.extra
            .get("gameOverrides")
            .and_then(|v| v.as_object())
            .and_then(|m| m.get(game_id))
            .and_then(|g| g.as_object())
            .and_then(|o| o.get(field))
            .and_then(|s| s.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
    }

    pub fn set_game_override_bool(&mut self, game_id: &str, field: &str, val: bool) {
        let overrides = self
            .extra
            .entry("gameOverrides".to_string())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if let Some(map) = overrides.as_object_mut() {
            let entry = map
                .entry(game_id.to_string())
                .or_insert_with(|| Value::Object(serde_json::Map::new()));
            if let Some(obj) = entry.as_object_mut() {
                obj.insert(field.to_string(), Value::Bool(val));
            }
        }
    }

    pub fn set_game_override_str(&mut self, game_id: &str, field: &str, val: &str) {
        let trimmed = val.trim();
        let overrides = self
            .extra
            .entry("gameOverrides".to_string())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if let Some(map) = overrides.as_object_mut() {
            if trimmed.is_empty() {
                if let Some(obj) = map.get_mut(game_id).and_then(|v| v.as_object_mut()) {
                    obj.remove(field);
                }
            } else {
                let entry = map
                    .entry(game_id.to_string())
                    .or_insert_with(|| Value::Object(serde_json::Map::new()));
                if let Some(obj) = entry.as_object_mut() {
                    obj.insert(field.to_string(), Value::String(trimmed.to_string()));
                }
            }
        }
    }

    pub fn export_profile(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize profile: {e}"))?;
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(path, json).map_err(|e| format!("Failed to write profile file: {e}"))
    }

    pub fn import_profile(&mut self, path: &Path) -> Result<(), String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("Failed to read profile: {e}"))?;
        let val: Value =
            serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON profile: {e}"))?;
        let Some(obj) = val.as_object() else {
            return Err("Profile JSON must be an object.".into());
        };
        if obj.is_empty() {
            return Err("Profile JSON object is empty.".into());
        }

        let mut recognized = 0usize;

        if let Some(v) = obj.get("theme").and_then(|x| x.as_str()) {
            self.theme = crate::theme::find_preset(v).id.to_string();
            recognized += 1;
        }
        if let Some(v) = obj.get("syncThemeWithOverlay").and_then(|x| x.as_bool()) {
            self.sync_theme_with_overlay = v;
            recognized += 1;
        }
        if let Some(v) = obj.get("accentColor").and_then(|x| x.as_str()) {
            self.accent_color = v.to_string();
            recognized += 1;
        }
        if let Some(v) = obj.get("cardSize") {
            if let Ok(parsed) = serde_json::from_value::<CardSize>(v.clone()) {
                self.card_size = parsed;
                recognized += 1;
            }
        }
        if let Some(v) = obj.get("viewMode") {
            if let Ok(parsed) = serde_json::from_value::<ViewMode>(v.clone()) {
                self.view_mode = parsed;
                recognized += 1;
            }
        }
        if let Some(v) = obj.get("cornerRadius").and_then(|x| x.as_f64()) {
            self.corner_radius = (v as f32).clamp(4.0, 20.0);
            recognized += 1;
        }
        if let Some(v) = obj.get("surfaceOpacity").and_then(|x| x.as_u64()) {
            self.surface_opacity = v.clamp(60, 100) as u8;
            recognized += 1;
        }
        if let Some(v) = obj.get("language") {
            if let Ok(parsed) = serde_json::from_value::<Language>(v.clone()) {
                self.language = parsed;
                recognized += 1;
            }
        }
        if let Some(v) = obj.get("autoCheckUpdates").and_then(|x| x.as_bool()) {
            self.auto_check_updates = v;
            recognized += 1;
        }
        if let Some(v) = obj.get("autoDownloadUpdates").and_then(|x| x.as_bool()) {
            self.auto_download_updates = v;
            recognized += 1;
        }
        if let Some(v) = obj.get("includePrereleases").and_then(|x| x.as_bool()) {
            self.include_prereleases = v;
            recognized += 1;
        }
        if let Some(v) = obj.get("reduceMotion").and_then(|x| x.as_bool()) {
            self.reduce_motion = v;
            recognized += 1;
        }
        if let Some(v) = obj.get("trayBehavior") {
            if let Ok(parsed) = serde_json::from_value::<TrayBehavior>(v.clone()) {
                self.tray_behavior = parsed;
                recognized += 1;
            }
        } else if let Some(true) = obj.get("minimizeToTray").and_then(|x| x.as_bool()) {
            self.tray_behavior = TrayBehavior::CloseToTray;
            recognized += 1;
        }
        if let Some(v) = obj.get("startWithWindows").and_then(|x| x.as_bool()) {
            self.start_with_windows = v;
            recognized += 1;
        }
        if let Some(arr) = obj.get("customFolders").and_then(|x| x.as_array()) {
            let mut folders = Vec::new();
            for item in arr {
                if let Some(s) = item.as_str() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty()
                        && !crate::core::scanner::is_excluded_path(Path::new(trimmed))
                        && !folders
                            .iter()
                            .any(|existing: &String| existing.eq_ignore_ascii_case(trimmed))
                    {
                        folders.push(trimmed.to_string());
                    }
                }
            }
            self.custom_folders = folders;
            recognized += 1;
        }
        for key in ["gameOverrides", "defaultFgConfig", "defaultSrConfig"] {
            if let Some(v) = obj.get(key) {
                if v.is_object() {
                    self.extra.insert(key.to_string(), v.clone());
                    recognized += 1;
                }
            }
        }

        if recognized == 0 {
            return Err("Profile JSON contains no recognized NoExcuse Launcher settings.".into());
        }
        Ok(())
    }

    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut settings: Self = serde_json::from_str(&raw).unwrap_or_default();
        // Migrate legacy v1 `minimizeToTray: true` if `trayBehavior` was not yet written
        if !raw.contains("\"trayBehavior\"") {
            if let Some(Value::Bool(true)) = settings.extra.get("minimizeToTray") {
                settings.tray_behavior = TrayBehavior::CloseToTray;
            }
        }
        settings.corner_radius = settings.corner_radius.clamp(4.0, 20.0);
        settings.surface_opacity = settings.surface_opacity.clamp(60, 100);
        settings
    }

    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, &json).is_ok() {
                if fs::rename(&tmp, path).is_err() {
                    let _ = fs::write(path, &json);
                    let _ = fs::remove_file(&tmp);
                }
            } else {
                let _ = fs::write(path, json);
            }
        }
    }
}

pub fn append_log(log_path: &Path, line: &str) {
    use std::io::Write;
    const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
    if let Ok(md) = fs::metadata(log_path) {
        if md.len() > MAX_LOG_BYTES {
            let old_path = log_path.with_extension("log.old");
            let _ = fs::remove_file(&old_path);
            let _ = fs::rename(log_path, &old_path);
        }
    }
    if let Some(parent) = log_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        let _ = writeln!(f, "[{ts}] {line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn make_temp_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "noexcuse_cfg_test_{label}_{}_{}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn export_and_import_profile_round_trip() {
        let dir = make_temp_dir("roundtrip");
        let prof_path = dir.join("profile.json");

        let mut src = AppSettings::default();
        src.theme = "crimson".to_string();
        src.sync_theme_with_overlay = false;
        src.accent_color = "#38BDF8".to_string();
        src.card_size = CardSize::Large;
        src.view_mode = ViewMode::List;
        src.corner_radius = 16.0;
        src.surface_opacity = 85;
        src.language = Language::En;
        src.auto_check_updates = false;
        src.auto_download_updates = true;
        src.reduce_motion = true;
        src.tray_behavior = TrayBehavior::MinimizeToTray;
        src.start_with_windows = true;
        src.custom_folders = vec!["C:\\Games\\Custom".to_string()];
        src.set_game_override_bool("game1", "favorite", true);

        src.export_profile(&prof_path).unwrap();

        let mut dst = AppSettings::default();
        dst.import_profile(&prof_path).unwrap();

        assert_eq!(dst.theme, "crimson");
        assert!(!dst.sync_theme_with_overlay);
        assert_eq!(dst.accent_color, "#38BDF8");
        assert_eq!(dst.card_size, CardSize::Large);
        assert_eq!(dst.view_mode, ViewMode::List);
        assert_eq!(dst.corner_radius, 16.0);
        assert_eq!(dst.surface_opacity, 85);
        assert_eq!(dst.language, Language::En);
        assert!(!dst.auto_check_updates);
        assert!(dst.auto_download_updates);
        assert!(dst.reduce_motion);
        assert_eq!(dst.tray_behavior, TrayBehavior::MinimizeToTray);
        assert!(dst.start_with_windows);
        assert_eq!(dst.custom_folders, vec!["C:\\Games\\Custom".to_string()]);
        assert!(dst.game_override_bool("game1", "favorite"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_profile_rejects_empty_and_unknown_and_clamps_correctly() {
        let dir = make_temp_dir("validate");

        let empty_path = dir.join("empty.json");
        fs::write(&empty_path, "{}").unwrap();
        assert!(AppSettings::default().import_profile(&empty_path).is_err());

        let unknown_path = dir.join("unknown.json");
        fs::write(&unknown_path, r#"{"unrelatedKey": 123}"#).unwrap();
        assert!(AppSettings::default().import_profile(&unknown_path).is_err());

        // surfaceOpacity > 255 must clamp as u64 -> 100 (NOT wrap around via `as u8`!)
        let clamp_path = dir.join("clamp.json");
        fs::write(
            &clamp_path,
            r#"{
                "surfaceOpacity": 300,
                "customFolders": ["C:\\Games\\Good", "C:\\$Recycle.Bin\\Excluded", "C:\\System Volume Information\\Excluded"]
            }"#,
        )
        .unwrap();
        let mut s = AppSettings::default();
        s.import_profile(&clamp_path).unwrap();
        assert_eq!(s.surface_opacity, 100);
        assert_eq!(s.custom_folders, vec!["C:\\Games\\Good".to_string()]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn append_log_rotates_above_2mb() {
        let dir = make_temp_dir("logrot");
        let log_path = dir.join("launcher.log");
        let old_path = dir.join("launcher.log.old");

        let big = vec![b'a'; 2 * 1024 * 1024 + 16];
        fs::write(&log_path, &big).unwrap();

        append_log(&log_path, "fresh entry");
        assert!(old_path.is_file());
        assert_eq!(fs::metadata(&old_path).unwrap().len(), big.len() as u64);
        let new_txt = fs::read_to_string(&log_path).unwrap();
        assert!(new_txt.contains("fresh entry"));
        assert!(new_txt.len() < 1024);

        let _ = fs::remove_dir_all(&dir);
    }
}
