//! Core Zero-UAC installation, update, and uninstallation engine for CastPlay.
//!
//! Install layout (per-user, zero elevation required):
//! - `%LocalAppData%\Programs\CastPlay\CastPlay.exe`
//! - `%LocalAppData%\Programs\CastPlay\Update.exe` (self-copy for uninstall & repairs)
//! - `%LocalAppData%\Programs\CastPlay\icons\icon.ico`
//! - `%LocalAppData%\Programs\CastPlay\engine\uxplay.exe` (+ GStreamer runtime)
//! - `%LocalAppData%\Programs\CastPlay\engine\.engine-version`
//!
//! User settings in `%LocalAppData%\AirPlayReceiver\settings.json` are always preserved
//! across installs, updates, and standard uninstalls (only removed with `--purge-data`).

use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Deserialize;

use crate::http;

pub const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/Goichi24/CastPlay/releases/latest";
pub const DEFAULT_ENGINE_VERSION: &str = "1.74";
pub const ENGINE_VERSION_MARKER: &str = ".engine-version";
pub const UNINSTALL_REG_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\CastPlay";
pub const STARTUP_REG_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const EMBEDDED_ICON_ICO: &[u8] = include_bytes!("../../../assets/icon.ico");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallerCli {
    pub uninstall: bool,
    pub purge_data: bool,
    pub silent: bool,
    pub update_only: bool,
}

impl InstallerCli {
    pub fn parse<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut cli = Self {
            uninstall: false,
            purge_data: false,
            silent: false,
            update_only: false,
        };
        for arg in args.into_iter().skip(1) {
            let a = arg.as_ref();
            if a.eq_ignore_ascii_case("--uninstall") || a.eq_ignore_ascii_case("/uninstall") {
                cli.uninstall = true;
            } else if a.eq_ignore_ascii_case("--purge-data") {
                cli.purge_data = true;
            } else if a.eq_ignore_ascii_case("--silent") || a.eq_ignore_ascii_case("/s") {
                cli.silent = true;
            } else if a.eq_ignore_ascii_case("--update") {
                cli.update_only = true;
            }
        }
        cli
    }
}

#[derive(Debug, Clone)]
pub struct ProgressUpdate {
    pub status: String,
    pub detail: String,
    /// `None` = indeterminate shimmer animation; `Some(0.0..=1.0)` = determinate bar.
    pub progress: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct UpdateManifest {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub engine_version: String,
    #[serde(default)]
    pub app_exe_name: String,
    #[serde(default)]
    pub app_sha256: String,
    #[serde(default)]
    pub engine_zip_name: String,
    #[serde(default)]
    pub engine_sha256: String,
}

#[derive(Debug, Clone)]
pub struct ResolvedReleasePlan {
    pub version: String,
    pub engine_version: String,
    pub app_asset_name: String,
    pub app_url: String,
    pub app_sha256: String,
    pub engine_asset_name: Option<String>,
    pub engine_url: Option<String>,
    pub engine_sha256: Option<String>,
}

/// Validates and normalizes a 64-char hex SHA-256 string to lowercase.
pub fn normalize_sha256(raw: &str) -> Option<String> {
    let clean = raw.trim().to_ascii_lowercase();
    if clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(clean)
    } else {
        None
    }
}

/// Parses `SHA256SUMS.txt` (`<64-hex>  <filename>`) into lowercase filename -> sha256 map.
pub fn parse_sha256_sums(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(file) = parts.next() else { continue };
        if let Some(clean_hash) = normalize_sha256(hash) {
            let clean_file = file
                .trim_start_matches('*')
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(file)
                .to_ascii_lowercase();
            map.insert(clean_file, clean_hash);
        }
    }
    map
}

/// Resolves the default per-user Zero-UAC install directory: `%LocalAppData%\Programs\CastPlay`.
pub fn install_dir() -> Result<PathBuf, String> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "LOCALAPPDATA environment variable is not set.".to_string())?;
    Ok(PathBuf::from(local_app_data)
        .join("Programs")
        .join("CastPlay"))
}

/// Resolves the user settings directory: `%LocalAppData%\AirPlayReceiver`.
pub fn user_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("AirPlayReceiver"))
}

/// Returns `true` when `engine\uxplay.exe` exists and `.engine-version` matches `target_version`.
pub fn is_engine_up_to_date(engine_dir: &Path, target_version: &str) -> bool {
    let uxplay = engine_dir.join("uxplay.exe");
    if !uxplay.is_file() {
        return false;
    }
    let marker = engine_dir.join(ENGINE_VERSION_MARKER);
    let Ok(installed) = fs::read_to_string(marker) else {
        return false;
    };
    !target_version.trim().is_empty() && installed.trim() == target_version.trim()
}

/// Verifies `actual_sha` against `expected_sha` and deletes `file_path` immediately on mismatch.
pub fn verify_downloaded_sha256(
    file_path: &Path,
    actual_sha: &str,
    expected_sha: &str,
    label: &str,
) -> Result<(), String> {
    let Some(expected) = normalize_sha256(expected_sha) else {
        let _ = fs::remove_file(file_path);
        return Err(format!("Missing SHA-256 checksum for {label}; aborted for safety."));
    };
    if !actual_sha.eq_ignore_ascii_case(&expected) {
        let _ = fs::remove_file(file_path);
        return Err(format!(
            "Integrity check failed for {label} (SHA-256 mismatch)."
        ));
    }
    Ok(())
}

/// Resolves downloadable asset URLs and verified SHA-256 hashes from release + manifest + checksums.
pub fn resolve_release_plan(
    release: &GitHubRelease,
    manifest: Option<&UpdateManifest>,
    checksums: &HashMap<String, String>,
) -> Result<ResolvedReleasePlan, String> {
    let version = manifest
        .map(|m| m.version.trim())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| release.tag_name.trim().trim_start_matches(['v', 'V']))
        .to_string();

    let engine_version = manifest
        .map(|m| m.engine_version.trim())
        .filter(|v| !v.is_empty())
        .unwrap_or(DEFAULT_ENGINE_VERSION)
        .to_string();

    let preferred_app_name = manifest
        .map(|m| m.app_exe_name.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("CastPlay.exe");

    let app_asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(preferred_app_name))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case("CastPlay.exe"))
        })
        .ok_or_else(|| "Release does not contain CastPlay.exe".to_string())?;

    let app_sha256 = manifest
        .and_then(|m| normalize_sha256(&m.app_sha256))
        .or_else(|| {
            checksums
                .get(&app_asset.name.to_ascii_lowercase())
                .and_then(|s| normalize_sha256(s))
        })
        .ok_or_else(|| "Missing SHA-256 checksum for CastPlay.exe".to_string())?;

    let preferred_engine_name = manifest
        .map(|m| m.engine_zip_name.trim())
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("CastPlay-Engine-v{engine_version}.zip"));

    let engine_asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&preferred_engine_name))
        .or_else(|| {
            release.assets.iter().find(|a| {
                let lower = a.name.to_ascii_lowercase();
                lower.starts_with("castplay-engine-") && lower.ends_with(".zip")
            })
        });

    let (engine_asset_name, engine_url, engine_sha256) = if let Some(asset) = engine_asset {
        let sha = manifest
            .and_then(|m| normalize_sha256(&m.engine_sha256))
            .or_else(|| {
                checksums
                    .get(&asset.name.to_ascii_lowercase())
                    .and_then(|s| normalize_sha256(s))
            });
        (
            Some(asset.name.clone()),
            Some(asset.browser_download_url.clone()),
            sha,
        )
    } else {
        (None, None, None)
    };

    Ok(ResolvedReleasePlan {
        version,
        engine_version,
        app_asset_name: app_asset.name.clone(),
        app_url: app_asset.browser_download_url.clone(),
        app_sha256,
        engine_asset_name,
        engine_url,
        engine_sha256,
    })
}

/// Safely extracts a ZIP archive into `dest_dir`, rejecting any Zip-Slip path traversal entries.
pub fn extract_zip_safely<F>(
    zip_path: &Path,
    dest_dir: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(usize, usize),
{
    let file = File::open(zip_path).map_err(|e| format!("Failed to open engine archive: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Corrupted engine archive: {e}"))?;
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to create engine directory: {e}"))?;

    let total = archive.len().max(1);
    for idx in 0..archive.len() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Installation cancelled.".to_string());
        }
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| format!("Failed to read archive entry: {e}"))?;

        let raw_name = entry.name().replace('\\', "/");
        let rel_path = Path::new(&raw_name);
        if rel_path.is_absolute()
            || rel_path.components().any(|c| {
                matches!(
                    c,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return Err(format!("Unsafe archive path rejected: {raw_name}"));
        }

        let out_path = dest_dir.join(rel_path);
        if entry.is_dir() || raw_name.ends_with('/') {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed to create folder {}: {e}", out_path.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    format!("Failed to create folder {}: {e}", parent.display())
                })?;
            }
            let mut out_file = File::create(&out_path).map_err(|e| {
                format!("Failed to write engine file {}: {e}", out_path.display())
            })?;
            io::copy(&mut entry, &mut out_file).map_err(|e| {
                format!("Failed to extract engine file {}: {e}", out_path.display())
            })?;
        }
        on_progress(idx + 1, total);
    }

    Ok(())
}

/// Atomically installs `staged_tmp` into `target_exe`, backing up & rolling back if swap fails.
pub fn atomic_install_binary(staged_tmp: &Path, target_exe: &Path) -> Result<(), String> {
    if let Some(parent) = target_exe.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create install folder: {e}"))?;
    }
    let old_path = target_exe.with_extension("exe.old");
    let _ = fs::remove_file(&old_path);

    let had_existing = target_exe.exists();
    if had_existing {
        fs::rename(target_exe, &old_path)
            .map_err(|e| format!("CastPlay.exe is currently in use ({e})."))?;
    }

    if let Err(e) = fs::rename(staged_tmp, target_exe) {
        if had_existing {
            let _ = fs::rename(&old_path, target_exe);
        }
        let _ = fs::remove_file(staged_tmp);
        return Err(format!("Failed to install CastPlay.exe: {e}"));
    }

    let _ = fs::remove_file(&old_path);
    Ok(())
}

/// Formats bytes into human-readable MB/KB text for the splash progress bar.
pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KB", (bytes / 1024).max(1))
    }
}

/// Terminates running processes matching `target_names` cleanly via Win32 Toolhelp (zero console flash).
#[cfg(windows)]
pub fn terminate_running_processes(target_names: &[&str]) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
        PROCESS_TERMINATE,
    };

    let current_pid = std::process::id();
    let mut terminated_any = false;

    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if entry.th32ProcessID != current_pid
                    && target_names
                        .iter()
                        .any(|t| exe_name.eq_ignore_ascii_case(t))
                {
                    if let Ok(proc_h) = OpenProcess(
                        PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
                        false,
                        entry.th32ProcessID,
                    ) {
                        let _ = TerminateProcess(proc_h, 0);
                        let _ = WaitForSingleObject(proc_h, 2500);
                        let _ = CloseHandle(proc_h);
                        terminated_any = true;
                    }
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }

    if terminated_any {
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(not(windows))]
pub fn terminate_running_processes(_target_names: &[&str]) {}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Creates a standard Windows `.lnk` shortcut using Win32 COM (`IShellLinkW` + `IPersistFile`).
#[cfg(windows)]
fn create_shortcut(
    lnk_path: &Path,
    target_exe: &Path,
    working_dir: &Path,
    description: &str,
    icon_path: &Path,
) -> Result<(), String> {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    if let Some(parent) = lnk_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create shortcut directory: {e}"))?;
    }

    unsafe {
        let init_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let did_init = init_hr.is_ok();

        let res = (|| -> Result<(), String> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("COM ShellLink init failed: {e}"))?;

            let target_w = to_wide_null(&target_exe.to_string_lossy());
            let dir_w = to_wide_null(&working_dir.to_string_lossy());
            let desc_w = to_wide_null(description);
            let icon_w = to_wide_null(&icon_path.to_string_lossy());
            let lnk_w = to_wide_null(&lnk_path.to_string_lossy());

            link.SetPath(PCWSTR(target_w.as_ptr()))
                .map_err(|e| format!("SetPath failed: {e}"))?;
            link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()))
                .map_err(|e| format!("SetWorkingDirectory failed: {e}"))?;
            link.SetDescription(PCWSTR(desc_w.as_ptr()))
                .map_err(|e| format!("SetDescription failed: {e}"))?;
            link.SetIconLocation(PCWSTR(icon_w.as_ptr()), 0)
                .map_err(|e| format!("SetIconLocation failed: {e}"))?;

            let persist: IPersistFile = link
                .cast()
                .map_err(|e| format!("IPersistFile query failed: {e}"))?;
            persist
                .Save(PCWSTR(lnk_w.as_ptr()), true)
                .map_err(|e| format!("Failed to save shortcut {}: {e}", lnk_path.display()))?;
            Ok(())
        })();

        if did_init {
            CoUninitialize();
        }
        res
    }
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop").join("CastPlay.lnk"))
}

fn start_menu_dir_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| {
        PathBuf::from(p)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("CastPlay")
    })
}

fn compute_dir_size_kb(dir: &Path) -> u32 {
    fn walk(p: &Path) -> u64 {
        let Ok(entries) = fs::read_dir(p) else {
            return 0;
        };
        let mut total = 0u64;
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    total += walk(&path);
                } else {
                    total += meta.len();
                }
            }
        }
        total
    }
    ((walk(dir) / 1024).max(1)).min(u32::MAX as u64) as u32
}

#[cfg(windows)]
fn register_uninstall_entry(
    app_dir: &Path,
    castplay_exe: &Path,
    update_exe: &Path,
    version: &str,
) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(UNINSTALL_REG_SUBKEY)
        .map_err(|e| format!("Failed to register uninstall key: {e}"))?;

    let display_icon = format!("{},0", castplay_exe.display());
    let uninstall_cmd = format!("\"{}\" --uninstall", update_exe.display());
    let quiet_uninstall_cmd = format!("\"{}\" --uninstall --silent", update_exe.display());
    let size_kb = compute_dir_size_kb(app_dir);

    let _ = key.set_value(
        "DisplayName",
        &"CastPlay — Wireless Screen Mirroring for Windows 11",
    );
    let _ = key.set_value("DisplayVersion", &version);
    let _ = key.set_value("Publisher", &"By.Goichi24");
    let _ = key.set_value("InstallLocation", &app_dir.to_string_lossy().to_string());
    let _ = key.set_value("DisplayIcon", &display_icon);
    let _ = key.set_value("UninstallString", &uninstall_cmd);
    let _ = key.set_value("QuietUninstallString", &quiet_uninstall_cmd);
    let _ = key.set_value("URLInfoAbout", &"https://github.com/Goichi24/CastPlay");
    let _ = key.set_value("NoModify", &1u32);
    let _ = key.set_value("NoRepair", &1u32);
    let _ = key.set_value("EstimatedSize", &size_kb);
    Ok(())
}

/// Copies the currently running installer binary to `%LocalAppData%\Programs\CastPlay\Update.exe`
/// (skipping cleanly if already executing directly from `Update.exe`).
fn copy_self_to_update_exe(target_update_exe: &Path) -> Result<(), String> {
    let current = std::env::current_exe()
        .map_err(|e| format!("Cannot locate running installer executable: {e}"))?;
    let same_file = fs::canonicalize(&current)
        .ok()
        .zip(fs::canonicalize(target_update_exe).ok())
        .is_some_and(|(a, b)| a == b);
    if same_file {
        return Ok(());
    }
    let tmp = target_update_exe.with_extension("exe.tmp");
    fs::copy(&current, &tmp)
        .map_err(|e| format!("Failed to stage Update.exe: {e}"))?;
    let _ = fs::remove_file(target_update_exe);
    if fs::rename(&tmp, target_update_exe).is_err() {
        let _ = fs::copy(&tmp, target_update_exe);
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

/// Executes the complete One-Click Zero-UAC installation / update flow.
pub fn run_install<F>(cancel: &AtomicBool, mut report: F) -> Result<(), String>
where
    F: FnMut(ProgressUpdate),
{
    report(ProgressUpdate {
        status: "Checking for updates...".to_string(),
        detail: "Connecting to GitHub Releases...".to_string(),
        progress: None,
    });

    // 1. Gracefully stop any running CastPlay / UxPlay instances so binaries are unlocked
    terminate_running_processes(&["CastPlay.exe", "uxplay.exe", "AirPlayReceiver.exe"]);

    if cancel.load(Ordering::Relaxed) {
        return Err("Installation cancelled.".to_string());
    }

    // 2. Fetch latest GitHub Release + update-manifest.json (with SHA256SUMS.txt fallback)
    let release_json = http::get_text(
        GITHUB_LATEST_RELEASE_URL,
        Some("application/vnd.github+json"),
        cancel,
    )?;
    let release: GitHubRelease = serde_json::from_str(&release_json)
        .map_err(|e| format!("Invalid release metadata: {e}"))?;

    let mut manifest: Option<UpdateManifest> = None;
    let mut checksums: HashMap<String, String> = HashMap::new();

    if let Some(m_asset) = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("update-manifest.json"))
    {
        if let Ok(m_text) = http::get_text(&m_asset.browser_download_url, None, cancel) {
            if let Ok(m) = serde_json::from_str::<UpdateManifest>(&m_text) {
                if !m.app_exe_name.is_empty() {
                    if let Some(sha) = normalize_sha256(&m.app_sha256) {
                        checksums.insert(m.app_exe_name.to_ascii_lowercase(), sha);
                    }
                }
                if !m.engine_zip_name.is_empty() {
                    if let Some(sha) = normalize_sha256(&m.engine_sha256) {
                        checksums.insert(m.engine_zip_name.to_ascii_lowercase(), sha);
                    }
                }
                manifest = Some(m);
            }
        }
    }

    if let Some(sums_asset) = release.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower == "sha256sums.txt" || lower.ends_with(".sha256")
    }) {
        if let Ok(sums_text) = http::get_text(&sums_asset.browser_download_url, None, cancel) {
            for (k, v) in parse_sha256_sums(&sums_text) {
                checksums.entry(k).or_insert(v);
            }
        }
    }

    let plan = resolve_release_plan(&release, manifest.as_ref(), &checksums)?;
    let app_dir = install_dir()?;
    fs::create_dir_all(&app_dir)
        .map_err(|e| format!("Failed to create install folder {}: {e}", app_dir.display()))?;

    // 3. Download & verify CastPlay.exe
    let castplay_exe = app_dir.join("CastPlay.exe");
    let app_tmp = app_dir.join("CastPlay.exe.tmp");
    let _ = fs::remove_file(&app_tmp);

    let dl_status = format!("Downloading CastPlay v{}...", plan.version);
    report(ProgressUpdate {
        status: dl_status.clone(),
        detail: "Starting download...".to_string(),
        progress: Some(0.0),
    });

    let actual_app_sha = http::download_to_file(&plan.app_url, &app_tmp, cancel, |done, total| {
        let (frac, detail) = match total {
            Some(tot) if tot > 0 => {
                let p = (done as f64 / tot as f64).clamp(0.0, 1.0) as f32;
                (
                    Some(p),
                    format!(
                        "{} / {} ({}%)",
                        format_bytes(done),
                        format_bytes(tot),
                        (p * 100.0).round() as u32
                    ),
                )
            }
            _ => (None, format!("Downloaded {}", format_bytes(done))),
        };
        report(ProgressUpdate {
            status: dl_status.clone(),
            detail,
            progress: frac,
        });
    })?;

    report(ProgressUpdate {
        status: format!("Verifying CastPlay v{}...", plan.version),
        detail: "Checking SHA-256 signature...".to_string(),
        progress: Some(1.0),
    });
    verify_downloaded_sha256(&app_tmp, &actual_app_sha, &plan.app_sha256, &plan.app_asset_name)?;
    atomic_install_binary(&app_tmp, &castplay_exe)?;

    // 4. Check & install Media Engine only when missing or version changed
    let engine_dir = app_dir.join("engine");
    if !is_engine_up_to_date(&engine_dir, &plan.engine_version) {
        let Some(engine_url) = &plan.engine_url else {
            return Err("Media Engine package not found in latest release.".to_string());
        };
        let Some(engine_expected_sha) = &plan.engine_sha256 else {
            return Err("Missing SHA-256 checksum for Media Engine package.".to_string());
        };
        let engine_label = plan
            .engine_asset_name
            .as_deref()
            .unwrap_or("CastPlay-Engine.zip");

        let zip_tmp = app_dir.join("CastPlay-Engine.zip.tmp");
        let _ = fs::remove_file(&zip_tmp);

        report(ProgressUpdate {
            status: "Installing Media Engine...".to_string(),
            detail: format!("Downloading {engine_label}..."),
            progress: Some(0.0),
        });

        let actual_engine_sha =
            http::download_to_file(engine_url, &zip_tmp, cancel, |done, total| {
                let (frac, detail) = match total {
                    Some(tot) if tot > 0 => {
                        let p = (done as f64 / tot as f64).clamp(0.0, 1.0) as f32;
                        (
                            Some(p * 0.75),
                            format!(
                                "Downloading engine: {} / {} ({}%)",
                                format_bytes(done),
                                format_bytes(tot),
                                (p * 100.0).round() as u32
                            ),
                        )
                    }
                    _ => (None, format!("Downloading engine: {}", format_bytes(done))),
                };
                report(ProgressUpdate {
                    status: "Installing Media Engine...".to_string(),
                    detail,
                    progress: frac,
                });
            })?;

        report(ProgressUpdate {
            status: "Installing Media Engine...".to_string(),
            detail: "Verifying engine SHA-256 checksum...".to_string(),
            progress: Some(0.76),
        });
        verify_downloaded_sha256(&zip_tmp, &actual_engine_sha, engine_expected_sha, engine_label)?;

        let staging_dir = app_dir.join("engine_staging");
        let _ = fs::remove_dir_all(&staging_dir);

        let extract_res = extract_zip_safely(&zip_tmp, &staging_dir, cancel, |idx, total| {
            let frac = 0.76 + 0.24 * (idx as f32 / total as f32);
            report(ProgressUpdate {
                status: "Installing Media Engine...".to_string(),
                detail: format!("Extracting files ({idx}/{total})..."),
                progress: Some(frac.clamp(0.0, 1.0)),
            });
        });
        let _ = fs::remove_file(&zip_tmp);

        if let Err(e) = extract_res {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(e);
        }

        // Write version marker and atomically swap staging into engine/
        let _ = fs::write(
            staging_dir.join(ENGINE_VERSION_MARKER),
            format!("{}\n", plan.engine_version),
        );
        if engine_dir.exists() {
            let _ = fs::remove_dir_all(&engine_dir);
        }
        fs::rename(&staging_dir, &engine_dir).map_err(|e| {
            let _ = fs::remove_dir_all(&staging_dir);
            format!("Failed to finalize Media Engine folder: {e}")
        })?;
    }

    if cancel.load(Ordering::Relaxed) {
        return Err("Installation cancelled.".to_string());
    }

    // 5. Copy self as Update.exe, write icon.ico, create Shortcuts & register HKCU Uninstall
    report(ProgressUpdate {
        status: "Creating shortcuts...".to_string(),
        detail: "Registering CastPlay in Start Menu & Installed Apps...".to_string(),
        progress: None,
    });

    let icons_dir = app_dir.join("icons");
    let _ = fs::create_dir_all(&icons_dir);
    let icon_ico = icons_dir.join("icon.ico");
    let _ = fs::write(&icon_ico, EMBEDDED_ICON_ICO);

    let update_exe = app_dir.join("Update.exe");
    copy_self_to_update_exe(&update_exe)?;

    #[cfg(windows)]
    {
        let shortcut_icon = if icon_ico.exists() {
            &icon_ico
        } else {
            &castplay_exe
        };
        if let Some(desktop_lnk) = desktop_shortcut_path() {
            let _ = create_shortcut(
                &desktop_lnk,
                &castplay_exe,
                &app_dir,
                "CastPlay — Wireless Screen Mirroring",
                shortcut_icon,
            );
        }
        if let Some(start_dir) = start_menu_dir_path() {
            let start_lnk = start_dir.join("CastPlay.lnk");
            let _ = create_shortcut(
                &start_lnk,
                &castplay_exe,
                &app_dir,
                "CastPlay — Wireless Screen Mirroring",
                shortcut_icon,
            );
        }
        let _ = register_uninstall_entry(&app_dir, &castplay_exe, &update_exe, &plan.version);
    }

    // 6. Launch CastPlay automatically & exit Splash cleanly
    report(ProgressUpdate {
        status: "Starting CastPlay...".to_string(),
        detail: format!("CastPlay v{} is ready!", plan.version),
        progress: Some(1.0),
    });

    std::process::Command::new(&castplay_exe)
        .arg("--relaunch")
        .current_dir(&app_dir)
        .spawn()
        .map_err(|e| format!("Installed successfully, but failed to start CastPlay: {e}"))?;

    std::thread::sleep(Duration::from_millis(350));
    Ok(())
}

/// Executes clean Zero-UAC uninstallation (`Update.exe --uninstall [--purge-data]`).
/// Preserves `%LocalAppData%\AirPlayReceiver\settings.json` unless `purge_data` is `true`.
pub fn run_uninstall<F>(purge_data: bool, mut report: F) -> Result<(), String>
where
    F: FnMut(ProgressUpdate),
{
    report(ProgressUpdate {
        status: "Uninstalling CastPlay...".to_string(),
        detail: "Stopping running processes...".to_string(),
        progress: Some(0.15),
    });

    terminate_running_processes(&["CastPlay.exe", "uxplay.exe", "AirPlayReceiver.exe"]);

    report(ProgressUpdate {
        status: "Uninstalling CastPlay...".to_string(),
        detail: "Removing shortcuts and registry entries...".to_string(),
        progress: Some(0.45),
    });

    if let Some(desktop_lnk) = desktop_shortcut_path() {
        let _ = fs::remove_file(desktop_lnk);
    }
    if let Some(start_dir) = start_menu_dir_path() {
        let _ = fs::remove_dir_all(start_dir);
    }

    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE};
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(UNINSTALL_REG_SUBKEY);
        if let Ok(run_key) = hkcu.open_subkey_with_flags(STARTUP_REG_SUBKEY, KEY_WRITE) {
            let _ = run_key.delete_value("CastPlay");
            let _ = run_key.delete_value("AirPlayReceiver");
        }
    }

    report(ProgressUpdate {
        status: "Uninstalling CastPlay...".to_string(),
        detail: "Removing application files...".to_string(),
        progress: Some(0.75),
    });

    let app_dir = install_dir()?;
    let current_exe = std::env::current_exe().ok();
    let current_canon = current_exe.as_ref().and_then(|p| fs::canonicalize(p).ok());

    if app_dir.exists() {
        if let Ok(entries) = fs::read_dir(&app_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let is_self = current_canon
                    .as_ref()
                    .zip(fs::canonicalize(&path).ok())
                    .is_some_and(|(a, b)| *a == b);
                if is_self {
                    continue;
                }
                if path.is_dir() {
                    let _ = fs::remove_dir_all(&path);
                } else {
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }

    if purge_data {
        if let Some(data_dir) = user_data_dir() {
            let _ = fs::remove_dir_all(data_dir);
        }
    }

    report(ProgressUpdate {
        status: "CastPlay uninstalled.".to_string(),
        detail: if purge_data {
            "All files and settings have been removed.".to_string()
        } else {
            "Application removed (user settings preserved).".to_string()
        },
        progress: Some(1.0),
    });

    // Schedule clean self-deletion of Update.exe and %LocalAppData%\Programs\CastPlay after exit
    #[cfg(windows)]
    if let Some(exe) = current_exe {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let cmd_script = format!(
            "ping -n 3 127.0.0.1 >nul & del /F /Q \"{}\" >nul 2>&1 & rmdir /S /Q \"{}\" >nul 2>&1",
            exe.display(),
            app_dir.display()
        );
        let _ = std::process::Command::new("cmd.exe")
            .args(["/C", &cmd_script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    std::thread::sleep(Duration::from_millis(450));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    #[test]
    fn parses_installer_cli_flags() {
        assert_eq!(
            InstallerCli::parse(["CastPlaySetup.exe"]),
            InstallerCli {
                uninstall: false,
                purge_data: false,
                silent: false,
                update_only: false,
            }
        );
        assert_eq!(
            InstallerCli::parse(["Update.exe", "--uninstall", "--purge-data", "--silent"]),
            InstallerCli {
                uninstall: true,
                purge_data: true,
                silent: true,
                update_only: false,
            }
        );
        assert_eq!(
            InstallerCli::parse(["Update.exe", "--update"]),
            InstallerCli {
                uninstall: false,
                purge_data: false,
                silent: false,
                update_only: true,
            }
        );
    }

    #[test]
    fn resolves_release_plan_from_manifest_and_sha256sums_fallback() {
        let app_hash = "a".repeat(64);
        let eng_hash = "b".repeat(64);
        let release = GitHubRelease {
            tag_name: "v1.6.3".to_string(),
            assets: vec![
                GitHubAsset {
                    name: "CastPlay.exe".to_string(),
                    browser_download_url: "https://example.invalid/CastPlay.exe".to_string(),
                },
                GitHubAsset {
                    name: "CastPlay-Engine-v1.74.zip".to_string(),
                    browser_download_url: "https://example.invalid/CastPlay-Engine-v1.74.zip"
                        .to_string(),
                },
            ],
        };
        let manifest = UpdateManifest {
            version: "1.6.3".to_string(),
            engine_version: "1.74".to_string(),
            app_exe_name: "CastPlay.exe".to_string(),
            app_sha256: app_hash.clone(),
            engine_zip_name: "CastPlay-Engine-v1.74.zip".to_string(),
            engine_sha256: String::new(), // deliberately omitted to test SHA256SUMS fallback
        };
        let sums = parse_sha256_sums(&format!("{eng_hash}  CastPlay-Engine-v1.74.zip\n"));

        let plan = resolve_release_plan(&release, Some(&manifest), &sums).expect("plan resolves");
        assert_eq!(plan.version, "1.6.3");
        assert_eq!(plan.engine_version, "1.74");
        assert_eq!(plan.app_sha256, app_hash);
        assert_eq!(plan.engine_sha256.as_deref(), Some(eng_hash.as_str()));
    }

    #[test]
    fn detects_engine_version_up_to_date_or_stale() {
        let dir = std::env::temp_dir().join(format!(
            "castplay_inst_eng_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");

        assert!(!is_engine_up_to_date(&dir, "1.74"));

        fs::write(dir.join("uxplay.exe"), b"stub").expect("write uxplay");
        assert!(!is_engine_up_to_date(&dir, "1.74"));

        fs::write(dir.join(ENGINE_VERSION_MARKER), "1.74\n").expect("write marker");
        assert!(is_engine_up_to_date(&dir, "1.74"));
        assert!(!is_engine_up_to_date(&dir, "1.75"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deletes_file_immediately_on_sha256_mismatch() {
        let dir = std::env::temp_dir().join(format!(
            "castplay_inst_sha_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        let tmp = dir.join("CastPlay.exe.tmp");
        fs::write(&tmp, b"bad").expect("write tmp");

        let res = verify_downloaded_sha256(&tmp, &"0".repeat(64), &"f".repeat(64), "CastPlay.exe");
        assert!(res.is_err());
        assert!(!tmp.exists(), "corrupted file must be deleted immediately");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_valid_zip_and_rejects_zip_slip() {
        let dir = std::env::temp_dir().join(format!(
            "castplay_inst_zip_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");

        // Valid archive
        let good_zip = dir.join("good.zip");
        {
            let f = File::create(&good_zip).expect("create good zip");
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("uxplay.exe", opts).expect("start file");
            zw.write_all(b"engine-bin").expect("write bin");
            zw.start_file("lib/gstreamer-1.0/test.dll", opts)
                .expect("start nested");
            zw.write_all(b"dll").expect("write dll");
            zw.finish().expect("finish zip");
        }
        let out_good = dir.join("out_good");
        let cancel = AtomicBool::new(false);
        extract_zip_safely(&good_zip, &out_good, &cancel, |_, _| {}).expect("good extract");
        assert_eq!(fs::read(out_good.join("uxplay.exe")).unwrap(), b"engine-bin");
        assert_eq!(
            fs::read(out_good.join("lib/gstreamer-1.0/test.dll")).unwrap(),
            b"dll"
        );

        // Zip-Slip attack archive
        let bad_zip = dir.join("bad.zip");
        {
            let f = File::create(&bad_zip).expect("create bad zip");
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("../escape.txt", opts).expect("start escape");
            zw.write_all(b"nope").expect("write escape");
            zw.finish().expect("finish bad zip");
        }
        let out_bad = dir.join("out_bad");
        assert!(extract_zip_safely(&bad_zip, &out_bad, &cancel, |_, _| {}).is_err());
        assert!(!dir.join("escape.txt").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
