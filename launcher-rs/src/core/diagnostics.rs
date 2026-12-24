use crate::config::{AppPaths, AppSettings};
use crate::core::scanner::{compare_semver, is_excluded_path, GameEntry};
use crate::core::updater::find_best_cached_package;
use crate::gpu::GpuInfo;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[derive(Debug, Clone, Default)]
pub struct DirStat {
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Default)]
pub struct CacheInfo {
    pub packages: DirStat,
    pub fg_cache: DirStat,
    pub sr_cache: DirStat,
    pub covers: DirStat,
    pub launcher_log: DirStat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheTarget {
    PackagesOld,
    PackagesAll,
    FgCache,
    SrCache,
    Covers,
    LauncherLog,
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn fg_cache_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("RDNA3-MLFG"))
}

fn sr_cache_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("FSR412_RDNA3_Opt"))
}

pub fn compute_dir_stats(path: &Path) -> DirStat {
    if is_excluded_path(path) || !path.exists() {
        return DirStat::default();
    }
    if path.is_file() {
        let len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        return DirStat {
            bytes: len,
            files: 1,
        };
    }

    let mut stat = DirStat {
        bytes: 0,
        files: 0,
    };
    let mut stack = vec![path.to_path_buf()];
    while let Some(cur) = stack.pop() {
        if is_excluded_path(&cur) {
            continue;
        }
        let Ok(rd) = fs::read_dir(&cur) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if is_excluded_path(&p) {
                continue;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(p);
            } else if ft.is_file() {
                stat.files += 1;
                if let Ok(md) = entry.metadata() {
                    stat.bytes += md.len();
                }
            }
        }
    }
    stat
}

pub fn compute_cache_info(paths: &AppPaths) -> CacheInfo {
    let packages = compute_dir_stats(&paths.packages_dir);
    let fg_cache = fg_cache_dir()
        .map(|p| compute_dir_stats(&p))
        .unwrap_or_default();
    let sr_cache = sr_cache_dir()
        .map(|p| compute_dir_stats(&p))
        .unwrap_or_default();
    let covers = compute_dir_stats(&paths.covers_dir);
    let launcher_log = compute_dir_stats(&paths.log_path);
    CacheInfo {
        packages,
        fg_cache,
        sr_cache,
        covers,
        launcher_log,
    }
}

pub fn clear_cache_target(paths: &AppPaths, target: CacheTarget) -> Result<CacheInfo, String> {
    fn rm_file(p: &Path, errors: &mut Vec<String>) {
        if let Err(e) = fs::remove_file(p) {
            if e.kind() != std::io::ErrorKind::NotFound {
                errors.push(format!("{}: {e}", p.display()));
            }
        }
    }
    fn rm_dir(p: &Path, errors: &mut Vec<String>) {
        if let Err(e) = fs::remove_dir_all(p) {
            if e.kind() != std::io::ErrorKind::NotFound {
                errors.push(format!("{}: {e}", p.display()));
            }
        }
    }

    let mut errors: Vec<String> = Vec::new();

    match target {
        CacheTarget::PackagesOld => {
            for comp in ["fg", "sr"] {
                let best_tag = find_best_cached_package(&paths.packages_dir, comp)
                    .map(|(tag, _)| tag)
                    .unwrap_or_default();
                let comp_dir = paths.packages_dir.join(comp);
                if let Ok(rd) = fs::read_dir(&comp_dir) {
                    for e in rd.flatten() {
                        let p = e.path();
                        if is_excluded_path(&p) {
                            continue;
                        }
                        if p.is_file() {
                            let is_zip = p
                                .extension()
                                .and_then(|s| s.to_str())
                                .map(|s| s.eq_ignore_ascii_case("zip"))
                                .unwrap_or(false);
                            if is_zip {
                                rm_file(&p, &mut errors);
                            }
                            continue;
                        }
                        if !p.is_dir() {
                            continue;
                        }
                        let tag = p
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("");
                        if !best_tag.is_empty() && tag != best_tag {
                            rm_dir(&p, &mut errors);
                        }
                    }
                }
            }
            // Prune old cached launcher setup versions (keep latest tag only)
            let ln_dir = paths.packages_dir.join("launcher");
            if let Ok(rd) = fs::read_dir(&ln_dir) {
                let mut best_tag = String::new();
                let mut entries = Vec::new();
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() && !is_excluded_path(&p) {
                        let tag = p
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_string();
                        if best_tag.is_empty() || compare_semver(&tag, &best_tag) > 0 {
                            best_tag = tag.clone();
                        }
                        entries.push((tag, p));
                    }
                }
                for (tag, p) in entries {
                    if !best_tag.is_empty() && tag != best_tag {
                        rm_dir(&p, &mut errors);
                    }
                }
            }
        }
        CacheTarget::PackagesAll => {
            if !is_excluded_path(&paths.packages_dir) && paths.packages_dir.exists() {
                rm_dir(&paths.packages_dir, &mut errors);
                let _ = fs::create_dir_all(&paths.packages_dir);
            }
        }
        CacheTarget::FgCache => {
            if let Some(p) = fg_cache_dir() {
                if !is_excluded_path(&p) && p.exists() {
                    rm_dir(&p, &mut errors);
                }
            }
        }
        CacheTarget::SrCache => {
            if let Some(p) = sr_cache_dir() {
                if !is_excluded_path(&p) && p.exists() {
                    rm_dir(&p, &mut errors);
                }
            }
        }
        CacheTarget::Covers => {
            if let Ok(rd) = fs::read_dir(&paths.covers_dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if !p.is_file() || is_excluded_path(&p) {
                        continue;
                    }
                    let name = p
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    // Always preserve user custom covers & heroes
                    if name.starts_with("custom_") {
                        continue;
                    }
                    rm_file(&p, &mut errors);
                }
            }
        }
        CacheTarget::LauncherLog => {
            rm_file(&paths.log_path, &mut errors);
            let old_log = paths.log_path.with_extension("log.old");
            rm_file(&old_log, &mut errors);
        }
    }

    if !errors.is_empty() {
        return Err(format!(
            "Failed to delete some files (they may be locked or in use): {}",
            errors.join("; ")
        ));
    }

    Ok(compute_cache_info(paths))
}

fn add_file_to_zip<W: Write + std::io::Seek>(
    zip: &mut ZipWriter<W>,
    src: &Path,
    archive_name: &str,
    opts: SimpleFileOptions,
) {
    use std::io::{Seek, SeekFrom};
    const MAX_LOG_BYTES: u64 = 8 * 1024 * 1024;
    if is_excluded_path(src) || !src.is_file() {
        return;
    }
    let Ok(mut f) = File::open(src) else {
        return;
    };
    // Cap individual log files at the latest (tail) 8 MB to keep support bundles crisp and shareable
    if let Ok(md) = f.metadata() {
        let len = md.len();
        if len > MAX_LOG_BYTES {
            let _ = f.seek(SeekFrom::Start(len - MAX_LOG_BYTES));
        }
    }
    let mut buf = Vec::new();
    if f.take(MAX_LOG_BYTES).read_to_end(&mut buf).is_err() {
        return;
    }
    if zip.start_file(archive_name, opts).is_ok() {
        let _ = zip.write_all(&buf);
    }
}

pub fn create_support_bundle(
    paths: &AppPaths,
    settings: &AppSettings,
    gpu_info: &GpuInfo,
    games: &[GameEntry],
    filter_game_id: Option<&str>,
) -> Result<(PathBuf, u64), String> {
    let diag_dir = paths.data_dir.join("diagnostics");
    fs::create_dir_all(&diag_dir).map_err(|e| format!("Failed to create diagnostics dir: {e}"))?;

    let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let zip_name = format!("NoExcuse_Diag_{ts}.zip");
    let zip_path = diag_dir.join(&zip_name);

    let file = File::create(&zip_path).map_err(|e| format!("Failed to create ZIP: {e}"))?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let win_ver = get_windows_version_string();
    let mut report = String::new();
    report.push_str("NoExcuse Launcher Diagnostic Report\r\n");
    report.push_str(&format!(
        "Launcher Version: v{} (Native Rust / iced)\r\n",
        env!("CARGO_PKG_VERSION")
    ));
    report.push_str(&format!("Generated: {}\r\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S")));
    report.push_str(&format!("Windows: {win_ver}\r\n"));
    report.push_str(&format!(
        "GPU: {} (0x{:04X}:0x{:04X}, RDNA4={})\r\n",
        gpu_info.name, gpu_info.vendor_id, gpu_info.device_id, gpu_info.is_rdna4
    ));
    report.push_str(&format!("Total Detected Games: {}\r\n\r\n", games.len()));
    report.push_str("Games Detected:\r\n");

    for g in games {
        let proxy_tag = if g.fg_proxy_dll.is_empty() {
            String::new()
        } else {
            format!(" (proxy={})", g.fg_proxy_dll)
        };
        let opti_tag = if g.has_optiscaler || (!g.optiscaler_status.is_empty() && g.optiscaler_status != "none") {
            let host = if g.optiscaler_proxy_dll.is_empty() {
                "-"
            } else {
                g.optiscaler_proxy_dll.as_str()
            };
            format!(
                " Opti[{}|{}](FG={},SR={})",
                if g.optiscaler_status.is_empty() {
                    "v10"
                } else {
                    g.optiscaler_status.as_str()
                },
                host,
                if g.opti_fg_installed { g.opti_fg_version.as_str() } else { "none" },
                if g.opti_sr_installed { g.opti_sr_version.as_str() } else { "none" },
            )
        } else {
            String::new()
        };
        report.push_str(&format!(
            "  - {} [{} | {}] FG={}{} SR={}{} ABI={} Backup(FG={},SR={},Mono={}) AC={}\r\n",
            g.name,
            g.source,
            g.layout,
            if g.fg_installed { g.fg_version.as_str() } else { "none" },
            proxy_tag,
            if g.sr_installed { g.sr_version.as_str() } else { "none" },
            opti_tag,
            g.abi_status,
            if g.has_fg_backup { 1 } else { 0 },
            if g.has_sr_backup { 1 } else { 0 },
            if g.has_mono_backup { 1 } else { 0 },
            if g.anti_cheat_detected {
                g.anti_cheat_vendors.join("+")
            } else {
                "none".to_string()
            },
        ));

        let include = match filter_game_id {
            Some(fid) => g.id == fid,
            None => {
                g.fg_installed
                    || g.sr_installed
                    || g.opti_fg_installed
                    || g.opti_sr_installed
                    || g.has_optiscaler
            }
        };
        if include {
            let ddir = PathBuf::from(&g.dll_dir);
            let prefix = format!("game_{}", g.id);
            add_file_to_zip(&mut zip, &ddir.join("rdna3_mlfg.ini"), &format!("{prefix}/rdna3_mlfg.ini"), opts);
            add_file_to_zip(&mut zip, &ddir.join("noexcuse_sr.ini"), &format!("{prefix}/noexcuse_sr.ini"), opts);
            add_file_to_zip(&mut zip, &ddir.join("rdna_mlfg.log"), &format!("{prefix}/rdna_mlfg.log"), opts);
            add_file_to_zip(&mut zip, &ddir.join("fsr412_rdna3_opt.log"), &format!("{prefix}/fsr412_rdna3_opt.log"), opts);
            // OptiScaler host & custom plugin logs/configs
            add_file_to_zip(&mut zip, &ddir.join("OptiScaler.ini"), &format!("{prefix}/OptiScaler.ini"), opts);
            add_file_to_zip(&mut zip, &ddir.join("OptiScaler.log"), &format!("{prefix}/OptiScaler.log"), opts);
            let opti_fg_ffx = ddir.join("OptiScaler\\custom\\NoExcuse-FG\\ffx_fg");
            let opti_fg_dlssg = ddir.join("OptiScaler\\custom\\NoExcuse-FG\\dlssg");
            let opti_sr_ffx = ddir.join("OptiScaler\\custom\\NoExcuse-SR\\ffx");
            add_file_to_zip(&mut zip, &opti_fg_ffx.join("rdna3_mlfg.ini"), &format!("{prefix}/opti_fg_ffx/rdna3_mlfg.ini"), opts);
            add_file_to_zip(&mut zip, &opti_fg_ffx.join("rdna_mlfg.log"), &format!("{prefix}/opti_fg_ffx/rdna_mlfg.log"), opts);
            add_file_to_zip(&mut zip, &opti_fg_dlssg.join("rdna3_mlfg.ini"), &format!("{prefix}/opti_fg_dlssg/rdna3_mlfg.ini"), opts);
            add_file_to_zip(&mut zip, &opti_fg_dlssg.join("rdna_mlfg.log"), &format!("{prefix}/opti_fg_dlssg/rdna_mlfg.log"), opts);
            add_file_to_zip(&mut zip, &opti_sr_ffx.join("noexcuse_sr.ini"), &format!("{prefix}/opti_sr_ffx/noexcuse_sr.ini"), opts);
            add_file_to_zip(&mut zip, &opti_sr_ffx.join("fsr412_rdna3_opt.log"), &format!("{prefix}/opti_sr_ffx/fsr412_rdna3_opt.log"), opts);
        }
    }

    zip.start_file("system_report.txt", opts)
        .map_err(|e| format!("ZIP write error: {e}"))?;
    zip.write_all(report.as_bytes())
        .map_err(|e| format!("ZIP write error: {e}"))?;

    if let Ok(settings_json) = serde_json::to_string_pretty(settings) {
        if zip.start_file("settings.json", opts).is_ok() {
            let _ = zip.write_all(settings_json.as_bytes());
        }
    }

    add_file_to_zip(&mut zip, &paths.log_path, "launcher.log", opts);
    if let Some(fg_dir) = fg_cache_dir() {
        add_file_to_zip(&mut zip, &fg_dir.join("last_run.log"), "fg_last_run.log", opts);
    }
    if let Some(sr_dir) = sr_cache_dir() {
        add_file_to_zip(
            &mut zip,
            &sr_dir.join("fsr412_rdna3_opt.log"),
            "sr_global.log",
            opts,
        );
    }

    zip.finish().map_err(|e| format!("ZIP finish error: {e}"))?;
    let size = fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);

    // Reveal the generated support bundle in Explorer
    #[cfg(all(windows, not(test)))]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", zip_path.display()))
            .spawn();
    }

    Ok((zip_path, size))
}

#[cfg(windows)]
pub fn get_run_at_startup() -> bool {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };

    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "NoExcuseLauncher\0".encode_utf16().collect();
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != ERROR_SUCCESS
        {
            return false;
        }
        let mut ty: u32 = 0;
        let mut sz: u32 = 0;
        let rc = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            std::ptr::null_mut(),
            &mut sz,
        );
        RegCloseKey(hkey);
        rc == ERROR_SUCCESS && sz > 2
    }
}

#[cfg(not(windows))]
pub fn get_run_at_startup() -> bool {
    false
}

#[cfg(windows)]
pub fn set_run_at_startup(enable: bool) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
    };

    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "NoExcuseLauncher\0".encode_utf16().collect();

    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        let open_rc = if enable {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut hkey,
                std::ptr::null_mut(),
            )
        } else {
            let rc = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            );
            if rc == ERROR_FILE_NOT_FOUND {
                return true;
            }
            rc
        };
        if open_rc != ERROR_SUCCESS {
            return false;
        }
        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let quoted = format!("\"{}\"", exe.display());
                let wide: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
                let byte_len = (wide.len() * std::mem::size_of::<u16>()) as u32;
                RegSetValueExW(
                    hkey,
                    val_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    byte_len,
                ) == ERROR_SUCCESS
            } else {
                false
            }
        } else {
            let rc = RegDeleteValueW(hkey, val_name.as_ptr());
            rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND
        };
        RegCloseKey(hkey);
        ok
    }
}

#[cfg(not(windows))]
pub fn set_run_at_startup(_enable: bool) -> bool {
    false
}

#[cfg(windows)]
pub fn get_windows_version_string() -> String {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    };

    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\0"
        .encode_utf16()
        .collect();
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey)
            != ERROR_SUCCESS
        {
            return "Windows".to_string();
        }
        let query = |name: &str| -> String {
            let wname: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let mut buf = [0u16; 256];
            let mut sz = (buf.len() * 2) as u32;
            let mut ty = 0u32;
            let rc = RegQueryValueExW(
                hkey,
                wname.as_ptr(),
                std::ptr::null(),
                &mut ty,
                buf.as_mut_ptr() as *mut u8,
                &mut sz,
            );
            if rc != ERROR_SUCCESS || sz < 2 {
                return String::new();
            }
            let len = (sz as usize / 2).min(buf.len());
            let s = String::from_utf16_lossy(&buf[..len]);
            s.trim_end_matches('\0').to_string()
        };
        let product = query("ProductName");
        let disp = query("DisplayVersion");
        let build = query("CurrentBuild");
        let ubr_build = build.parse::<u32>().unwrap_or(0);
        RegCloseKey(hkey);

        let fixed_product = if ubr_build >= 22000 && product.contains("Windows 10") {
            product.replace("Windows 10", "Windows 11")
        } else if product.is_empty() {
            "Windows".to_string()
        } else {
            product
        };
        format!("{fixed_product} {disp} (Build {build})").trim().to_string()
    }
}

#[cfg(not(windows))]
pub fn get_windows_version_string() -> String {
    "Non-Windows".to_string()
}

/// Copies a user-selected image to `covers/custom_<id>.<ext>` or `covers/custom_hero_<id>.<ext>`,
/// replacing any prior custom image extension for that game.
pub fn install_custom_artwork(
    covers_dir: &Path,
    game_id: &str,
    src_path: &Path,
    is_hero: bool,
) -> Result<PathBuf, String> {
    if is_excluded_path(src_path) || !src_path.is_file() {
        return Err("Invalid or restricted image path.".into());
    }
    if game_id.is_empty()
        || game_id.contains('/')
        || game_id.contains('\\')
        || game_id.contains("..")
    {
        return Err("Invalid game ID.".into());
    }
    // Validate the image decodes cleanly before modifying any existing artwork files
    image::open(src_path).map_err(|e| format!("Invalid or unsupported image file: {e}"))?;

    fs::create_dir_all(covers_dir).map_err(|e| format!("Failed to create covers dir: {e}"))?;

    let ext = src_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|e| matches!(e.as_str(), "jpg" | "jpeg" | "png" | "webp"))
        .unwrap_or_else(|| "png".to_string());

    let prefix = if is_hero {
        format!("custom_hero_{game_id}")
    } else {
        format!("custom_{game_id}")
    };

    let dst = covers_dir.join(format!("{prefix}.{ext}"));

    let same_path = |a: &Path, b: &Path| -> bool {
        match (fs::canonicalize(a), fs::canonicalize(b)) {
            (Ok(ca), Ok(cb)) => ca
                .to_string_lossy()
                .eq_ignore_ascii_case(&cb.to_string_lossy()),
            _ => a
                .to_string_lossy()
                .eq_ignore_ascii_case(&b.to_string_lossy()),
        }
    };

    if same_path(src_path, &dst) {
        return Ok(dst);
    }

    for old_ext in ["jpg", "jpeg", "png", "webp"] {
        let cand = covers_dir.join(format!("{prefix}.{old_ext}"));
        if !same_path(src_path, &cand) {
            let _ = fs::remove_file(&cand);
        }
    }

    fs::copy(src_path, &dst).map_err(|e| format!("Failed to copy artwork: {e}"))?;
    Ok(dst)
}

pub fn reset_custom_artwork(covers_dir: &Path, game_id: &str) {
    if game_id.is_empty()
        || game_id.contains('/')
        || game_id.contains('\\')
        || game_id.contains("..")
    {
        return;
    }
    for ext in ["jpg", "jpeg", "png", "webp"] {
        let _ = fs::remove_file(covers_dir.join(format!("custom_{game_id}.{ext}")));
        let _ = fs::remove_file(covers_dir.join(format!("custom_hero_{game_id}.{ext}")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn make_test_paths(label: &str) -> AppPaths {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let data_dir = std::env::temp_dir().join(format!(
            "noexcuse_diag_test_{label}_{}_{}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&data_dir);
        let covers_dir = data_dir.join("covers");
        let packages_dir = data_dir.join("packages");
        fs::create_dir_all(&covers_dir).unwrap();
        fs::create_dir_all(&packages_dir).unwrap();
        AppPaths {
            settings_path: data_dir.join("settings.json"),
            theme_sync_path: data_dir.join("theme_sync.ini"),
            log_path: data_dir.join("launcher.log"),
            data_dir,
            covers_dir,
            packages_dir,
        }
    }

    #[test]
    fn format_bytes_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
    }

    #[test]
    fn clear_cache_preserves_custom_covers_and_cleans_old_packages_and_zips() {
        let paths = make_test_paths("cache");

        // Covers: auto covers should be deleted, custom_* preserved
        let auto_cover = paths.covers_dir.join("cover_abc.jpg");
        let auto_hero = paths.covers_dir.join("hero_abc.jpg");
        let custom_cover = paths.covers_dir.join("custom_abc.png");
        let custom_hero = paths.covers_dir.join("custom_hero_abc.webp");
        fs::write(&auto_cover, b"auto").unwrap();
        fs::write(&auto_hero, b"auto_hero").unwrap();
        fs::write(&custom_cover, b"custom").unwrap();
        fs::write(&custom_hero, b"custom_hero").unwrap();

        clear_cache_target(&paths, CacheTarget::Covers).unwrap();
        assert!(!auto_cover.exists());
        assert!(!auto_hero.exists());
        assert!(custom_cover.exists());
        assert!(custom_hero.exists());

        // PackagesOld: keep newest tag, delete old tag and stray .zip files
        let fg_old = paths.packages_dir.join("fg").join("v1.5.9.0");
        let fg_new = paths.packages_dir.join("fg").join("v1.5.9.5");
        let stray_zip = paths.packages_dir.join("fg").join("leftover.zip");
        fs::create_dir_all(&fg_old).unwrap();
        fs::create_dir_all(&fg_new).unwrap();
        fs::write(fg_old.join("install_game.ps1"), "# old").unwrap();
        fs::write(fg_new.join("install_game.ps1"), "# new").unwrap();
        fs::write(&stray_zip, b"zipdata").unwrap();

        clear_cache_target(&paths, CacheTarget::PackagesOld).unwrap();
        assert!(!fg_old.exists());
        assert!(fg_new.exists());
        assert!(!stray_zip.exists());

        let _ = fs::remove_dir_all(&paths.data_dir);
    }

    #[test]
    fn create_support_bundle_produces_valid_zip_with_report() {
        let paths = make_test_paths("bundle");
        fs::write(&paths.log_path, "sample log line\n").unwrap();
        let settings = AppSettings::default();
        let gpu = GpuInfo {
            name: "AMD Radeon RX 9070 XT".to_string(),
            vendor_id: 0x1002,
            device_id: 0x7550,
            is_rdna4: true,
        };

        let (zip_path, size) = create_support_bundle(&paths, &settings, &gpu, &[], None).unwrap();
        assert!(zip_path.is_file());
        assert!(size > 0);

        let f = File::open(&zip_path).unwrap();
        let mut archive = zip::ZipArchive::new(f).unwrap();
        let mut report_txt = String::new();
        archive
            .by_name("system_report.txt")
            .unwrap()
            .read_to_string(&mut report_txt)
            .unwrap();
        assert!(report_txt.contains("NoExcuse Launcher Diagnostic Report"));
        assert!(report_txt.contains("AMD Radeon RX 9070 XT"));
        assert!(archive.by_name("settings.json").is_ok());
        assert!(archive.by_name("launcher.log").is_ok());

        let _ = fs::remove_dir_all(&paths.data_dir);
    }

    #[test]
    fn install_custom_artwork_validates_and_handles_same_file() {
        let paths = make_test_paths("art");

        // Reject invalid non-image file
        let bad_file = paths.data_dir.join("corrupt.png");
        fs::write(&bad_file, b"not a real png").unwrap();
        assert!(install_custom_artwork(&paths.covers_dir, "game1", &bad_file, false).is_err());

        // Valid 2x2 PNG succeeds and re-selecting same destination file preserves it
        let good_file = paths.data_dir.join("source.png");
        let img = image::RgbaImage::new(2, 2);
        img.save(&good_file).unwrap();

        let dst = install_custom_artwork(&paths.covers_dir, "game1", &good_file, false).unwrap();
        assert!(dst.is_file());
        let dst2 = install_custom_artwork(&paths.covers_dir, "game1", &dst, false).unwrap();
        assert_eq!(dst, dst2);
        assert!(dst2.is_file());

        let _ = fs::remove_dir_all(&paths.data_dir);
    }
}
