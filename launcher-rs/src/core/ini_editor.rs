use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

fn default_true() -> bool {
    true
}

fn default_queue_cut() -> String {
    "Auto".into()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FgConfig {
    pub mode: String,         // "DFG" (Auto), "2x", "3x", "4x", "5x", "6x"
    pub multiplier: i32,      // 2..=6
    pub vrr_mode: i32,        // 0 = Manual, 1 = Auto, 2 = Off
    pub manual_hz: i32,       // e.g. 144 (clamped 30..=600)
    #[serde(default = "default_true")]
    pub dfg_adaptive: bool,   // true = Fractional Adaptive 1.0x..6.0x, false = Classic Step 2x..6x
    pub dfg_auto: bool,
    pub dfg_target: i32,      // e.g. 180 (clamped 40..=600)
    #[serde(default)]
    pub target_base_fps: i32, // 0 = Off, 1..=360 optional base FPS cap
    #[serde(default = "default_queue_cut")]
    pub queue_cut: String,    // "Off", "Auto", "Conservative", "Aggressive"
    #[serde(default = "default_true")]
    pub upgrade_fsr31: bool,  // Auto-upgrade explicit FSR 3.1.6 FG -> FSR 4.0.2 MLFG
    pub depth_aware: bool,
    pub fg_guard: bool,
    pub anti_ghost_mfg: bool,
    pub high_prio_present_queue: bool,
    pub tear_free: bool,
    #[serde(default = "default_true")]
    pub hud_fix: bool,
    pub theme: String,
    pub rdna2_int8: i32,      // 0=FP16, 1=Quality, 2=Balanced, 3=Fast
    pub neural_scale: i32,    // 0=Auto, 50, 75, 100
    pub telemetry: bool,
    pub block_input: bool,
    pub disable_hudless: i32, // 0=Auto, 1=Force, 2=Keep
    pub menu_key: String,
    pub fps_counter: bool,
    pub fps_counter_key: String,
}

impl Default for FgConfig {
    fn default() -> Self {
        Self {
            mode: "DFG".into(),
            multiplier: 2,
            vrr_mode: 1,
            manual_hz: 144,
            dfg_adaptive: true,
            dfg_auto: true,
            dfg_target: 180,
            target_base_fps: 0,
            queue_cut: "Auto".into(),
            upgrade_fsr31: true,
            depth_aware: false,
            fg_guard: false,
            anti_ghost_mfg: false,
            high_prio_present_queue: true,
            tear_free: false,
            hud_fix: true,
            theme: "vice".into(),
            rdna2_int8: 3,
            neural_scale: 0,
            telemetry: true,
            block_input: true,
            disable_hudless: 0,
            menu_key: "Home".into(),
            fps_counter: false,
            fps_counter_key: "PageUp".into(),
        }
    }
}

pub fn normalize_queue_cut(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "disabled" => "Off".into(),
        "2" | "conservative" | "cons" => "Conservative".into(),
        "3" | "aggressive" | "aggr" => "Aggressive".into(),
        "1" | "auto" | "" => "Auto".into(),
        _ => "Auto".into(),
    }
}

pub fn normalize_fg_mode(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "2" | "2x" => "2x".into(),
        "3" | "3x" => "3x".into(),
        "4" | "4x" => "4x".into(),
        "5" | "5x" => "5x".into(),
        "6" | "6x" => "6x".into(),
        "0" | "dfg" | "auto" | "" => "DFG".into(),
        _ => "DFG".into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SrConfig {
    pub mode: String,      // "FSR4+", "FSR4-", "FSR4- Lite"
    pub sharpness: String, // "Auto", "0.00".."1.00"
}

impl Default for SrConfig {
    fn default() -> Self {
        Self {
            mode: "FSR4+".into(),
            sharpness: "Auto".into(),
        }
    }
}

pub fn normalize_sr_mode(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "fsr4- lite" | "fsr4-lite" | "fsr4lite" | "lite" | "2" => "FSR4- Lite".into(),
        "fsr4-" | "turbo" | "1" => "FSR4-".into(),
        _ => "FSR4+".into(),
    }
}

pub fn normalize_sr_sharpness(raw: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.is_empty() || lower == "auto" || lower == "-1" {
        return "Auto".into();
    }
    if matches!(lower.as_str(), "off" | "disabled" | "0" | "0.0" | "0.00") {
        return "0.00".into();
    }
    let replaced = trimmed.replace(',', ".");
    let Ok(v) = replaced.parse::<f64>() else {
        return "Auto".into();
    };
    if v < 0.0 {
        return "Auto".into();
    }
    let has_dot = replaced.contains('.');
    let norm = if has_dot && v <= 1.0 { v } else { v / 100.0 };
    format!("{:.2}", norm.clamp(0.0, 1.0))
}

pub fn read_ini_value(path: &Path, section: &str, key: &str, default: &str) -> String {
    let Ok(raw_text) = fs::read_to_string(path) else {
        return default.to_string();
    };
    let text = raw_text.strip_prefix('\u{feff}').unwrap_or(&raw_text);
    let mut in_sec = false;
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_sec = line[1..line.len() - 1]
                .trim()
                .eq_ignore_ascii_case(section);
            continue;
        }
        if in_sec {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    return v.trim().to_string();
                }
            }
        }
    }
    default.to_string()
}

pub fn write_ini_values(path: &Path, section: &str, kvs: &[(&str, String)]) -> Result<(), String> {
    if kvs.is_empty() {
        return Ok(());
    }
    if crate::core::scanner::is_excluded_path(path) {
        return Err("Access to this path is restricted.".into());
    }

    let existing = fs::read_to_string(path).unwrap_or_default();
    let updated = apply_ini_edits(&existing, section, kvs);

    // Try direct write first; fallback to elevated copy if folder requires UAC
    if fs::write(path, &updated).is_ok() {
        return Ok(());
    }

    let tmp_path = std::env::temp_dir().join(format!(
        "noexcuse_ini_{}_{}.tmp",
        std::process::id(),
        chrono::Local::now().timestamp_millis()
    ));
    fs::write(&tmp_path, &updated).map_err(|e| format!("Failed to stage INI temp file: {e}"))?;

    let ps_cmd = format!(
        "Copy-Item -LiteralPath {} -Destination {} -Force; if ($?) {{ exit 0 }} else {{ exit 1 }}",
        ps_single_quote(&tmp_path.to_string_lossy()),
        ps_single_quote(&path.to_string_lossy()),
    );
    let rc = run_elevated_powershell(&ps_cmd);
    let _ = fs::remove_file(&tmp_path);
    match rc {
        Ok(0) => Ok(()),
        Ok(code) => Err(format!("UAC copy failed (exit code {code})")),
        Err(e) => Err(e),
    }
}

fn apply_ini_edits(existing: &str, section: &str, kvs: &[(&str, String)]) -> String {
    let clean = existing.strip_prefix('\u{feff}').unwrap_or(existing);
    let mut lines: Vec<String> = if clean.is_empty() {
        Vec::new()
    } else {
        clean.lines().map(|l| l.to_string()).collect()
    };

    let mut sec_start: Option<usize> = None;
    let mut sec_end: usize = lines.len();

    for (idx, raw) in lines.iter().enumerate() {
        let t = raw.trim().trim_start_matches('\u{feff}');
        if t.starts_with('[') && t.ends_with(']') {
            if sec_start.is_some() {
                sec_end = idx;
                break;
            }
            if t[1..t.len() - 1].trim().eq_ignore_ascii_case(section) {
                sec_start = Some(idx);
            }
        }
    }

    if let Some(start) = sec_start {
        let mut insert_at = sec_end;
        for (k, v) in kvs {
            let mut replaced = false;
            for line in lines.iter_mut().take(insert_at).skip(start + 1) {
                let t = line.trim();
                if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
                    continue;
                }
                if let Some((ek, _)) = t.split_once('=') {
                    if ek.trim().eq_ignore_ascii_case(k) {
                        *line = format!("{k}={v}");
                        replaced = true;
                        break;
                    }
                }
            }
            if !replaced {
                lines.insert(insert_at, format!("{k}={v}"));
                insert_at += 1;
            }
        }
    } else {
        if !lines.is_empty() && !lines.last().map(|l| l.is_empty()).unwrap_or(true) {
            lines.push(String::new());
        }
        lines.push(format!("[{section}]"));
        for (k, v) in kvs {
            lines.push(format!("{k}={v}"));
        }
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

pub fn load_game_configs(dll_dir: &Path) -> (FgConfig, SrConfig) {
    load_game_configs_for_mode(dll_dir, false)
}

pub fn opti_fg_ini_dirs(dll_dir: &Path) -> Vec<std::path::PathBuf> {
    let base = dll_dir
        .join("OptiScaler")
        .join("custom")
        .join("NoExcuse-FG");
    let mut dirs = Vec::new();
    for sub in ["ffx_fg", "dlssg"] {
        let d = base.join(sub);
        if d.is_dir() {
            dirs.push(d);
        }
    }
    dirs
}

pub fn opti_sr_ini_dir(dll_dir: &Path) -> Option<std::path::PathBuf> {
    let d = dll_dir
        .join("OptiScaler")
        .join("custom")
        .join("NoExcuse-SR")
        .join("ffx");
    if d.is_dir() {
        Some(d)
    } else {
        None
    }
}

pub fn load_game_configs_for_mode(dll_dir: &Path, opti_mode: bool) -> (FgConfig, SrConfig) {
    let fg_ini = if opti_mode {
        let opti_dirs = opti_fg_ini_dirs(dll_dir);
        opti_dirs
            .iter()
            .map(|d| d.join("rdna3_mlfg.ini"))
            .find(|p| p.is_file())
            .unwrap_or_else(|| dll_dir.join("rdna3_mlfg.ini"))
    } else {
        dll_dir.join("rdna3_mlfg.ini")
    };
    let sr_ini = if opti_mode {
        opti_sr_ini_dir(dll_dir)
            .map(|d| d.join("noexcuse_sr.ini"))
            .filter(|p| p.is_file())
            .unwrap_or_else(|| dll_dir.join("noexcuse_sr.ini"))
    } else {
        dll_dir.join("noexcuse_sr.ini")
    };

    let mode = normalize_fg_mode(&read_ini_value(&fg_ini, "Settings", "FrameGenMode", "DFG"));

    let parsed_mult = read_ini_value(&fg_ini, "Settings", "FrameGenMultiplier", "2")
        .parse::<i32>()
        .unwrap_or(2)
        .clamp(2, 6);
    let multiplier = match mode.as_str() {
        "2x" => 2,
        "3x" => 3,
        "4x" => 4,
        "5x" => 5,
        "6x" => 6,
        _ => parsed_mult,
    };

    let vrr_mode = match read_ini_value(&fg_ini, "Settings", "AutoVrrCap", "1")
        .to_ascii_lowercase()
        .as_str()
    {
        "2" | "off" | "uncapped" | "none" => 2,
        "0" | "false" | "manual" => 0,
        _ => 1,
    };

    let disable_hudless = match read_ini_value(&fg_ini, "Settings", "DisableHudless", "0")
        .to_ascii_lowercase()
        .as_str()
    {
        "1" | "true" | "on" | "force" => 1,
        "2" | "off" | "never" | "keep" => 2,
        _ => 0,
    };

    let rdna2_int8 = match read_ini_value(&fg_ini, "Settings", "RDNA2Int8", "3")
        .to_ascii_lowercase()
        .as_str()
    {
        "0" | "false" | "native" | "fp16" => 0,
        "1" | "true" | "dyn" | "dynamic" | "quality" => 1,
        "2" | "static" | "hybrid" | "balanced" => 2,
        _ => 3,
    };

    let mut neural_scale: i32 = read_ini_value(&fg_ini, "Settings", "NeuralScale", "0")
        .parse()
        .unwrap_or(0);
    if !matches!(neural_scale, 50 | 75 | 100) {
        neural_scale = 0;
    }

    let parse_bool = |k: &str, def: &str| {
        let v = read_ini_value(&fg_ini, "Settings", k, def);
        v.parse::<i32>().unwrap_or(0) != 0 || v.eq_ignore_ascii_case("true")
    };

    let qc_raw = {
        let primary = read_ini_value(&fg_ini, "Settings", "QueueCut", "");
        if primary.is_empty() {
            read_ini_value(&fg_ini, "Settings", "NoExcuseLL", "Auto")
        } else {
            primary
        }
    };

    let fg = FgConfig {
        mode,
        multiplier,
        vrr_mode,
        manual_hz: read_ini_value(&fg_ini, "Settings", "ManualVrrHz", "144")
            .parse()
            .unwrap_or(144)
            .clamp(30, 600),
        dfg_adaptive: parse_bool("DfgAdaptive", "1"),
        dfg_auto: parse_bool("DfgAuto", "1"),
        dfg_target: read_ini_value(&fg_ini, "Settings", "DfgTargetFps", "180")
            .parse()
            .unwrap_or(180)
            .clamp(40, 600),
        target_base_fps: read_ini_value(&fg_ini, "Settings", "TargetBaseFps", "0")
            .parse()
            .unwrap_or(0)
            .clamp(0, 360),
        queue_cut: normalize_queue_cut(&qc_raw),
        upgrade_fsr31: parse_bool("UpgradeFsr31", "1"),
        depth_aware: parse_bool("DepthAwareMfg", "0"),
        fg_guard: parse_bool("FgGuardMfg", "0"),
        anti_ghost_mfg: parse_bool("AntiGhostMfg", "0"),
        high_prio_present_queue: parse_bool("HighPriorityPresentQueue", "1"),
        tear_free: parse_bool("TearFree", "0"),
        hud_fix: parse_bool("HudFix", "1"),
        theme: read_ini_value(&fg_ini, "Settings", "OverlayTheme", "vice"),
        rdna2_int8,
        neural_scale,
        telemetry: parse_bool("Telemetry", "1"),
        block_input: parse_bool("BlockInputInMenu", "1"),
        disable_hudless,
        menu_key: read_ini_value(&fg_ini, "Settings", "MenuKey", "Home"),
        fps_counter: parse_bool("FpsCounter", "0"),
        fps_counter_key: read_ini_value(&fg_ini, "Settings", "FpsCounterKey", "PageUp"),
    };

    let sr = SrConfig {
        mode: normalize_sr_mode(&read_ini_value(&sr_ini, "NoExcuseSR", "Mode", "FSR4+")),
        sharpness: normalize_sr_sharpness(&read_ini_value(
            &sr_ini,
            "NoExcuseSR",
            "Sharpness",
            "Auto",
        )),
    };

    (fg, sr)
}

#[cfg(test)]
pub fn save_fg_config(dll_dir: &Path, fg: &FgConfig) -> Result<(), String> {
    save_fg_config_for_mode(dll_dir, fg, false)
}

pub fn save_fg_config_for_mode(
    dll_dir: &Path,
    fg: &FgConfig,
    opti_mode: bool,
) -> Result<(), String> {
    let b = |v: bool| if v { "1".to_string() } else { "0".to_string() };
    let norm_mode = normalize_fg_mode(&fg.mode);
    let (ini_mode, synced_mult) = match norm_mode.as_str() {
        "2x" => ("2".to_string(), 2),
        "3x" => ("3".to_string(), 3),
        "4x" => ("4".to_string(), 4),
        "5x" => ("5".to_string(), 5),
        "6x" => ("6".to_string(), 6),
        _ => ("DFG".to_string(), fg.multiplier.clamp(2, 6)),
    };
    let kvs: Vec<(&str, String)> = vec![
        ("ConfigVersion", "160".to_string()),
        ("FrameGenMode", ini_mode),
        ("FrameGenMultiplier", synced_mult.to_string()),
        ("AutoVrrCap", fg.vrr_mode.clamp(0, 2).to_string()),
        ("ManualVrrHz", fg.manual_hz.clamp(30, 600).to_string()),
        ("DfgAdaptive", b(fg.dfg_adaptive)),
        ("DfgAuto", b(fg.dfg_auto)),
        ("DfgTargetFps", fg.dfg_target.clamp(40, 600).to_string()),
        ("TargetBaseFps", fg.target_base_fps.clamp(0, 360).to_string()),
        ("QueueCut", normalize_queue_cut(&fg.queue_cut)),
        ("UpgradeFsr31", b(fg.upgrade_fsr31)),
        ("DepthAwareMfg", b(fg.depth_aware)),
        ("FgGuardMfg", b(fg.fg_guard)),
        ("AntiGhostMfg", b(fg.anti_ghost_mfg)),
        ("HighPriorityPresentQueue", b(fg.high_prio_present_queue)),
        ("TearFree", b(fg.tear_free)),
        ("HudFix", b(fg.hud_fix)),
        ("OverlayTheme", fg.theme.clone()),
        ("RDNA2Int8", fg.rdna2_int8.clamp(0, 3).to_string()),
        ("NeuralScale", fg.neural_scale.to_string()),
        ("Telemetry", b(fg.telemetry)),
        ("BlockInputInMenu", b(fg.block_input)),
        ("DisableHudless", fg.disable_hudless.clamp(0, 2).to_string()),
        ("MenuKey", fg.menu_key.clone()),
        ("FpsCounter", b(fg.fps_counter)),
        ("FpsCounterKey", fg.fps_counter_key.clone()),
    ];
    if opti_mode {
        let opti_dirs = opti_fg_ini_dirs(dll_dir);
        if !opti_dirs.is_empty() {
            for d in opti_dirs {
                write_ini_values(&d.join("rdna3_mlfg.ini"), "Settings", &kvs)?;
            }
            return Ok(());
        }
    }
    let fg_ini = dll_dir.join("rdna3_mlfg.ini");
    write_ini_values(&fg_ini, "Settings", &kvs)
}

#[cfg(test)]
pub fn save_sr_config(dll_dir: &Path, sr: &SrConfig) -> Result<(), String> {
    save_sr_config_for_mode(dll_dir, sr, false)
}

pub fn save_sr_config_for_mode(
    dll_dir: &Path,
    sr: &SrConfig,
    opti_mode: bool,
) -> Result<(), String> {
    let kvs: Vec<(&str, String)> = vec![
        ("Mode", normalize_sr_mode(&sr.mode)),
        ("Sharpness", normalize_sr_sharpness(&sr.sharpness)),
    ];
    if opti_mode {
        if let Some(d) = opti_sr_ini_dir(dll_dir) {
            return write_ini_values(&d.join("noexcuse_sr.ini"), "NoExcuseSR", &kvs);
        }
    }
    let sr_ini = dll_dir.join("noexcuse_sr.ini");
    write_ini_values(&sr_ini, "NoExcuseSR", &kvs)
}

pub fn ps_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

#[cfg(windows)]
pub fn run_elevated_powershell(ps_command: &str) -> Result<u32, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = "powershell.exe\0".encode_utf16().collect();
    let params_str = format!(
        "-NoProfile -ExecutionPolicy Bypass -Command \"{}\"",
        ps_command.replace('"', "\\\"")
    );
    let params: Vec<u16> = params_str.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.nShow = SW_SHOWNORMAL;

        if ShellExecuteExW(&mut sei) == 0 {
            return Err("UAC prompt cancelled or failed to launch.".into());
        }
        if sei.hProcess.is_null() {
            return Ok(0);
        }
        let wait = WaitForSingleObject(sei.hProcess, 600_000);
        let mut exit_code = 1u32;
        if wait == WAIT_OBJECT_0 {
            GetExitCodeProcess(sei.hProcess, &mut exit_code);
        }
        CloseHandle(sei.hProcess);
        Ok(exit_code)
    }
}

#[cfg(not(windows))]
pub fn run_elevated_powershell(_ps_command: &str) -> Result<u32, String> {
    Err("Elevated PowerShell is Windows-only".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn make_temp_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "noexcuse_ini_test_{label}_{}_{}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn default_fg_config_matches_wrapper() {
        let fg = FgConfig::default();
        assert_eq!(fg.mode, "DFG");
        assert_eq!(fg.multiplier, 2);
        assert!(fg.dfg_adaptive);
        assert_eq!(fg.queue_cut, "Auto");
        assert!(fg.upgrade_fsr31);
        assert_eq!(fg.target_base_fps, 0);
        assert!(fg.hud_fix);
    }

    #[test]
    fn bom_handling_reads_and_updates_without_duplicating_sections() {
        let dir = make_temp_dir("bom");
        let fg_ini = dir.join("rdna3_mlfg.ini");
        let sr_ini = dir.join("noexcuse_sr.ini");

        fs::write(&fg_ini, "\u{feff}[Settings]\r\nFrameGenMode=5\r\nHudFix=0\r\n").unwrap();
        fs::write(&sr_ini, "\u{feff}[NoExcuseSR]\r\nMode=FSR4- Lite\r\nSharpness=0.65\r\n").unwrap();

        assert_eq!(read_ini_value(&fg_ini, "Settings", "FrameGenMode", "DFG"), "5");
        assert_eq!(read_ini_value(&sr_ini, "NoExcuseSR", "Mode", "FSR4+"), "FSR4- Lite");

        let (mut fg, sr) = load_game_configs(&dir);
        assert_eq!(fg.mode, "5x");
        assert_eq!(fg.multiplier, 5);
        assert!(!fg.hud_fix);
        assert_eq!(sr.mode, "FSR4- Lite");
        assert_eq!(sr.sharpness, "0.65");

        fg.hud_fix = true;
        save_fg_config(&dir, &fg).unwrap();
        let raw_fg = fs::read_to_string(&fg_ini).unwrap();
        assert_eq!(raw_fg.matches("[Settings]").count(), 1);
        assert!(!raw_fg.starts_with('\u{feff}'));
        assert_eq!(read_ini_value(&fg_ini, "Settings", "HudFix", "0"), "1");
        assert_eq!(read_ini_value(&fg_ini, "Settings", "ConfigVersion", ""), "160");

        save_sr_config(&dir, &sr).unwrap();
        let raw_sr = fs::read_to_string(&sr_ini).unwrap();
        assert_eq!(raw_sr.matches("[NoExcuseSR]").count(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fg_mode_and_multiplier_round_trip() {
        let dir = make_temp_dir("modes");
        for (input_mode, expected_ini_mode, expected_loaded_mode, expected_mult) in [
            ("2", "2", "2x", 2),
            ("2x", "2", "2x", 2),
            ("3x", "3", "3x", 3),
            ("4x", "4", "4x", 4),
            ("5x", "5", "5x", 5),
            ("6x", "6", "6x", 6),
        ] {
            let fg = FgConfig {
                mode: input_mode.to_string(),
                multiplier: 2, // intentionally mismatched to verify sync
                ..FgConfig::default()
            };
            save_fg_config(&dir, &fg).unwrap();
            let fg_ini = dir.join("rdna3_mlfg.ini");
            assert_eq!(read_ini_value(&fg_ini, "Settings", "ConfigVersion", ""), "160");
            assert_eq!(read_ini_value(&fg_ini, "Settings", "FrameGenMode", ""), expected_ini_mode);
            assert_eq!(
                read_ini_value(&fg_ini, "Settings", "FrameGenMultiplier", ""),
                expected_mult.to_string()
            );
            let (loaded, _) = load_game_configs(&dir);
            assert_eq!(loaded.mode, expected_loaded_mode);
            assert_eq!(loaded.multiplier, expected_mult);
        }

        // DFG mode preserves clamped multiplier
        let fg_dfg = FgConfig {
            mode: "auto".to_string(),
            multiplier: 4,
            ..FgConfig::default()
        };
        save_fg_config(&dir, &fg_dfg).unwrap();
        let fg_ini = dir.join("rdna3_mlfg.ini");
        assert_eq!(read_ini_value(&fg_ini, "Settings", "FrameGenMode", ""), "DFG");
        assert_eq!(read_ini_value(&fg_ini, "Settings", "FrameGenMultiplier", ""), "4");
        let (loaded, _) = load_game_configs(&dir);
        assert_eq!(loaded.mode, "DFG");
        assert_eq!(loaded.multiplier, 4);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn manual_hz_and_dfg_target_clamped_to_600() {
        let dir = make_temp_dir("clamp600");
        let fg = FgConfig {
            manual_hz: 600,
            dfg_target: 600,
            ..FgConfig::default()
        };
        save_fg_config(&dir, &fg).unwrap();
        let (loaded, _) = load_game_configs(&dir);
        assert_eq!(loaded.manual_hz, 600);
        assert_eq!(loaded.dfg_target, 600);

        let fg_over = FgConfig {
            manual_hz: 999,
            dfg_target: 850,
            ..FgConfig::default()
        };
        save_fg_config(&dir, &fg_over).unwrap();
        let (loaded_over, _) = load_game_configs(&dir);
        assert_eq!(loaded_over.manual_hz, 600);
        assert_eq!(loaded_over.dfg_target, 600);

        // Also verify load-time clamping from external INI values
        let fg_ini = dir.join("rdna3_mlfg.ini");
        fs::write(&fg_ini, "[Settings]\r\nManualVrrHz=10\r\nDfgTargetFps=750\r\n").unwrap();
        let (loaded_ext, _) = load_game_configs(&dir);
        assert_eq!(loaded_ext.manual_hz, 30);
        assert_eq!(loaded_ext.dfg_target, 600);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sr_sharpness_and_mode_normalization() {
        assert_eq!(normalize_sr_sharpness("Auto"), "Auto");
        assert_eq!(normalize_sr_sharpness(""), "Auto");
        assert_eq!(normalize_sr_sharpness("-1"), "Auto");
        assert_eq!(normalize_sr_sharpness("0.10"), "0.10");
        assert_eq!(normalize_sr_sharpness("0.75"), "0.75");
        assert_eq!(normalize_sr_sharpness("1.00"), "1.00");
        assert_eq!(normalize_sr_sharpness("80"), "0.80");
        assert_eq!(normalize_sr_sharpness("0"), "0.00");
        assert_eq!(normalize_sr_mode("FSR4-"), "FSR4-");
        assert_eq!(normalize_sr_mode("lite"), "FSR4- Lite");
        assert_eq!(normalize_sr_mode("unknown"), "FSR4+");
    }

    #[test]
    fn optiscaler_mode_ini_load_and_save_targets_plugin_subdirs() {
        let dir = make_temp_dir("opti_ini");
        let ffx_fg = dir.join("OptiScaler\\custom\\NoExcuse-FG\\ffx_fg");
        let dlssg = dir.join("OptiScaler\\custom\\NoExcuse-FG\\dlssg");
        let ffx_sr = dir.join("OptiScaler\\custom\\NoExcuse-SR\\ffx");
        fs::create_dir_all(&ffx_fg).unwrap();
        fs::create_dir_all(&dlssg).unwrap();
        fs::create_dir_all(&ffx_sr).unwrap();

        let fg = FgConfig {
            mode: "4x".into(),
            multiplier: 4,
            ..FgConfig::default()
        };
        let sr = SrConfig {
            mode: "FSR4-".into(),
            sharpness: "0.40".into(),
        };
        save_fg_config_for_mode(&dir, &fg, true).unwrap();
        save_sr_config_for_mode(&dir, &sr, true).unwrap();

        assert!(ffx_fg.join("rdna3_mlfg.ini").is_file());
        assert!(dlssg.join("rdna3_mlfg.ini").is_file());
        assert!(ffx_sr.join("noexcuse_sr.ini").is_file());
        assert!(!dir.join("rdna3_mlfg.ini").is_file());
        assert!(!dir.join("noexcuse_sr.ini").is_file());

        let (loaded_fg, loaded_sr) = load_game_configs_for_mode(&dir, true);
        assert_eq!(loaded_fg.mode, "4x");
        assert_eq!(loaded_fg.multiplier, 4);
        assert_eq!(loaded_sr.mode, "FSR4-");
        assert_eq!(loaded_sr.sharpness, "0.40");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn v170_dfg_adaptive_queuecut_upgrade_fsr31_and_base_fps_round_trip() {
        let dir = make_temp_dir("v170");
        let fg_ini = dir.join("rdna3_mlfg.ini");

        // Legacy NoExcuseLL fallback + numeric QueueCut + clamping
        fs::write(
            &fg_ini,
            "[Settings]\r\nFrameGenMode=AUTO\r\nDfgAdaptive=0\r\nNoExcuseLL=3\r\nUpgradeFsr31=0\r\nTargetBaseFps=500\r\n",
        )
        .unwrap();
        let (loaded, _) = load_game_configs(&dir);
        assert_eq!(loaded.mode, "DFG");
        assert!(!loaded.dfg_adaptive);
        assert_eq!(loaded.queue_cut, "Aggressive");
        assert!(!loaded.upgrade_fsr31);
        assert_eq!(loaded.target_base_fps, 360);

        // Save back and verify canonical INI keys and ConfigVersion=160
        let fg = FgConfig {
            dfg_adaptive: true,
            queue_cut: "conservative".into(),
            upgrade_fsr31: true,
            target_base_fps: 90,
            ..FgConfig::default()
        };
        save_fg_config(&dir, &fg).unwrap();
        assert_eq!(read_ini_value(&fg_ini, "Settings", "ConfigVersion", ""), "160");
        assert_eq!(read_ini_value(&fg_ini, "Settings", "DfgAdaptive", ""), "1");
        assert_eq!(read_ini_value(&fg_ini, "Settings", "QueueCut", ""), "Conservative");
        assert_eq!(read_ini_value(&fg_ini, "Settings", "UpgradeFsr31", ""), "1");
        assert_eq!(read_ini_value(&fg_ini, "Settings", "TargetBaseFps", ""), "90");

        let (reloaded, _) = load_game_configs(&dir);
        assert!(reloaded.dfg_adaptive);
        assert_eq!(reloaded.queue_cut, "Conservative");
        assert!(reloaded.upgrade_fsr31);
        assert_eq!(reloaded.target_base_fps, 90);

        // Normalization edge cases
        assert_eq!(normalize_queue_cut("0"), "Off");
        assert_eq!(normalize_queue_cut("OFF"), "Off");
        assert_eq!(normalize_queue_cut("1"), "Auto");
        assert_eq!(normalize_queue_cut("2"), "Conservative");
        assert_eq!(normalize_queue_cut("3"), "Aggressive");
        assert_eq!(normalize_queue_cut("invalid"), "Auto");

        let _ = fs::remove_dir_all(&dir);
    }
}
