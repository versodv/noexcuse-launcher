use crate::core::ini_editor::{ps_single_quote, run_elevated_powershell};
use crate::core::scanner::{compare_semver, is_excluded_path};
use iced::futures::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;

pub const FG_REPO: &str = "versodv/noexcuse-fg";
pub const SR_REPO: &str = "versodv/noexcuse-sr";
pub const LAUNCHER_REPO: &str = "versodv/noexcuse-launcher";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    pub component: String,
    pub repo: String,
    pub latest_tag: String,
    pub title: String,
    pub published_at: String,
    pub body: String,
    pub zip_name: String,
    pub zip_url: String,
    pub zip_size: u64,
    pub setup_name: String,
    pub setup_url: String,
    pub setup_size: u64,
    pub sums_url: String,
    pub expected_sha256: String,
    pub cached_path: Option<PathBuf>,
    pub is_cached: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum JobUpdate {
    Started { title: String },
    Progress { progress: f32, title: Option<String> },
    Log(String),
    Finished { ok: bool, summary: String },
    SelfUpdateReady(PathBuf),
}

pub fn build_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(format!("NoExcuseLauncher/{}", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub fn resolve_package_script_dir(tag_dir: &Path) -> Option<PathBuf> {
    if is_excluded_path(tag_dir) || !tag_dir.is_dir() {
        return None;
    }
    if tag_dir.join("install_game.ps1").is_file() {
        return Some(tag_dir.to_path_buf());
    }
    if let Ok(rd) = fs::read_dir(tag_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && p.join("install_game.ps1").is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_best_cached_package(pkg_root: &Path, comp: &str) -> Option<(String, PathBuf)> {
    let comp_dir = pkg_root.join(comp);
    let rd = fs::read_dir(&comp_dir).ok()?;
    let mut best: Option<(String, PathBuf)> = None;
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let tag = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if let Some(resolved) = resolve_package_script_dir(&p) {
            let replace = best
                .as_ref()
                .map(|(bt, _)| compare_semver(&tag, bt) > 0)
                .unwrap_or(true);
            if replace {
                best = Some((tag, resolved));
            }
        }
    }
    best
}

pub fn cached_release_info(comp: &str, repo: &str, pkg_root: &Path) -> ReleaseInfo {
    let mut ri = ReleaseInfo {
        component: comp.to_string(),
        repo: repo.to_string(),
        ..Default::default()
    };
    if let Some((tag, path)) = find_best_cached_package(pkg_root, comp) {
        ri.latest_tag = tag;
        ri.cached_path = Some(path);
        ri.is_cached = true;
    }
    ri
}

pub async fn fetch_latest_release(
    client: &reqwest::Client,
    comp: &str,
    repo: &str,
    pkg_root: &Path,
) -> ReleaseInfo {
    let mut ri = cached_release_info(comp, repo, pkg_root);
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = match client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            ri.error = Some(format!("Network error: {e}"));
            return ri;
        }
    };

    if !resp.status().is_success() {
        ri.error = Some(if resp.status().as_u16() == 404 {
            "No published release yet".into()
        } else {
            format!("GitHub API HTTP {}", resp.status().as_u16())
        });
        return ri;
    }

    let Ok(j) = resp.json::<serde_json::Value>().await else {
        ri.error = Some("Invalid GitHub JSON".into());
        return ri;
    };

    if let Some(tag) = j.get("tag_name").and_then(|v| v.as_str()) {
        ri.latest_tag = tag.to_string();
    }
    ri.title = j
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&ri.latest_tag)
        .to_string();
    ri.published_at = j
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    ri.body = j
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if let Some(assets) = j.get("assets").and_then(|v| v.as_array()) {
        for a in assets {
            let nm = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let dl = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let sz = a.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            let nl = nm.to_ascii_lowercase();
            if nl.ends_with(".zip") && ri.zip_url.is_empty() {
                ri.zip_name = nm.to_string();
                ri.zip_url = dl.to_string();
                ri.zip_size = sz;
            } else if nl.ends_with(".exe") && nl.contains("setup") && ri.setup_url.is_empty() {
                ri.setup_name = nm.to_string();
                ri.setup_url = dl.to_string();
                ri.setup_size = sz;
            } else if nl == "sha256sums.txt" {
                ri.sums_url = dl.to_string();
            }
        }
    }

    let exact_dir = pkg_root.join(comp).join(&ri.latest_tag);
    if let Some(resolved) = resolve_package_script_dir(&exact_dir) {
        ri.cached_path = Some(resolved);
        ri.is_cached = true;
    } else {
        ri.cached_path = None;
        ri.is_cached = false;
    }
    ri
}

fn lookup_sha_in_sums(sums_text: &str, file_name: &str) -> Option<String> {
    let target = file_name.trim().to_ascii_lowercase();
    if target.is_empty() {
        return None;
    }
    let slash_target = format!("/{target}");
    let bslash_target = format!("\\{target}");
    for raw in sums_text.lines() {
        let t = raw.trim().trim_start_matches('\u{feff}');
        let (Some(hash_raw), Some(rest_raw)) = (t.get(..64), t.get(64..)) else {
            continue;
        };
        if !rest_raw.starts_with(char::is_whitespace) {
            continue;
        }
        let hash = hash_raw.to_ascii_lowercase();
        if !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let rest = rest_raw
            .trim()
            .trim_start_matches('*')
            .trim()
            .to_ascii_lowercase();
        if rest == target || rest.ends_with(&slash_target) || rest.ends_with(&bslash_target) {
            return Some(hash);
        }
    }
    None
}

async fn fetch_expected_sha256(
    client: &reqwest::Client,
    sums_url: &str,
    file_name: &str,
    tx: &mpsc::UnboundedSender<JobUpdate>,
) -> Result<String, String> {
    let _ = tx.send(JobUpdate::Log(
        "Fetching SHA256SUMS.txt from GitHub...".into(),
    ));
    let resp = client
        .get(sums_url)
        .send()
        .await
        .map_err(|e| format!("SHA-256 verification failed: could not fetch SHA256SUMS.txt ({e})"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "SHA-256 verification failed: SHA256SUMS.txt returned HTTP {}",
            resp.status().as_u16()
        ));
    }
    let sums_txt = resp
        .text()
        .await
        .map_err(|e| format!("SHA-256 verification failed: could not read SHA256SUMS.txt ({e})"))?;
    lookup_sha_in_sums(&sums_txt, file_name).ok_or_else(|| {
        format!(
            "SHA-256 verification failed: '{file_name}' not found in SHA256SUMS.txt"
        )
    })
}

pub fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| format!("Failed to open for SHA-256: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn extract_zip_pure(zip_path: &Path, dst_dir: &Path) -> Result<(), String> {
    if dst_dir.exists() {
        let _ = fs::remove_dir_all(dst_dir);
    }
    fs::create_dir_all(dst_dir).map_err(|e| format!("Create dir failed: {e}"))?;

    let file = File::open(zip_path).map_err(|e| format!("Open ZIP failed: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid ZIP archive: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("ZIP entry error: {e}"))?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dst_dir.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| format!("mkdir failed: {e}"))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
            }
            let mut out_file = File::create(&out_path).map_err(|e| format!("create file failed: {e}"))?;
            std::io::copy(&mut entry, &mut out_file).map_err(|e| format!("extract failed: {e}"))?;
        }
    }
    Ok(())
}

pub async fn download_and_verify_package(
    client: &reqwest::Client,
    ri: &mut ReleaseInfo,
    pkg_root: &Path,
    tx: &mpsc::UnboundedSender<JobUpdate>,
    progress_base: f32,
    progress_span: f32,
) -> Result<PathBuf, String> {
    if ri.zip_url.is_empty() || ri.latest_tag.is_empty() {
        return Err(format!("No ZIP asset available for {}", ri.repo));
    }

    let comp_dir = pkg_root.join(&ri.component);
    let dst_dir = comp_dir.join(&ri.latest_tag);
    let zip_name = if ri.zip_name.is_empty() {
        "pkg.zip".to_string()
    } else {
        ri.zip_name.clone()
    };
    let tmp_zip = comp_dir.join(&zip_name);
    let _ = fs::create_dir_all(&comp_dir);

    let expected_hash = if !ri.sums_url.is_empty() {
        let h = fetch_expected_sha256(client, &ri.sums_url, &zip_name, tx).await?;
        ri.expected_sha256 = h.clone();
        Some(h)
    } else {
        None
    };

    let _ = tx.send(JobUpdate::Log(format!(
        "Downloading {} ({})...",
        zip_name, ri.latest_tag
    )));
    let _ = tx.send(JobUpdate::Progress {
        progress: progress_base + progress_span * 0.08,
        title: None,
    });

    let resp = client
        .get(&ri.zip_url)
        .send()
        .await
        .map_err(|e| format!("Download request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download failed (HTTP {})", resp.status().as_u16()));
    }

    let total = resp.content_length().unwrap_or(ri.zip_size).max(1);
    let mut out_file = File::create(&tmp_zip).map_err(|e| format!("Create temp ZIP failed: {e}"))?;
    let mut stream = resp.bytes_stream();
    let mut got: u64 = 0;
    let mut last_pct = 0u32;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Stream read failed: {e}"))?;
        out_file
            .write_all(&bytes)
            .map_err(|e| format!("Write ZIP failed: {e}"))?;
        got += bytes.len() as u64;
        let pct = ((got * 100) / total).min(100) as u32;
        if pct >= last_pct + 5 {
            last_pct = pct;
            let mapped = progress_base + progress_span * (0.08 + 0.67 * (pct as f32 / 100.0));
            let _ = tx.send(JobUpdate::Progress {
                progress: mapped,
                title: None,
            });
        }
    }
    drop(out_file);

    let _ = tx.send(JobUpdate::Log("Verifying SHA-256 checksum...".into()));
    let _ = tx.send(JobUpdate::Progress {
        progress: progress_base + progress_span * 0.80,
        title: None,
    });

    let actual_hash = sha256_file_hex(&tmp_zip)?;
    if let Some(ref exp) = expected_hash {
        if !actual_hash.eq_ignore_ascii_case(exp) {
            let _ = fs::remove_file(&tmp_zip);
            return Err(format!(
                "SHA-256 MISMATCH! Expected {exp}, got {actual_hash}"
            ));
        }
        let _ = tx.send(JobUpdate::Log(format!(
            "[OK] SHA-256 verified: {}...",
            &actual_hash[..16]
        )));
    } else {
        let _ = tx.send(JobUpdate::Log(format!(
            "[INFO] SHA-256: {}... (no SHA256SUMS.txt asset)",
            &actual_hash[..16]
        )));
    }

    let _ = tx.send(JobUpdate::Log("Extracting package to local cache...".into()));
    let _ = tx.send(JobUpdate::Progress {
        progress: progress_base + progress_span * 0.90,
        title: None,
    });

    let tmp_zip_clone = tmp_zip.clone();
    let dst_dir_clone = dst_dir.clone();
    let extract_res =
        tokio::task::spawn_blocking(move || extract_zip_pure(&tmp_zip_clone, &dst_dir_clone))
            .await
            .map_err(|e| format!("Extract task error: {e}"))?;
    let _ = fs::remove_file(&tmp_zip);
    extract_res?;

    let resolved = resolve_package_script_dir(&dst_dir)
        .ok_or_else(|| "install_game.ps1 not found inside extracted package!".to_string())?;
    ri.cached_path = Some(resolved.clone());
    ri.is_cached = true;

    let _ = tx.send(JobUpdate::Log(format!(
        "[OK] Package ready: {}",
        ri.latest_tag
    )));
    let _ = tx.send(JobUpdate::Progress {
        progress: progress_base + progress_span,
        title: None,
    });

    Ok(resolved)
}

pub async fn download_launcher_setup(
    client: &reqwest::Client,
    ri: &mut ReleaseInfo,
    pkg_root: &Path,
    tx: &mpsc::UnboundedSender<JobUpdate>,
) -> Result<PathBuf, String> {
    if ri.setup_url.is_empty() || ri.latest_tag.is_empty() {
        return Err(format!("No Setup EXE release asset available for {}", ri.repo));
    }

    let dst_dir = pkg_root.join("launcher").join(&ri.latest_tag);
    let setup_name = if ri.setup_name.is_empty() {
        "NoExcuseLauncher-Setup.exe".to_string()
    } else {
        ri.setup_name.clone()
    };
    let dst_exe = dst_dir.join(&setup_name);
    fs::create_dir_all(&dst_dir).map_err(|e| format!("Failed to create launcher cache dir: {e}"))?;

    let expected_hash = if !ri.sums_url.is_empty() {
        let h = fetch_expected_sha256(client, &ri.sums_url, &setup_name, tx).await?;
        ri.expected_sha256 = h.clone();
        Some(h)
    } else {
        None
    };

    let _ = tx.send(JobUpdate::Log(format!(
        "Downloading {} ({})...",
        setup_name, ri.latest_tag
    )));
    let _ = tx.send(JobUpdate::Progress {
        progress: 12.0,
        title: Some(format!("Downloading NoExcuse Launcher {}...", ri.latest_tag)),
    });

    let resp = client
        .get(&ri.setup_url)
        .send()
        .await
        .map_err(|e| format!("Setup download request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Setup download failed (HTTP {})",
            resp.status().as_u16()
        ));
    }

    let total = resp.content_length().unwrap_or(ri.setup_size).max(1);
    let mut out_file =
        File::create(&dst_exe).map_err(|e| format!("Failed to create setup file: {e}"))?;
    let mut stream = resp.bytes_stream();
    let mut got: u64 = 0;
    let mut last_pct = 0u32;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Stream read failed: {e}"))?;
        out_file
            .write_all(&bytes)
            .map_err(|e| format!("Write setup failed: {e}"))?;
        got += bytes.len() as u64;
        let pct = ((got * 100) / total).min(100) as u32;
        if pct >= last_pct + 5 {
            last_pct = pct;
            let mapped = 12.0 + 74.0 * (pct as f32 / 100.0);
            let _ = tx.send(JobUpdate::Progress {
                progress: mapped,
                title: None,
            });
        }
    }
    drop(out_file);

    let _ = tx.send(JobUpdate::Log("Verifying Setup SHA-256 checksum...".into()));
    let _ = tx.send(JobUpdate::Progress {
        progress: 92.0,
        title: None,
    });

    let actual_hash = sha256_file_hex(&dst_exe)?;
    if let Some(ref exp) = expected_hash {
        if !actual_hash.eq_ignore_ascii_case(exp) {
            let _ = fs::remove_file(&dst_exe);
            return Err(format!(
                "SHA-256 MISMATCH! Expected {exp}, got {actual_hash}"
            ));
        }
        let _ = tx.send(JobUpdate::Log(format!(
            "[OK] Setup SHA-256 verified: {}...",
            &actual_hash[..16]
        )));
    } else {
        let _ = tx.send(JobUpdate::Log(format!(
            "[INFO] Setup SHA-256: {}... (no SHA256SUMS.txt asset)",
            &actual_hash[..16]
        )));
    }

    let _ = tx.send(JobUpdate::Progress {
        progress: 100.0,
        title: None,
    });
    Ok(dst_exe)
}

#[cfg(windows)]
pub fn launch_silent_self_update(setup_path: &Path) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = setup_path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let params: Vec<u16> = "/S\0".encode_utf16().collect();
    let dir: Vec<u16> = setup_path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            dir.as_ptr(),
            SW_SHOWNORMAL,
        ) as isize
    };
    if res > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecuteW failed (code {res})"))
    }
}

#[cfg(not(windows))]
pub fn launch_silent_self_update(_setup_path: &Path) -> Result<(), String> {
    Err("Self-update is only supported on Windows.".into())
}

fn dir_needs_admin(dir: &Path) -> bool {
    let probe = dir.join(format!(".noexcuse_write_test_{}", std::process::id()));
    match fs::OpenOptions::new()
        .create(true)
        .write(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            false
        }
        Err(e) => e.kind() == std::io::ErrorKind::PermissionDenied,
    }
}

pub async fn run_install_script(
    pkg_dir: &Path,
    target_dir: &Path,
    uninstall: bool,
    tx: &mpsc::UnboundedSender<JobUpdate>,
) -> Result<(), String> {
    if is_excluded_path(target_dir) {
        return Err("Access to this path is restricted.".into());
    }

    let script = pkg_dir.join("install_game.ps1");
    let script_txt = fs::read_to_string(&script).unwrap_or_default();
    let supports_exact = script_txt.contains("$ExactDir");
    let ps_inner = format!(
        "& {} -GameDir {}{} -NoGui{}; exit $LASTEXITCODE",
        ps_single_quote(&script.to_string_lossy()),
        ps_single_quote(&target_dir.to_string_lossy()),
        if supports_exact { " -ExactDir" } else { "" },
        if uninstall { " -Uninstall" } else { "" }
    );

    if dir_needs_admin(target_dir) {
        let _ = tx.send(JobUpdate::Log(
            "[INFO] Target folder requires Administrator permission (UAC)...".into(),
        ));
        let ps_clone = ps_inner.clone();
        let rc = tokio::task::spawn_blocking(move || run_elevated_powershell(&ps_clone))
            .await
            .map_err(|e| format!("UAC task failed: {e}"))??;
        if rc == 0 {
            let _ = tx.send(JobUpdate::Log(if uninstall {
                "[OK] Elevated uninstall finished.".into()
            } else {
                "[OK] Elevated install finished.".into()
            }));
            return Ok(());
        }
        return Err(format!("Elevated installer failed (exit code {rc})"));
    }

    let _ = tx.send(JobUpdate::Log(format!(
        "> powershell -NoProfile -ExecutionPolicy Bypass -Command \"{ps_inner}\""
    )));

    let mut cmd = tokio::process::Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        &ps_inner,
    ])
    .current_dir(pkg_dir)
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start PowerShell: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let tx_out = tx.clone();
    let h_out = tokio::spawn(async move {
        if let Some(out) = stdout {
            let mut reader = BufReader::new(out).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if !line.trim().is_empty() {
                    let _ = tx_out.send(JobUpdate::Log(line));
                }
            }
        }
    });

    let tx_err = tx.clone();
    let h_err = tokio::spawn(async move {
        if let Some(err) = stderr {
            let mut reader = BufReader::new(err).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if !line.trim().is_empty() {
                    let _ = tx_err.send(JobUpdate::Log(format!("[ERR] {line}")));
                }
            }
        }
    });

    let status = child
        .wait()
        .await
        .map_err(|e| format!("Installer wait failed: {e}"))?;
    let _ = h_out.await;
    let _ = h_err.await;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "Installer exited with code {}",
            status.code().unwrap_or(-1)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H1: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const H2: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

    #[test]
    fn lookup_sha_exact_and_path_boundaries() {
        let sums = format!(
            "\u{feff}{H1}  other_pkg.zip\n{H2} *dist/pkg.zip\n"
        );
        assert_eq!(lookup_sha_in_sums(&sums, "pkg.zip").as_deref(), Some(H2));
        assert_eq!(lookup_sha_in_sums(&sums, "other_pkg.zip").as_deref(), Some(H1));

        // Must NOT match partial suffix without path boundary
        let only_other = format!("{H1}  other_pkg.zip\n");
        assert_eq!(lookup_sha_in_sums(&only_other, "pkg.zip"), None);
    }

    #[test]
    fn lookup_sha_windows_backslash_and_case_insensitive() {
        let upper = H1.to_ascii_uppercase();
        let sums = format!("{upper}  release\\NoExcuseLauncher-Setup.exe\r\n");
        assert_eq!(
            lookup_sha_in_sums(&sums, "noexcuseLauncher-setup.exe").as_deref(),
            Some(H1)
        );
    }

    #[test]
    fn lookup_sha_rejects_malformed_lines() {
        let sums = format!(
            "not-a-valid-hash  pkg.zip\n\
             zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz  pkg.zip\n\
             {H1}pkg.zip\n\
             şğıöüçŞĞİÖÜÇ  pkg.zip\n"
        );
        assert_eq!(lookup_sha_in_sums(&sums, "pkg.zip"), None);
    }
}
