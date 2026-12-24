use crate::core::ini_editor::{load_game_configs, FgConfig, SrConfig};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameEntry {
    pub id: String,
    pub name: String,
    pub source: String,
    pub root_dir: String,
    pub dll_dir: String,
    pub exe_path: String,
    pub steam_app_id: String,
    pub layout: String, // "modular", "monolithic", "loader", "none"
    pub has_fg_dll: bool,
    pub has_sr_dll: bool,
    pub has_mono_dll: bool,
    pub has_loader_dll: bool,
    pub has_fg_backup: bool,
    pub has_sr_backup: bool,
    pub has_mono_backup: bool,
    pub fg_installed: bool,
    pub sr_installed: bool,
    pub sr_is_monolithic: bool,
    pub fg_is_monolithic: bool,
    pub fg_proxy_dll: String,
    pub fg_version: String,
    pub sr_version: String,
    pub stock_fg_ver: String,
    pub stock_sr_ver: String,
    pub sr_abi_version: i32,
    pub fg_supports_abi_v1: bool,
    pub abi_status: String,
    #[serde(default)]
    pub has_optiscaler: bool,
    /// "v10_ready", "v10_uninstalled", "legacy_v09", or "none"
    #[serde(default)]
    pub optiscaler_status: String,
    /// Detected OptiScaler host proxy filename (e.g. "dxgi.dll", "winmm.dll", "OptiScaler.dll")
    #[serde(default)]
    pub optiscaler_proxy_dll: String,
    #[serde(default)]
    pub opti_fg_installed: bool,
    #[serde(default)]
    pub opti_fg_version: String,
    #[serde(default)]
    pub opti_sr_installed: bool,
    #[serde(default)]
    pub opti_sr_version: String,
    pub cover_path: Option<PathBuf>,
    pub hero_path: Option<PathBuf>,
    pub fg_config: FgConfig,
    pub sr_config: SrConfig,
    pub anti_cheat_detected: bool,
    pub anti_cheat_vendors: Vec<String>,
    pub anti_cheat_matches: Vec<String>,
}

/// Strict path exclusion guard: never traverse user backup/document folders.
pub fn is_excluded_path(path: &Path) -> bool {
    for comp in path.components() {
        if let Component::Normal(os) = comp {
            let s = os.to_string_lossy().to_ascii_lowercase();
            if matches!(s.as_str(), "yedek" | "belgeler" | "$recycle.bin" | "system volume information") {
                return true;
            }
        }
    }
    false
}

pub fn normalize_slashes(s: &str) -> String {
    let mut out = s.replace('/', "\\");
    while out.len() > 3 && out.ends_with('\\') {
        out.pop();
    }
    out
}

pub fn fnv1a64_hex(input: &str) -> String {
    let mut hash: u64 = 14695981039346656037;
    for b in input.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    format!("{hash:016x}")
}

pub fn compare_semver(a: &str, b: &str) -> i32 {
    fn split_parts(s: &str) -> (Vec<u32>, Option<&str>) {
        let cleaned = s.trim().trim_start_matches(['v', 'V']);
        let no_build = cleaned.split('+').next().unwrap_or(cleaned);
        let (core, pre) = match no_build.split_once('-') {
            Some((c, p)) if !p.is_empty() => (c, Some(p)),
            Some((c, _)) => (c, None),
            None => (no_build, None),
        };
        let nums = core
            .split('.')
            .filter_map(|part| {
                let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
                digits.parse::<u32>().ok()
            })
            .collect();
        (nums, pre)
    }

    let (va, pre_a) = split_parts(a);
    let (vb, pre_b) = split_parts(b);
    let len = va.len().max(vb.len()).max(4);
    for i in 0..len {
        let na = *va.get(i).unwrap_or(&0);
        let nb = *vb.get(i).unwrap_or(&0);
        if na != nb {
            return if na > nb { 1 } else { -1 };
        }
    }

    match (pre_a, pre_b) {
        (None, None) => 0,
        (None, Some(_)) => 1,  // stable > pre-release
        (Some(_), None) => -1, // pre-release < stable
        (Some(pa), Some(pb)) => {
            let ida: Vec<&str> = pa.split('.').collect();
            let idb: Vec<&str> = pb.split('.').collect();
            for (xa, xb) in ida.iter().zip(idb.iter()) {
                let a_num = !xa.is_empty() && xa.bytes().all(|c| c.is_ascii_digit());
                let b_num = !xb.is_empty() && xb.bytes().all(|c| c.is_ascii_digit());
                let ord = match (a_num, b_num) {
                    (true, true) => {
                        match (xa.parse::<u128>(), xb.parse::<u128>()) {
                            (Ok(na), Ok(nb)) => na.cmp(&nb),
                            _ => xa.cmp(xb),
                        }
                    }
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    (false, false) => xa.cmp(xb),
                };
                if ord != std::cmp::Ordering::Equal {
                    return if ord == std::cmp::Ordering::Greater {
                        1
                    } else {
                        -1
                    };
                }
            }
            match ida.len().cmp(&idb.len()) {
                std::cmp::Ordering::Greater => 1,
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
            }
        }
    }
}

fn is_noisy_subdir(leaf: &str) -> bool {
    let l = leaf.to_ascii_lowercase();
    const SKIP: &[&str] = &[
        "movies", "video", "videos", "audio", "sound", "sounds", "music", "localization",
        "locales", "crashreporter", "crashreport", "redengineerrorreporter", "shadercache",
        "shaders", "temp", "tmp", "logs", "screenshots", "save", "saves", "redist",
        "_commonredist", "directx", "vcredist", "dotnet", "mods", "archive", "paks",
        "textures", "meshes", "r6", "red4ext", "bonus", "soundtrack",
        "artbook", "support", "installers", "__installer", "backup", "backups", "original",
        "originals", "noexcuse", "node_modules", ".git", "build", "yedek", "belgeler",
    ];
    if SKIP.contains(&l.as_str()) {
        return true;
    }
    l.starts_with("_disabled")
        || l.starts_with("disabled_")
        || l.starts_with("disabled-")
        || l.starts_with("_original")
        || l.contains("_disabled_")
}

pub fn clean_title_for_search(raw: &str) -> String {
    let mut s = raw.replace(['_', '.'], " ");
    const NOISE: &[&str] = &[
        "Benchmark Tool",
        "Benchmark",
        "Definitive Edition",
        "Game of the Year Edition",
        "Complete Edition",
        "Enhanced Edition",
        "Director's Cut",
        "Deluxe Edition",
        "Remastered",
        "Digital Deluxe",
        "GOTY",
        "x64",
        "dx12",
        "bin64",
    ];
    for n in NOISE {
        let sl = s.to_ascii_lowercase();
        let nl = n.to_ascii_lowercase();
        if let Some(pos) = sl.find(&nl) {
            s.replace_range(pos..pos + nl.len(), "");
        }
    }
    if !s.contains(' ') && s.len() > 5 {
        let chars: Vec<char> = s.chars().collect();
        let mut spaced = String::with_capacity(s.len() + 8);
        for i in 0..chars.len() {
            if i > 0 && chars[i].is_uppercase() && chars[i - 1].is_lowercase() {
                spaced.push(' ');
            }
            if i > 0 && chars[i].is_ascii_digit() && !chars[i - 1].is_ascii_digit() {
                spaced.push(' ');
            }
            spaced.push(chars[i]);
        }
        s = spaced;
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Default)]
pub struct PeVersionInfo {
    pub product_name: String,
    pub product_version: String,
    pub file_version: String,
    pub file_description: String,
    pub original_filename: String,
}

#[cfg(windows)]
pub fn read_pe_version(path: &Path) -> PeVersionInfo {
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };

    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let mut handle = 0u32;
        let sz = GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle);
        if sz == 0 {
            return PeVersionInfo::default();
        }
        let mut buf = vec![0u8; sz as usize];
        if GetFileVersionInfoW(wide.as_ptr(), 0, sz, buf.as_mut_ptr() as *mut _) == 0 {
            return PeVersionInfo::default();
        }

        let trans_q: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
        let mut lp: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let mut lang_cp = "040904B0".to_string();
        if VerQueryValueW(buf.as_ptr() as *const _, trans_q.as_ptr(), &mut lp, &mut len) != 0
            && !lp.is_null()
            && len >= 4
        {
            let pair = std::slice::from_raw_parts(lp as *const u16, 2);
            lang_cp = format!("{:04X}{:04X}", pair[0], pair[1]);
        }

        let query_str = |field: &str| -> String {
            for lcp in [lang_cp.as_str(), "040904B0", "040904E4", "000004B0"] {
                let q: Vec<u16> = format!("\\StringFileInfo\\{lcp}\\{field}\0")
                    .encode_utf16()
                    .collect();
                let mut p: *mut std::ffi::c_void = std::ptr::null_mut();
                let mut l = 0u32;
                if VerQueryValueW(buf.as_ptr() as *const _, q.as_ptr(), &mut p, &mut l) != 0
                    && !p.is_null()
                    && l > 0
                {
                    let slice = std::slice::from_raw_parts(p as *const u16, l as usize);
                    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                    let s = String::from_utf16_lossy(&slice[..end]).trim().to_string();
                    if !s.is_empty() {
                        return s;
                    }
                }
            }
            String::new()
        };

        PeVersionInfo {
            product_name: query_str("ProductName"),
            product_version: query_str("ProductVersion"),
            file_version: query_str("FileVersion"),
            file_description: query_str("FileDescription"),
            original_filename: query_str("OriginalFilename"),
        }
    }
}

#[cfg(not(windows))]
pub fn read_pe_version(_path: &Path) -> PeVersionInfo {
    PeVersionInfo::default()
}

pub fn is_noexcuse_fg_pe(vi: &PeVersionInfo) -> bool {
    let pn = vi.product_name.to_ascii_lowercase();
    let fd = vi.file_description.to_ascii_lowercase();
    pn.contains("noexcuse-fg")
        || (pn.contains("noexcuse") && !pn.contains("noexcuse-sr"))
        || fd.contains("ml frame generation")
}

pub fn is_noexcuse_sr_pe(vi: &PeVersionInfo) -> bool {
    let pn = vi.product_name.to_ascii_lowercase();
    let fd = vi.file_description.to_ascii_lowercase();
    pn.contains("noexcuse-sr") || fd.contains("noexcuse-sr")
}

pub fn is_optiscaler_pe(vi: &PeVersionInfo) -> bool {
    let of = vi.original_filename.to_ascii_lowercase();
    let pn = vi.product_name.to_ascii_lowercase();
    let fd = vi.file_description.to_ascii_lowercase();
    of.contains("optiscaler") || pn.contains("optiscaler") || fd.contains("optiscaler")
}

fn detect_optiscaler_in_dir(dll_dir: &Path) -> (bool, String, String) {
    let exists = |p: &Path| !is_excluded_path(p) && p.is_file();
    let opti_dir = dll_dir.join("OptiScaler");
    let opti_custom_dir = opti_dir.join("custom");
    let has_opti_dir = !is_excluded_path(&opti_dir) && opti_dir.is_dir();
    let has_opti_custom = !is_excluded_path(&opti_custom_dir) && opti_custom_dir.is_dir();
    let has_opti_ini = exists(&dll_dir.join("OptiScaler.ini"));
    let has_unrenamed_dll = exists(&dll_dir.join("OptiScaler.dll"));

    let mut proxy_dll = String::new();
    for cand in [
        "dxgi.dll",
        "winmm.dll",
        "version.dll",
        "dbghelp.dll",
        "d3d12.dll",
        "wininet.dll",
        "winhttp.dll",
        "OptiScaler.asi",
    ] {
        let cp = dll_dir.join(cand);
        if exists(&cp) {
            if cand.eq_ignore_ascii_case("OptiScaler.asi") {
                proxy_dll = cand.to_string();
                break;
            }
            let vi = read_pe_version(&cp);
            if is_optiscaler_pe(&vi) {
                proxy_dll = cand.to_string();
                break;
            }
        }
    }

    if has_opti_custom || (has_opti_dir && (has_opti_ini || !proxy_dll.is_empty() || has_unrenamed_dll)) {
        if !proxy_dll.is_empty() {
            (true, "v10_ready".to_string(), proxy_dll)
        } else if has_unrenamed_dll {
            (true, "v10_uninstalled".to_string(), "OptiScaler.dll".to_string())
        } else {
            // OptiScaler v10 directory exists (e.g. custom folder or Wine/ASI loader)
            (true, "v10_ready".to_string(), String::new())
        }
    } else if has_opti_ini && (!proxy_dll.is_empty() || has_unrenamed_dll) {
        let host = if !proxy_dll.is_empty() {
            proxy_dll
        } else {
            "OptiScaler.dll".to_string()
        };
        (false, "legacy_v09".to_string(), host)
    } else {
        (false, "none".to_string(), String::new())
    }
}

fn pe_export_names(path: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    let Ok(data) = fs::read(path) else {
        return names;
    };
    if data.len() < 0x100 || &data[0..2] != b"MZ" {
        return names;
    }
    let read_u16 = |off: usize| -> Option<u16> {
        Some(u16::from_le_bytes(data.get(off..off + 2)?.try_into().ok()?))
    };
    let read_u32 = |off: usize| -> Option<u32> {
        Some(u32::from_le_bytes(data.get(off..off + 4)?.try_into().ok()?))
    };

    let Some(pe_off) = read_u32(0x3C).map(|v| v as usize) else {
        return names;
    };
    if data.get(pe_off..pe_off + 4) != Some(b"PE\0\0") {
        return names;
    }
    let Some(num_sections) = read_u16(pe_off + 6).map(|v| v as usize) else {
        return names;
    };
    let Some(opt_size) = read_u16(pe_off + 20).map(|v| v as usize) else {
        return names;
    };
    let opt_off = pe_off + 24;
    let Some(magic) = read_u16(opt_off) else {
        return names;
    };
    let export_dir_off = match magic {
        0x20B => opt_off + 112,
        0x10B => opt_off + 96,
        _ => return names,
    };
    let Some(exp_rva) = read_u32(export_dir_off) else {
        return names;
    };
    if exp_rva == 0 {
        return names;
    }

    let sec_table = opt_off + opt_size;
    let mut sections = Vec::with_capacity(num_sections);
    for i in 0..num_sections {
        let s = sec_table + i * 40;
        if let (Some(vsize), Some(vaddr), Some(rsize), Some(rptr)) = (
            read_u32(s + 8),
            read_u32(s + 12),
            read_u32(s + 16),
            read_u32(s + 20),
        ) {
            sections.push((vaddr, vsize.max(rsize), rptr));
        }
    }
    let rva_to_off = |rva: u32| -> Option<usize> {
        for &(va, sz, rp) in &sections {
            if rva >= va && rva < va.saturating_add(sz) {
                return Some((rp + (rva - va)) as usize);
            }
        }
        None
    };

    let Some(exp_off) = rva_to_off(exp_rva) else {
        return names;
    };
    let Some(num_names) = read_u32(exp_off + 24) else {
        return names;
    };
    let Some(names_rva) = read_u32(exp_off + 32) else {
        return names;
    };
    let Some(names_off) = rva_to_off(names_rva) else {
        return names;
    };

    for i in 0..num_names.min(4096) as usize {
        if let Some(nrva) = read_u32(names_off + i * 4) {
            if let Some(noff) = rva_to_off(nrva) {
                if let Some(slice) = data.get(noff..) {
                    if let Some(end) = slice.iter().position(|&b| b == 0) {
                        if let Ok(s) = std::str::from_utf8(&slice[..end.min(128)]) {
                            names.insert(s.to_string());
                        }
                    }
                }
            }
        }
    }
    names
}

fn find_best_game_exe(root_dir: &Path, dll_dir: &Path) -> String {
    let is_junk = |nm: &str, allow_launcher: bool| -> bool {
        if nm == "gamelaunchhelper.exe" {
            return false;
        }
        for pat in [
            "unins",
            "crash",
            "report",
            "setup",
            "helper",
            "redist",
            "dxweb",
            "transpiler",
            "unitycrash",
            "vcredist",
            "updater",
            "cefprocess",
            "easyanticheat",
            "beservice",
        ] {
            if nm.contains(pat) {
                return true;
            }
        }
        !allow_launcher && nm.contains("launcher")
    };

    let pick_from_dir = |dir: &Path, allow_launcher: bool| -> Option<PathBuf> {
        if is_excluded_path(dir) || !dir.is_dir() {
            return None;
        }
        let vodka_gui = dir.join("vodka-launcher.exe");
        if vodka_gui.is_file() {
            return Some(vodka_gui);
        }
        let mut best: Option<(u64, PathBuf)> = None;
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_file() {
                    continue;
                }
                let ext = p
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ext != "exe" {
                    continue;
                }
                let nm = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if is_junk(&nm, allow_launcher) {
                    continue;
                }
                let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
                let score = sz + if nm.contains("shipping") { 1u64 << 40 } else { 0 };
                if best.as_ref().map(|(bs, _)| score > *bs).unwrap_or(true) {
                    best = Some((score, p));
                }
            }
        }
        best.map(|(_, p)| p)
    };

    let mut search_root = root_dir.to_path_buf();
    if search_root
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("fsr"))
        .unwrap_or(false)
    {
        if let Some(parent) = search_root.parent() {
            search_root = parent.to_path_buf();
        }
    }
    if !is_excluded_path(&search_root) {
        let vodka_gui = search_root.join("vodka-launcher.exe");
        if vodka_gui.is_file() {
            return vodka_gui.to_string_lossy().to_string();
        }
    }

    if let Some(p) = pick_from_dir(dll_dir, false) {
        return p.to_string_lossy().to_string();
    }
    if dll_dir != search_root {
        if let Some(p) = pick_from_dir(&search_root, false) {
            return p.to_string_lossy().to_string();
        }
    }

    if !is_excluded_path(&search_root) && search_root.is_dir() {
        let mut q = VecDeque::from([(search_root.clone(), 0usize)]);
        let mut visited = 0usize;
        let mut best: Option<(u64, PathBuf)> = None;
        while let Some((cur, depth)) = q.pop_front() {
            if visited >= 900 || is_excluded_path(&cur) {
                continue;
            }
            visited += 1;
            if let Ok(rd) = fs::read_dir(&cur) {
                for e in rd.flatten() {
                    let ft = match e.file_type() {
                        Ok(t) => t,
                        Err(_) => continue,
                    };
                    if ft.is_symlink() {
                        continue;
                    }
                    let p = e.path();
                    if ft.is_dir() {
                        if depth < 4 {
                            let leaf = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                            if !is_noisy_subdir(leaf) {
                                q.push_back((p, depth + 1));
                            }
                        }
                    } else if ft.is_file() {
                        let ext = p
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        if ext != "exe" {
                            continue;
                        }
                        let nm = p
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        if is_junk(&nm, false) {
                            continue;
                        }
                        let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
                        let score = sz + if nm.contains("shipping") { 1u64 << 40 } else { 0 };
                        if best.as_ref().map(|(bs, _)| score > *bs).unwrap_or(true) {
                            best = Some((score, p));
                        }
                    }
                }
            }
        }
        if let Some((_, p)) = best {
            return p.to_string_lossy().to_string();
        }
    }

    if let Some(p) = pick_from_dir(&search_root, true) {
        return p.to_string_lossy().to_string();
    }
    if let Some(p) = pick_from_dir(dll_dir, true) {
        return p.to_string_lossy().to_string();
    }
    String::new()
}

fn scan_anticheat(root_dir: &Path, dll_dir: &Path) -> (bool, Vec<String>, Vec<String>) {
    let mut vendors = Vec::new();
    let mut vendor_seen = HashSet::new();
    let mut matches = Vec::new();
    let mut match_seen = HashSet::new();

    let mut add_match = |vendor: &str, full: &Path| {
        if vendor_seen.insert(vendor.to_string()) {
            vendors.push(vendor.to_string());
        }
        if matches.len() >= 10 {
            return;
        }
        let rel = full
            .strip_prefix(root_dir)
            .map(|r| normalize_slashes(&r.to_string_lossy()))
            .unwrap_or_else(|_| normalize_slashes(&full.to_string_lossy()));
        let key = rel.to_ascii_lowercase();
        if match_seen.insert(key) {
            matches.push(rel);
        }
    };

    let mut scan_bfs = |base: &Path, max_depth: usize| {
        if is_excluded_path(base) || !base.is_dir() {
            return;
        }
        let mut q = VecDeque::from([(base.to_path_buf(), 0usize)]);
        let mut visited_dirs = HashSet::new();
        visited_dirs.insert(normalize_slashes(&base.to_string_lossy()).to_ascii_lowercase());
        let mut count = 0usize;

        while let Some((cur, depth)) = q.pop_front() {
            if count >= 2000 || is_excluded_path(&cur) {
                continue;
            }
            count += 1;
            let Ok(rd) = fs::read_dir(&cur) else {
                continue;
            };
            for e in rd.flatten() {
                let Ok(ft) = e.file_type() else {
                    continue;
                };
                if ft.is_symlink() {
                    continue;
                }
                let full = e.path();
                let nm = full
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();

                if ft.is_dir() {
                    if nm == "easyanticheat" || nm == "easyanticheat_eos" {
                        add_match("Easy Anti-Cheat", &full);
                    } else if nm == "battleye" {
                        add_match("BattlEye", &full);
                    } else if nm == "gameguard" {
                        add_match("GameGuard", &full);
                    }
                    if depth < max_depth && !is_noisy_subdir(&nm) {
                        let k = normalize_slashes(&full.to_string_lossy()).to_ascii_lowercase();
                        if visited_dirs.insert(k) {
                            q.push_back((full, depth + 1));
                        }
                    }
                } else if ft.is_file() {
                    if nm == "start_protected_game.exe"
                        || (nm.starts_with("easyanticheat")
                            && (nm.ends_with(".exe") || nm.ends_with(".dll") || nm.ends_with(".sys")))
                    {
                        add_match("Easy Anti-Cheat", &full);
                    } else if (nm.starts_with("beservice") && nm.ends_with(".exe"))
                        || (nm.starts_with("beclient") && nm.ends_with(".dll"))
                        || nm == "bedaisy.sys"
                    {
                        add_match("BattlEye", &full);
                    } else if (nm.starts_with("vgk")
                        && (nm.ends_with(".sys") || nm.ends_with(".exe") || nm.ends_with(".dll")))
                        || nm == "vgc.exe"
                        || nm == "vgtray.exe"
                    {
                        add_match("Riot Vanguard", &full);
                    } else if nm.starts_with("eaanticheat")
                        && (nm.ends_with(".exe") || nm.ends_with(".dll"))
                    {
                        add_match("EA Anticheat", &full);
                    } else if nm == "randgrid.sys" || nm.starts_with("atvi-randgrid") {
                        add_match("RICOCHET", &full);
                    } else if nm.starts_with("gamemon") && nm.ends_with(".des") {
                        add_match("GameGuard", &full);
                    } else if nm == "x3.xem" {
                        add_match("XIGNCODE3", &full);
                    } else if nm.starts_with("denuvo-anti-cheat") {
                        add_match("Denuvo Anti-Cheat", &full);
                    } else if nm == "ace-base.sys"
                        || (nm.starts_with("sguard")
                            && (nm.ends_with(".exe") || nm.ends_with(".dll") || nm.ends_with(".sys")))
                    {
                        add_match("ACE", &full);
                    }
                }
            }
        }
    };

    scan_bfs(root_dir, 4);
    if !dll_dir.starts_with(root_dir) {
        scan_bfs(dll_dir, 1);
    }

    let detected = !matches.is_empty();
    (detected, vendors, matches)
}

fn is_real_game_exe_name(nm: &str) -> bool {
    if !nm.ends_with(".exe") {
        return false;
    }
    if nm == "gamelaunchhelper.exe" {
        return true;
    }
    for pat in [
        "unins",
        "crash",
        "report",
        "setup",
        "helper",
        "redist",
        "dxweb",
        "transpiler",
        "unitycrash",
        "vcredist",
        "updater",
        "cefprocess",
        "easyanticheat",
        "beservice",
    ] {
        if nm.contains(pat) {
            return false;
        }
    }
    true
}

fn find_ffx_dll_dir_recursive(root: &Path, max_depth: usize) -> Option<PathBuf> {
    if is_excluded_path(root) || !root.is_dir() {
        return None;
    }
    let mut q = VecDeque::from([(root.to_path_buf(), 0usize)]);
    // Score candidates so a real game binary directory (containing a game .exe) always beats
    // stray plugin/SDK/nested subfolders without an .exe!
    let mut best: Option<((u8, u8, usize), PathBuf)> = None;
    let mut visited = 0usize;

    while let Some((cur, depth)) = q.pop_front() {
        if visited >= 2400 || is_excluded_path(&cur) {
            continue;
        }
        visited += 1;
        let Ok(rd) = fs::read_dir(&cur) else {
            continue;
        };
        let (
            mut has_fg,
            mut has_sr,
            mut has_mono,
            mut has_loader,
            mut has_opti_ini,
            mut has_opti_dir,
            mut has_opti_custom,
            mut has_real_exe,
        ) = (false, false, false, false, false, false, false, false);

        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = e.path();
            let nm = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ft.is_file() {
                match nm.as_str() {
                    "amd_fidelityfx_framegeneration_dx12.dll" => has_fg = true,
                    "amd_fidelityfx_upscaler_dx12.dll" => has_sr = true,
                    "amd_fidelityfx_dx12.dll" => has_mono = true,
                    "amd_fidelityfx_loader_dx12.dll" => has_loader = true,
                    "optiscaler.ini" => has_opti_ini = true,
                    _ => {
                        if !has_real_exe && is_real_game_exe_name(&nm) {
                            has_real_exe = true;
                        }
                    }
                }
            } else if ft.is_dir() {
                if nm == "optiscaler" {
                    has_opti_dir = true;
                    if !is_excluded_path(&p.join("custom")) && p.join("custom").is_dir() {
                        has_opti_custom = true;
                    }
                } else if depth < max_depth && !is_noisy_subdir(&nm) {
                    q.push_back((p, depth + 1));
                }
            }
        }

        let has_opti = has_opti_custom || (has_opti_dir && has_opti_ini);
        let kind_rank: u8 = if has_fg || has_sr {
            4
        } else if has_mono {
            3
        } else if has_loader {
            2
        } else if has_opti {
            1
        } else {
            0
        };

        if kind_rank > 0 {
            let exe_rank: u8 = if has_real_exe { 1 } else { 0 };
            let depth_inv = max_depth.saturating_sub(depth);
            let score = (exe_rank, kind_rank, depth_inv);
            if best.as_ref().map(|(bs, _)| score > *bs).unwrap_or(true) {
                best = Some((score, cur));
            }
            // Fast-path exit only when we found a modular FG/SR directory alongside a real game .exe
            if exe_rank == 1 && kind_rank == 4 {
                break;
            }
        }
    }
    best.map(|(_, p)| p)
}

pub fn inspect_game(
    id: String,
    name: String,
    source: String,
    root_dir: &Path,
    dll_dir: &Path,
    steam_app_id: String,
    covers_dir: &Path,
    steam_libs: &[PathBuf],
) -> GameEntry {
    let p_fg = dll_dir.join("amd_fidelityfx_framegeneration_dx12.dll");
    let p_fg_old = dll_dir.join("amd_fidelityfx_framegeneration_dx12.dll.old");
    let p_fg_orig = dll_dir.join("amd_fidelityfx_framegeneration_dx12_orig.dll");
    let p_fg_bak = dll_dir.join("amd_fidelityfx_framegeneration_dx12.dll.bak");
    let p_sr = dll_dir.join("amd_fidelityfx_upscaler_dx12.dll");
    let p_sr_old = dll_dir.join("amd_fidelityfx_upscaler_dx12.dll.old");
    let p_sr_orig = dll_dir.join("amd_fidelityfx_upscaler_dx12_orig.dll");
    let p_sr_bak = dll_dir.join("amd_fidelityfx_upscaler_dx12.dll.bak");
    let p_mo = dll_dir.join("amd_fidelityfx_dx12.dll");
    let p_mo_old = dll_dir.join("amd_fidelityfx_dx12.dll.old");
    let p_mo_orig = dll_dir.join("amd_fidelityfx_dx12_orig.dll");
    let p_mo_bak = dll_dir.join("amd_fidelityfx_dx12.dll.bak");
    let p_ld = dll_dir.join("amd_fidelityfx_loader_dx12.dll");

    let exists = |p: &Path| !is_excluded_path(p) && p.is_file();

    let has_fg_dll = exists(&p_fg);
    let has_sr_dll = exists(&p_sr);
    let has_mono_dll = exists(&p_mo);
    let has_loader_dll = exists(&p_ld);
    let has_fg_backup = exists(&p_fg_old) || exists(&p_fg_orig) || exists(&p_fg_bak);
    let has_sr_backup = exists(&p_sr_old) || exists(&p_sr_orig) || exists(&p_sr_bak);
    let has_mono_backup = exists(&p_mo_old) || exists(&p_mo_orig) || exists(&p_mo_bak);

    let opti_dir = dll_dir.join("OptiScaler");
    let opti_custom_dir = opti_dir.join("custom");
    let (has_optiscaler, optiscaler_status, optiscaler_proxy_dll) =
        detect_optiscaler_in_dir(dll_dir);

    let layout = if has_fg_dll || has_sr_dll {
        "modular"
    } else if has_mono_dll {
        "monolithic"
    } else if has_loader_dll {
        "loader"
    } else if has_optiscaler {
        "optiscaler"
    } else {
        "none"
    }
    .to_string();

    let is_noexcuse_fg = is_noexcuse_fg_pe;
    let is_noexcuse_sr = is_noexcuse_sr_pe;

    let mut fg_installed = false;
    let mut sr_installed = false;
    let mut sr_is_monolithic = false;
    let mut fg_is_monolithic = false;
    let mut fg_proxy_dll = String::new();
    let mut fg_version = String::new();
    let mut sr_version = String::new();
    let mut stock_fg_ver = String::new();
    let mut stock_sr_ver = String::new();

    if has_fg_dll {
        let vi = read_pe_version(&p_fg);
        if is_noexcuse_fg(&vi) {
            fg_installed = true;
            fg_version = vi.product_version;
        } else {
            stock_fg_ver = if !vi.file_version.is_empty() {
                vi.file_version
            } else {
                vi.product_version
            };
        }
    }
    if has_sr_dll {
        let vi = read_pe_version(&p_sr);
        if is_noexcuse_sr(&vi) {
            sr_installed = true;
            sr_version = vi.product_version;
        } else {
            stock_sr_ver = if !vi.file_version.is_empty() {
                vi.file_version
            } else {
                vi.product_version
            };
        }
    }
    if has_mono_dll {
        let vi = read_pe_version(&p_mo);
        if is_noexcuse_sr(&vi) {
            sr_installed = true;
            sr_is_monolithic = true;
            sr_version = vi.product_version;
        } else if is_noexcuse_fg(&vi) {
            fg_installed = true;
            fg_is_monolithic = true;
            fg_version = vi.product_version;
        }
    }
    if !fg_installed {
        for zn in ["version.dll", "dxgi.dll", "d3d12.dll"] {
            let zp = dll_dir.join(zn);
            if exists(&zp) {
                let vi = read_pe_version(&zp);
                if is_noexcuse_fg(&vi) {
                    fg_installed = true;
                    fg_is_monolithic = true;
                    fg_proxy_dll = zn.to_string();
                    fg_version = vi.product_version;
                    break;
                }
            }
        }
    }

    if has_fg_backup && stock_fg_ver.is_empty() {
        let bp = if exists(&p_fg_old) {
            &p_fg_old
        } else if exists(&p_fg_orig) {
            &p_fg_orig
        } else {
            &p_fg_bak
        };
        let vi = read_pe_version(bp);
        stock_fg_ver = if !vi.file_version.is_empty() {
            vi.file_version
        } else {
            vi.product_version
        };
    }
    if has_sr_backup && stock_sr_ver.is_empty() {
        let bp = if exists(&p_sr_old) {
            &p_sr_old
        } else if exists(&p_sr_orig) {
            &p_sr_orig
        } else {
            &p_sr_bak
        };
        let vi = read_pe_version(bp);
        stock_sr_ver = if !vi.file_version.is_empty() {
            vi.file_version
        } else {
            vi.product_version
        };
    }

    let mut opti_fg_installed = false;
    let mut opti_fg_version = String::new();
    let mut opti_sr_installed = false;
    let mut opti_sr_version = String::new();
    if has_optiscaler {
        for sub in ["ffx_fg", "dlssg"] {
            let p = opti_custom_dir
                .join("NoExcuse-FG")
                .join(sub)
                .join("amd_fidelityfx_framegeneration_dx12.dll");
            if exists(&p) {
                let vi = read_pe_version(&p);
                if is_noexcuse_fg(&vi) {
                    opti_fg_installed = true;
                    opti_fg_version = vi.product_version;
                    break;
                }
            }
        }
        let p_osr = opti_custom_dir
            .join("NoExcuse-SR")
            .join("ffx")
            .join("amd_fidelityfx_upscaler_dx12.dll");
        if exists(&p_osr) {
            let vi = read_pe_version(&p_osr);
            if is_noexcuse_sr(&vi) {
                opti_sr_installed = true;
                opti_sr_version = vi.product_version;
            }
        }
    }

    let mut sr_abi_version = -1;
    if sr_installed {
        let sr_path = if sr_is_monolithic { &p_mo } else { &p_sr };
        let exps = pe_export_names(sr_path);
        if exps.contains("NoExcuseSR_MenuGetCount")
            && exps.contains("NoExcuseSR_MenuGetRow")
            && exps.contains("NoExcuseSR_MenuAction")
        {
            sr_abi_version = 1;
        } else if exps.contains("NoExcuseSR_GetMode") || exps.contains("NoExcuseSR_GetSharpness") {
            sr_abi_version = 0;
        }
    }
    let fg_supports_abi_v1 =
        fg_installed && !fg_version.is_empty() && compare_semver(&fg_version, "1.5.7.7") >= 0;
    let abi_status = if fg_installed && sr_installed {
        if fg_supports_abi_v1 && sr_abi_version >= 1 {
            "abi_v1"
        } else if fg_supports_abi_v1 {
            "legacy_sr"
        } else if sr_abi_version >= 1 {
            "legacy_fg"
        } else {
            "legacy_both"
        }
    } else if sr_installed && sr_abi_version >= 1 {
        "sr_v1_standalone"
    } else if fg_installed && fg_supports_abi_v1 {
        "fg_v1_ready"
    } else {
        "none"
    }
    .to_string();

    let exe_path = find_best_game_exe(root_dir, dll_dir);
    let (anti_cheat_detected, anti_cheat_vendors, anti_cheat_matches) =
        scan_anticheat(root_dir, dll_dir);
    let (fg_config, sr_config) = load_game_configs(dll_dir);

    let (cover_path, hero_path) =
        resolve_local_cover_art(&id, &steam_app_id, covers_dir, steam_libs);

    GameEntry {
        id,
        name,
        source,
        root_dir: normalize_slashes(&root_dir.to_string_lossy()),
        dll_dir: normalize_slashes(&dll_dir.to_string_lossy()),
        exe_path,
        steam_app_id,
        layout,
        has_fg_dll,
        has_sr_dll,
        has_mono_dll,
        has_loader_dll,
        has_fg_backup,
        has_sr_backup,
        has_mono_backup,
        fg_installed,
        sr_installed,
        sr_is_monolithic,
        fg_is_monolithic,
        fg_proxy_dll,
        fg_version,
        sr_version,
        stock_fg_ver,
        stock_sr_ver,
        sr_abi_version,
        fg_supports_abi_v1,
        abi_status,
        has_optiscaler,
        optiscaler_status,
        optiscaler_proxy_dll,
        opti_fg_installed,
        opti_fg_version,
        opti_sr_installed,
        opti_sr_version,
        cover_path,
        hero_path,
        fg_config,
        sr_config,
        anti_cheat_detected,
        anti_cheat_vendors,
        anti_cheat_matches,
    }
}

pub fn find_local_cover_path(covers_dir: &Path, id: &str, is_hero: bool) -> Option<PathBuf> {
    let custom_prefix = if is_hero {
        format!("custom_hero_{id}")
    } else {
        format!("custom_{id}")
    };
    for ext in ["jpg", "png", "webp", "jpeg"] {
        let p = covers_dir.join(format!("{custom_prefix}.{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    let prefix = if is_hero {
        format!("hero_{id}")
    } else {
        format!("cover_{id}")
    };
    for ext in ["jpg", "png", "webp", "jpeg"] {
        let p = covers_dir.join(format!("{prefix}.{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn resolve_local_cover_art(
    id: &str,
    steam_app_id: &str,
    covers_dir: &Path,
    steam_libs: &[PathBuf],
) -> (Option<PathBuf>, Option<PathBuf>) {
    let mut cover = find_local_cover_path(covers_dir, id, false);
    let mut hero = find_local_cover_path(covers_dir, id, true);
    if cover.is_some() {
        return (cover, hero);
    }

    if !steam_app_id.is_empty() {
        for lib in steam_libs {
            let lc = lib.join("appcache").join("librarycache");
            let cands = [
                lc.join(format!("{steam_app_id}_library_600x900.jpg")),
                lc.join(steam_app_id).join("library_600x900.jpg"),
                lc.join(steam_app_id).join("library_600x900_2x.jpg"),
                lc.join(format!("{steam_app_id}_header.jpg")),
                lc.join(steam_app_id).join("header.jpg"),
            ];
            for c in cands {
                if c.is_file() {
                    let dst = covers_dir.join(format!("cover_{id}.jpg"));
                    let _ = fs::create_dir_all(covers_dir);
                    if fs::copy(&c, &dst).is_ok() {
                        cover = Some(dst);
                    } else {
                        cover = Some(c);
                    }
                    break;
                }
            }
            if hero.is_none() {
                let hcands = [
                    lc.join(format!("{steam_app_id}_library_hero.jpg")),
                    lc.join(steam_app_id).join("library_hero.jpg"),
                    lc.join(format!("{steam_app_id}_header.jpg")),
                ];
                for hc in hcands {
                    if hc.is_file() {
                        let dst = covers_dir.join(format!("hero_{id}.jpg"));
                        let _ = fs::create_dir_all(covers_dir);
                        if fs::copy(&hc, &dst).is_ok() {
                            hero = Some(dst);
                        } else {
                            hero = Some(hc);
                        }
                        break;
                    }
                }
            }
            if cover.is_some() {
                break;
            }
        }
    }

    if cover.is_none() && hero.is_some() {
        cover = hero.clone();
    }
    (cover, hero)
}

#[cfg(windows)]
fn get_fixed_drives() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDriveStringsW};
    const DRIVE_FIXED: u32 = 3;
    let mut buf = [0u16; 512];
    let len = unsafe { GetLogicalDriveStringsW(buf.len() as u32 - 1, buf.as_mut_ptr()) } as usize;
    let mut drives = Vec::new();
    let mut off = 0;
    while off < len && buf[off] != 0 {
        let end = buf[off..len].iter().position(|&c| c == 0).unwrap_or(0) + off;
        let s = String::from_utf16_lossy(&buf[off..end]);
        let wide_z: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
        if unsafe { GetDriveTypeW(wide_z.as_ptr()) } == DRIVE_FIXED {
            drives.push(PathBuf::from(&s));
        }
        off = end + 1;
    }
    drives
}

#[cfg(not(windows))]
fn get_fixed_drives() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(windows)]
fn read_reg_string(
    hkey_root: windows_sys::Win32::System::Registry::HKEY,
    subkey: &str,
    value: &str,
) -> Option<String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, KEY_READ,
    };

    let sub_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let val_w: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(hkey_root, sub_w.as_ptr(), 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut sz = (buf.len() * 2) as u32;
        let rc = RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut u8,
            &mut sz,
        );
        RegCloseKey(hkey);
        if rc == ERROR_SUCCESS && sz >= 2 {
            let n = (sz as usize / 2).min(buf.len());
            let end = buf[..n].iter().position(|&c| c == 0).unwrap_or(n);
            let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn extract_vdf_values(text: &str, key: &str) -> Vec<String> {
    let mut results = Vec::new();
    let key_pat = format!("\"{}\"", key.to_ascii_lowercase());
    for line in text.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some(pos) = lower.find(&key_pat) {
            let rest = &trimmed[pos + key_pat.len()..];
            if let Some(q1) = rest.find('"') {
                let after = &rest[q1 + 1..];
                if let Some(q2) = after.find('"') {
                    let raw = &after[..q2];
                    results.push(raw.replace("\\\\", "\\"));
                }
            }
        }
    }
    results
}

pub fn get_steam_libraries() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let mut cand_seen = HashSet::new();
    let mut add_cand = |p: PathBuf| {
        if is_excluded_path(&p) {
            return;
        }
        let norm = normalize_slashes(&p.to_string_lossy());
        let k = norm.to_ascii_lowercase();
        if !k.is_empty() && cand_seen.insert(k) {
            candidates.push(PathBuf::from(norm));
        }
    };

    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        for rk in [
            "SOFTWARE\\WOW6432Node\\Valve\\Steam",
            "SOFTWARE\\Valve\\Steam",
        ] {
            if let Some(p) = read_reg_string(HKEY_LOCAL_MACHINE, rk, "InstallPath") {
                add_cand(PathBuf::from(p));
            }
        }
        if let Some(p) = read_reg_string(HKEY_CURRENT_USER, "SOFTWARE\\Valve\\Steam", "SteamPath") {
            add_cand(PathBuf::from(p));
        }
    }

    for drive in get_fixed_drives() {
        add_cand(drive.join("Program Files (x86)\\Steam"));
        add_cand(drive.join("Program Files\\Steam"));
        add_cand(drive.join("Steam"));
        add_cand(drive.join("SteamLibrary"));
    }

    let mut libs = Vec::new();
    let mut seen = HashSet::new();
    let mut add_lib = |p: PathBuf| {
        if is_excluded_path(&p) {
            return;
        }
        if !p.join("steamapps").is_dir() {
            return;
        }
        let norm = normalize_slashes(&p.to_string_lossy());
        let k = norm.to_ascii_lowercase();
        if seen.insert(k) {
            libs.push(PathBuf::from(norm));
        }
    };

    for cand in candidates {
        add_lib(cand.clone());
        for rel in ["steamapps\\libraryfolders.vdf", "config\\libraryfolders.vdf"] {
            if let Ok(vdf) = fs::read_to_string(cand.join(rel)) {
                for p in extract_vdf_values(&vdf, "path") {
                    add_lib(PathBuf::from(p));
                }
            }
        }
    }
    libs
}

pub fn scan_all_games(custom_folders: &[String], covers_dir: &Path) -> Vec<GameEntry> {
    let mut out = Vec::new();
    let mut seen_roots = HashSet::new();
    let mut seen_dll_dirs = HashSet::new();
    let steam_libs = get_steam_libraries();

    let mut try_add_game = |name: String, source: &str, root: &Path, steam_app_id: String| {
        if is_excluded_path(root) || !root.is_dir() {
            return;
        }
        let root_norm = normalize_slashes(&root.to_string_lossy());
        let root_key = root_norm.to_ascii_lowercase();
        if seen_roots.contains(&root_key) {
            return;
        }
        let Some(dll_dir) = find_ffx_dll_dir_recursive(root, 5) else {
            return;
        };
        let dll_key = normalize_slashes(&dll_dir.to_string_lossy()).to_ascii_lowercase();
        if seen_dll_dirs.contains(&dll_key) {
            return;
        }
        seen_roots.insert(root_key.clone());
        seen_dll_dirs.insert(dll_key);

        let id = fnv1a64_hex(&root_key);
        let entry = inspect_game(
            id,
            name,
            source.to_string(),
            root,
            &dll_dir,
            steam_app_id,
            covers_dir,
            &steam_libs,
        );
        out.push(entry);
    };

    // 1. Steam appmanifest_*.acf
    for lib in &steam_libs {
        let steamapps = lib.join("steamapps");
        if let Ok(rd) = fs::read_dir(&steamapps) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_file() {
                    continue;
                }
                let fn_l = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !fn_l.starts_with("appmanifest_") || !fn_l.ends_with(".acf") {
                    continue;
                }
                let Ok(acf) = fs::read_to_string(&p) else {
                    continue;
                };
                let app_id = extract_vdf_values(&acf, "appid")
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                let g_name = extract_vdf_values(&acf, "name")
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                let i_dir = extract_vdf_values(&acf, "installdir")
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                if app_id.is_empty() || g_name.is_empty() || i_dir.is_empty() {
                    continue;
                }
                let gl = g_name.to_ascii_lowercase();
                if gl.contains("steamworks")
                    || gl.contains("proton")
                    || gl.contains("redistributable")
                {
                    continue;
                }
                let root = steamapps.join("common").join(i_dir);
                try_add_game(g_name, "Steam", &root, app_id);
            }
        }
    }

    // 2. Epic Games manifests
    let epic_dir = PathBuf::from("C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests");
    if let Ok(rd) = fs::read_dir(&epic_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("item"))
                .unwrap_or(false)
            {
                if let Ok(raw) = fs::read_to_string(&p) {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        let dname = val
                            .get("DisplayName")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let iloc = val
                            .get("InstallLocation")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if !dname.is_empty() && !iloc.is_empty() {
                            try_add_game(
                                dname.to_string(),
                                "Epic",
                                Path::new(iloc),
                                String::new(),
                            );
                        }
                    }
                }
            }
        }
    }

    // 2b. Epic Games Launcher v2 (installations.jsonl)
    if let Some(local_app) = dirs::data_local_dir() {
        let egl2_jsonl = local_app
            .join("com.epicgames.eglv2")
            .join("installations.jsonl");
        if let Ok(raw) = fs::read_to_string(&egl2_jsonl) {
            let mut active: std::collections::HashMap<String, String> =
                std::collections::HashMap::new();
            for line in raw.lines() {
                let t = line.trim();
                if !t.starts_with('{') {
                    continue;
                }
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(t) {
                    let Some(inst_id) = val.get("installationId").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    if val.get("deleted").and_then(|v| v.as_bool()) == Some(true) {
                        active.remove(inst_id);
                    } else if let Some(dir) = val.get("dir").and_then(|v| v.as_str()) {
                        active.insert(inst_id.to_string(), dir.to_string());
                    }
                }
            }
            for dir in active.into_values() {
                let p = PathBuf::from(&dir);
                let leaf = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Epic Game");
                let title = clean_title_for_search(leaf);
                try_add_game(
                    if title.is_empty() {
                        leaf.to_string()
                    } else {
                        title
                    },
                    "Epic",
                    &p,
                    String::new(),
                );
            }
        }
    }

    // 3. GOG / Ubisoft / EA / Rockstar Registry
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegEnumKeyW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
        };
        let mut enum_reg_games = |root_keys: &[&str],
                                  name_val: Option<&str>,
                                  path_val: &str,
                                  source: &str| {
            for root_key in root_keys {
                let rk_w: Vec<u16> = root_key.encode_utf16().chain(std::iter::once(0)).collect();
                unsafe {
                    let mut h_root: HKEY = std::ptr::null_mut();
                    if RegOpenKeyExW(HKEY_LOCAL_MACHINE, rk_w.as_ptr(), 0, KEY_READ, &mut h_root)
                        == ERROR_SUCCESS
                    {
                        let mut idx = 0u32;
                        let mut sub = [0u16; 256];
                        while RegEnumKeyW(h_root, idx, sub.as_mut_ptr(), sub.len() as u32)
                            == ERROR_SUCCESS
                        {
                            idx += 1;
                            let end = sub.iter().position(|&c| c == 0).unwrap_or(sub.len());
                            let sub_str = String::from_utf16_lossy(&sub[..end]);
                            let full_sub = format!("{root_key}\\{sub_str}");
                            if let Some(pth) = read_reg_string(HKEY_LOCAL_MACHINE, &full_sub, path_val)
                            {
                                let p = PathBuf::from(&pth);
                                let nm = name_val
                                    .and_then(|nv| read_reg_string(HKEY_LOCAL_MACHINE, &full_sub, nv))
                                    .unwrap_or_else(|| {
                                        let leaf = p
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or(&sub_str);
                                        let pretty = clean_title_for_search(leaf);
                                        if pretty.is_empty() {
                                            leaf.to_string()
                                        } else {
                                            pretty
                                        }
                                    });
                                try_add_game(nm, source, &p, String::new());
                            }
                        }
                        RegCloseKey(h_root);
                    }
                }
            }
        };

        enum_reg_games(
            &[
                "SOFTWARE\\WOW6432Node\\GOG.com\\Games",
                "SOFTWARE\\GOG.com\\Games",
            ],
            Some("gameName"),
            "path",
            "GOG",
        );
        enum_reg_games(
            &[
                "SOFTWARE\\WOW6432Node\\Ubisoft\\Launcher\\Installs",
                "SOFTWARE\\Ubisoft\\Launcher\\Installs",
            ],
            None,
            "InstallDir",
            "Ubisoft",
        );
        enum_reg_games(
            &[
                "SOFTWARE\\EA Games",
                "SOFTWARE\\WOW6432Node\\EA Games",
            ],
            None,
            "Install Dir",
            "EA",
        );
        enum_reg_games(
            &[
                "SOFTWARE\\WOW6432Node\\Rockstar Games",
                "SOFTWARE\\Rockstar Games",
            ],
            None,
            "InstallFolder",
            "Rockstar",
        );
    }

    // 4. Common game roots across fixed drives + %LOCALAPPDATA% runtimes
    let mut scan_roots: Vec<(PathBuf, &'static str)> = Vec::new();
    for lib in &steam_libs {
        scan_roots.push((lib.join("steamapps\\common"), "Steam"));
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        scan_roots.push((PathBuf::from(up).join("Epic Games"), "Epic"));
    }
    if let Some(local_app) = dirs::data_local_dir() {
        try_add_game("VODKA".into(), "Local", &local_app.join("VODKA"), String::new());
        try_add_game("LARP".into(), "Local", &local_app.join("LARP"), String::new());
    }

    let sys_drive = std::env::var("SystemDrive")
        .ok()
        .and_then(|s| s.chars().next())
        .unwrap_or('C')
        .to_ascii_uppercase();

    for drive in get_fixed_drives() {
        // Parse Xbox .GamingRoot if present on this drive (custom Xbox Game Pass install root)
        let gr_file = drive.join(".GamingRoot");
        if let Ok(bytes) = fs::read(&gr_file) {
            if bytes.len() > 8 {
                let u16s: Vec<u16> = bytes[8..]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let rel = String::from_utf16_lossy(&u16s)
                    .trim_matches(|c: char| c == '\0' || c == ' ' || c == '\\' || c == '/')
                    .to_string();
                if !rel.is_empty() {
                    let xbox_root = drive.join(rel);
                    if !is_excluded_path(&xbox_root) && xbox_root.is_dir() {
                        scan_roots.push((xbox_root, "Xbox"));
                    }
                }
            }
        }
        scan_roots.push((drive.join("Games"), "Local"));
        scan_roots.push((drive.join("Oyunlar"), "Local"));
        scan_roots.push((drive.join("PC Games"), "Local"));
        scan_roots.push((drive.join("XboxGames"), "Xbox"));
        scan_roots.push((drive.join("Epic Games"), "Epic"));
        scan_roots.push((drive.join("GOG Games"), "GOG"));
        scan_roots.push((drive.join("Program Files\\EA Games"), "EA"));
        scan_roots.push((
            drive.join("Program Files (x86)\\Ubisoft\\Ubisoft Game Launcher\\games"),
            "Ubisoft",
        ));
        scan_roots.push((drive.join("Program Files (x86)\\DODI-Repacks"), "Local"));
        scan_roots.push((drive.join("DODI-Repacks"), "Local"));
        scan_roots.push((drive.join("Program Files (x86)\\FitGirl Repacks"), "Local"));
        scan_roots.push((drive.join("FitGirl Repacks"), "Local"));

        let d_letter = drive
            .to_string_lossy()
            .chars()
            .next()
            .unwrap_or('C')
            .to_ascii_uppercase();
        if d_letter != sys_drive {
            scan_roots.push((drive.clone(), "Local"));
        } else {
            try_add_game("VODKA".into(), "Local", &drive.join("VODKA"), String::new());
        }
    }

    for (sr_path, src) in scan_roots {
        if is_excluded_path(&sr_path) || !sr_path.is_dir() {
            continue;
        }
        let s_raw = sr_path.to_string_lossy();
        let is_drive_root = s_raw.len() == 3 && s_raw.as_bytes()[1] == b':';
        let Ok(rd) = fs::read_dir(&sr_path) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else {
                continue;
            };
            if !ft.is_dir() || ft.is_symlink() {
                continue;
            }
            let p = e.path();
            if is_excluded_path(&p) {
                continue;
            }
            let leaf = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            let ll = leaf.to_ascii_lowercase();
            if is_drive_root {
                const ROOT_SKIP: &[&str] = &[
                    "yedek", "belgeler", "$recycle.bin", "system volume information",
                    "steamlibrary", "program files", "program files (x86)", "programdata",
                    "windows", "users", "recovery", "perflogs", "msocache", "games",
                    "xboxgames", "epic games", "gog games", "downloads", "desktop",
                    "videos", "music", "pictures", "documents", "onedrive", "temp", "tmp",
                ];
                if ROOT_SKIP.contains(&ll.as_str())
                    || ll.starts_with("optiscaler")
                    || ll.starts_with("dlss")
                    || ll.starts_with("fsr")
                    || ll.starts_with("noexcuse")
                    || ll.starts_with("backup")
                {
                    continue;
                }
            }
            if is_noisy_subdir(leaf) {
                continue;
            }
            let pretty = clean_title_for_search(leaf);
            let title = if pretty.is_empty() {
                leaf.to_string()
            } else {
                pretty
            };
            try_add_game(title, src, &p, String::new());
        }
    }

    // 5. User custom folders
    for cf in custom_folders {
        let cfp = PathBuf::from(cf);
        if is_excluded_path(&cfp) || !cfp.is_dir() {
            continue;
        }
        if find_ffx_dll_dir_recursive(&cfp, 4).is_some() {
            let leaf = cfp
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Custom Game");
            try_add_game(leaf.to_string(), "Custom", &cfp, String::new());
        } else if let Ok(rd) = fs::read_dir(&cfp) {
            for e in rd.flatten() {
                let Ok(ft) = e.file_type() else {
                    continue;
                };
                if !ft.is_dir() || ft.is_symlink() {
                    continue;
                }
                let p = e.path();
                let leaf = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if is_excluded_path(&p) || is_noisy_subdir(leaf) {
                    continue;
                }
                try_add_game(leaf.to_string(), "Custom", &p, String::new());
            }
        }
    }

    out.sort_by(|a, b| {
        let am = a.fg_installed || a.sr_installed || a.opti_fg_installed || a.opti_sr_installed;
        let bm = b.fg_installed || b.sr_installed || b.opti_fg_installed || b.opti_sr_installed;
        bm.cmp(&am)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });

    out
}

pub async fn fetch_online_cover_if_missing(
    client: &reqwest::Client,
    game_id: &str,
    game_name: &str,
    existing_steam_id: &str,
    covers_dir: &Path,
) -> Option<(Option<PathBuf>, Option<PathBuf>)> {
    if find_local_cover_path(covers_dir, game_id, false).is_some() {
        return None;
    }

    let mut app_id = existing_steam_id.to_string();
    if app_id.is_empty() {
        let term = clean_title_for_search(game_name);
        if term.is_empty() {
            return None;
        }
        let resp = client
            .get("https://store.steampowered.com/api/storesearch/")
            .query(&[("term", term.as_str()), ("l", "english"), ("cc", "US")])
            .send()
            .await
            .ok()?;
        let val: serde_json::Value = resp.json().await.ok()?;
        let id_num = val
            .get("items")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|item| item.get("id"))
            .and_then(|id| id.as_u64())?;
        app_id = id_num.to_string();
    }

    let _ = fs::create_dir_all(covers_dir);
    let mut cover_out = None;
    let cover_urls = [
        format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_600x900_2x.jpg"),
        format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_600x900.jpg"),
        format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/library_600x900.jpg"),
        format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{app_id}/header.jpg"),
    ];
    let dst_cover = covers_dir.join(format!("cover_{game_id}.jpg"));
    for u in cover_urls {
        if let Ok(r) = client.get(&u).send().await {
            if r.status().is_success() {
                if let Ok(bytes) = r.bytes().await {
                    if bytes.len() > 4096 && fs::write(&dst_cover, &bytes).is_ok() {
                        cover_out = Some(dst_cover.clone());
                        break;
                    }
                }
            }
        }
    }

    let mut hero_out = None;
    let hero_urls = [
        format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_hero.jpg"),
        format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/library_hero.jpg"),
    ];
    let dst_hero = covers_dir.join(format!("hero_{game_id}.jpg"));
    for u in hero_urls {
        if let Ok(r) = client.get(&u).send().await {
            if r.status().is_success() {
                if let Ok(bytes) = r.bytes().await {
                    if bytes.len() > 4096 && fs::write(&dst_hero, &bytes).is_ok() {
                        hero_out = Some(dst_hero.clone());
                        break;
                    }
                }
            }
        }
    }

    if cover_out.is_none() {
        if let Some(ref h) = hero_out {
            let _ = fs::copy(h, &dst_cover);
            cover_out = Some(dst_cover);
        }
    }

    if cover_out.is_some() || hero_out.is_some() {
        Some((cover_out, hero_out))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_stable_beats_prerelease() {
        assert_eq!(compare_semver("v2.0.0", "2.0.0-alpha.1"), 1);
        assert_eq!(compare_semver("2.0.0-alpha.1", "v2.0.0"), -1);
        assert_eq!(compare_semver("v1.5.9.5", "1.5.9.5-preview.3"), 1);
        assert_eq!(compare_semver("1.5.9.5-preview.3", "v1.5.9.5"), -1);
    }

    #[test]
    fn semver_prerelease_ordering() {
        assert_eq!(compare_semver("v2.0.0-alpha.2", "v2.0.0-alpha.1"), 1);
        assert_eq!(compare_semver("v2.0.0-alpha.10", "v2.0.0-alpha.2"), 1);
        assert_eq!(compare_semver("v2.0.0-beta.1", "v2.0.0-alpha.9"), 1);
        assert_eq!(compare_semver("v2.0.0-1", "v2.0.0-alpha"), -1);
        assert_eq!(compare_semver("v2.0.0-alpha", "v2.0.0-alpha.1"), -1);
        assert_eq!(compare_semver("v2.0.0-alpha.1", "2.0.0-alpha.1"), 0);
    }

    #[test]
    fn semver_core_and_build_metadata() {
        assert_eq!(compare_semver("v2.0.1-alpha.1", "v2.0.0"), 1);
        assert_eq!(compare_semver("1.5.9.5", "1.5.9.4"), 1);
        assert_eq!(compare_semver("1.5.9.0", "1.5.9"), 0);
        assert_eq!(compare_semver("v2.0.0+build.42", "2.0.0"), 0);
    }

    #[test]
    fn scanner_finds_xbox_content_and_prefers_dir_with_real_exe() {
        let tmp = std::env::temp_dir().join(format!("noexcuse_scan_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);

        // 1. Xbox Game Pass layout: <Game>\Content\Game.exe + amd_fidelityfx_dx12.dll
        let xbox_game = tmp.join("XboxGame");
        let xbox_content = xbox_game.join("Content");
        fs::create_dir_all(&xbox_content).unwrap();
        fs::write(xbox_content.join("Game.exe"), b"MZ").unwrap();
        fs::write(xbox_content.join("amd_fidelityfx_dx12.dll"), b"MZ").unwrap();
        assert_eq!(
            find_ffx_dll_dir_recursive(&xbox_game, 5).as_deref(),
            Some(xbox_content.as_path())
        );

        // 2. Multi-DLL scoring: root has Game.exe + monolithic DLL; nested subfolder has stray modular DLL without exe
        let sp2 = tmp.join("SpiderMan2");
        let stray_sub = sp2.join("SomePlugin").join("bin");
        fs::create_dir_all(&stray_sub).unwrap();
        fs::write(sp2.join("Spider-Man2.exe"), b"MZ").unwrap();
        fs::write(sp2.join("amd_fidelityfx_dx12.dll"), b"MZ").unwrap();
        fs::write(stray_sub.join("amd_fidelityfx_framegeneration_dx12.dll"), b"MZ").unwrap();
        assert_eq!(
            find_ffx_dll_dir_recursive(&sp2, 5).as_deref(),
            Some(sp2.as_path())
        );

        // 3. OptiScaler custom folder without OptiScaler.ini is still discoverable
        let opti_only = tmp.join("OptiOnlyGame");
        fs::create_dir_all(opti_only.join("OptiScaler").join("custom")).unwrap();
        fs::write(opti_only.join("OptiScaler.dll"), b"MZ").unwrap();
        assert_eq!(
            find_ffx_dll_dir_recursive(&opti_only, 5).as_deref(),
            Some(opti_only.as_path())
        );
        let (has_opti, status, proxy) = detect_optiscaler_in_dir(&opti_only);
        assert!(has_opti);
        assert_eq!(status, "v10_uninstalled");
        assert_eq!(proxy, "OptiScaler.dll");

        // 4. Legacy OptiScaler v0.9.x (OptiScaler.ini + OptiScaler.dll, no OptiScaler/ subdir)
        let v09 = tmp.join("LegacyOpti09");
        fs::create_dir_all(&v09).unwrap();
        fs::write(v09.join("OptiScaler.ini"), b"[Upscalers]\n").unwrap();
        fs::write(v09.join("OptiScaler.dll"), b"MZ").unwrap();
        let (has_opti_09, status_09, proxy_09) = detect_optiscaler_in_dir(&v09);
        assert!(!has_opti_09);
        assert_eq!(status_09, "legacy_v09");
        assert_eq!(proxy_09, "OptiScaler.dll");

        let _ = fs::remove_dir_all(&tmp);
    }
}
