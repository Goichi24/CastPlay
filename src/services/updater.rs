use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/Goichi24/CastPlay/releases/latest";
pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CURRENT_ENGINE_VERSION: &str = "1.74";
/// CLI flag passed to the newly swapped binary so its single-instance guard allows a short
/// handoff window while the old instance completes teardown.
pub const RELAUNCH_ARG: &str = "--relaunch";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub update_available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_notes: String,
    pub release_url: String,
    /// `"fast"` (replace CastPlay.exe in-place), `"web_installer"` (Zero-UAC CastPlaySetup.exe),
    /// `"installer"` (offline Setup /VERYSILENT), or `"none"`.
    pub update_mode: String,
    pub download_url: String,
    pub expected_sha256: String,
    pub asset_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterProgressEvent {
    pub stage: String,
    pub percent: f64,
    pub message: String,
    pub latest_version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default)]
    pub engine_version: String,
    #[serde(default)]
    pub app_exe_name: String,
    #[serde(default)]
    pub app_sha256: String,
    #[serde(default)]
    pub web_installer_name: String,
    #[serde(default)]
    pub web_installer_sha256: String,
    #[serde(default)]
    pub installer_name: String,
    #[serde(default)]
    pub installer_sha256: String,
    #[serde(default)]
    pub engine_zip_name: String,
    #[serde(default)]
    pub engine_sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Verified downloaded update staged on disk, ready to swap/install after engine & tray teardown.
#[derive(Debug, Clone)]
pub struct StagedUpdate {
    pub tmp_path: PathBuf,
    pub update_mode: String,
}

/// Ready-to-spawn updated process (binary already swapped in-place, or silent installer prepared).
#[derive(Debug, Clone)]
pub struct PreparedRelaunch {
    pub executable: PathBuf,
    pub args: Vec<String>,
    pub old_backup: Option<PathBuf>,
}

/// Removes any leftover `CastPlay.exe.old` created by a previous fast self-update, as well as
/// temporary updater files (`CastPlay_update_*.exe` and `CastPlay_update_*.tmp`) in `%TEMP%` and
/// beside `CastPlay.exe`.
/// If the previous app or silent installer process is still exiting and momentarily holds a file
/// lock on Windows, spawns a tiny non-blocking background retry thread so stale files are removed
/// automatically without delaying app startup.
pub fn cleanup_old_binary() {
    let temp_dir = std::env::temp_dir();
    if let Ok(exe) = std::env::current_exe() {
        cleanup_old_binary_with_temp_dir(&exe, Some(&temp_dir));
    } else {
        let locked = cleanup_temp_update_files_in_dir(&temp_dir);
        spawn_retry_delete_thread(locked);
    }
}

fn cleanup_old_binary_with_temp_dir(exe: &Path, temp_dir: Option<&Path>) {
    let mut locked_paths = Vec::new();

    let old = old_binary_path(exe);
    if old.exists() && fs::remove_file(&old).is_err() && old.exists() {
        locked_paths.push(old);
    }

    let exe_dir = exe.parent();
    if let Some(dir) = exe_dir {
        locked_paths.extend(cleanup_temp_update_files_in_dir(dir));
    }

    if let Some(tmp) = temp_dir {
        let same_as_exe_dir = exe_dir.is_some_and(|d| d == tmp);
        if !same_as_exe_dir {
            locked_paths.extend(cleanup_temp_update_files_in_dir(tmp));
        }
    }

    spawn_retry_delete_thread(locked_paths);
}

fn is_temp_update_artifact_name(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    lower.starts_with("castplay_update_") && (lower.ends_with(".exe") || lower.ends_with(".tmp"))
}

fn cleanup_temp_update_files_in_dir(dir: &Path) -> Vec<PathBuf> {
    let mut locked_paths = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return locked_paths;
    };

    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_temp_update_artifact_name(name) {
            continue;
        }
        if fs::remove_file(&path).is_err() && path.exists() {
            locked_paths.push(path);
        }
    }

    locked_paths
}

fn spawn_retry_delete_thread(mut pending: Vec<PathBuf>) {
    if pending.is_empty() {
        return;
    }
    // Previous instance or silent installer may still be finishing shutdown for ~100ms–3s.
    let _ = std::thread::Builder::new()
        .name("castplay-old-cleanup".into())
        .spawn(move || {
            const BACKOFFS_MS: &[u64] =
                &[150, 250, 400, 600, 1000, 1000, 1000, 1500, 2000, 2000];
            for &delay in BACKOFFS_MS {
                std::thread::sleep(Duration::from_millis(delay));
                pending.retain(|p| p.exists() && fs::remove_file(p).is_err() && p.exists());
                if pending.is_empty() {
                    break;
                }
            }
        });
}

fn old_binary_path(exe: &Path) -> PathBuf {
    let mut os = exe.as_os_str().to_os_string();
    os.push(".old");
    PathBuf::from(os)
}

/// Validates and normalizes a 64-character hexadecimal SHA-256 string to lowercase.
pub fn normalize_sha256(raw: &str) -> Option<String> {
    let clean = raw.trim().to_ascii_lowercase();
    if clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(clean)
    } else {
        None
    }
}

/// Parses a semantic version string such as `"v1.6.1"` or `"1.6.1-rc1"` into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` strictly when `latest` is a higher semantic version than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

/// Computes the lowercase hex SHA-256 digest of `bytes`.
#[cfg(test)]
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

/// Parses a standard `SHA256SUMS.txt` file (`<64-hex>  <filename>`) into a lowercase-filename map.
pub fn parse_sha256_sums(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file) = parts.next() else {
            continue;
        };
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

fn is_current_exe_dir_writable() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    let probe = dir.join(format!(".castplay_write_probe_{}", uuid::Uuid::new_v4()));
    match fs::File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Pure decision function choosing between `"fast"`, `"web_installer"`, `"installer"`, and `"none"`.
fn select_update_plan(
    current_version: &str,
    current_engine_version: &str,
    release: &GitHubRelease,
    manifest: Option<&UpdateManifest>,
    checksums: &HashMap<String, String>,
    dir_writable: bool,
) -> UpdateCheckResult {
    let latest_version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    if !is_newer_version(current_version, &latest_version) {
        return UpdateCheckResult {
            update_available: false,
            current_version: current_version.to_string(),
            latest_version,
            release_notes: release.body.clone(),
            release_url: release.html_url.clone(),
            update_mode: "none".to_string(),
            download_url: String::new(),
            expected_sha256: String::new(),
            asset_name: String::new(),
        };
    }

    let engine_unchanged = manifest
        .map(|m| m.engine_version.is_empty() || m.engine_version == current_engine_version)
        .unwrap_or(true);

    let app_asset = release.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower == "castplay.exe" || lower == "castplay-win-x64.exe"
    });
    let web_installer_asset = release.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower == "castplaysetup.exe"
    });
    let installer_asset = release.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower.starts_with("castplay-setup") && lower.ends_with(".exe")
    });

    // 1) Fast Zero-UAC Binary Swap when install dir is writable and Media Engine is unchanged
    if dir_writable && engine_unchanged {
        if let Some(asset) = app_asset {
            if let Some(sha) = checksums
                .get(&asset.name.to_ascii_lowercase())
                .and_then(|s| normalize_sha256(s))
            {
                return UpdateCheckResult {
                    update_available: true,
                    current_version: current_version.to_string(),
                    latest_version,
                    release_notes: release.body.clone(),
                    release_url: release.html_url.clone(),
                    update_mode: "fast".to_string(),
                    download_url: asset.browser_download_url.clone(),
                    expected_sha256: sha,
                    asset_name: asset.name.clone(),
                };
            }
        }
    }

    // 2) Zero-UAC One-Click Web Installer when engine version changed in a writable per-user install
    if dir_writable && !engine_unchanged {
        if let Some(asset) = web_installer_asset {
            if let Some(sha) = checksums
                .get(&asset.name.to_ascii_lowercase())
                .and_then(|s| normalize_sha256(s))
            {
                return UpdateCheckResult {
                    update_available: true,
                    current_version: current_version.to_string(),
                    latest_version,
                    release_notes: release.body.clone(),
                    release_url: release.html_url.clone(),
                    update_mode: "web_installer".to_string(),
                    download_url: asset.browser_download_url.clone(),
                    expected_sha256: sha,
                    asset_name: asset.name.clone(),
                };
            }
        }
    }

    // 3) Offline installer (used for legacy Program Files migration or fallback when Web Installer is absent)
    if let Some(asset) = installer_asset {
        let sha = checksums
            .get(&asset.name.to_ascii_lowercase())
            .and_then(|s| normalize_sha256(s))
            .unwrap_or_default();
        return UpdateCheckResult {
            update_available: true,
            current_version: current_version.to_string(),
            latest_version,
            release_notes: release.body.clone(),
            release_url: release.html_url.clone(),
            update_mode: "installer".to_string(),
            download_url: asset.browser_download_url.clone(),
            expected_sha256: sha,
            asset_name: asset.name.clone(),
        };
    }

    // 4) Web Installer fallback if no offline installer asset is published
    if let Some(asset) = web_installer_asset {
        if let Some(sha) = checksums
            .get(&asset.name.to_ascii_lowercase())
            .and_then(|s| normalize_sha256(s))
        {
            return UpdateCheckResult {
                update_available: true,
                current_version: current_version.to_string(),
                latest_version,
                release_notes: release.body.clone(),
                release_url: release.html_url.clone(),
                update_mode: "web_installer".to_string(),
                download_url: asset.browser_download_url.clone(),
                expected_sha256: sha,
                asset_name: asset.name.clone(),
            };
        }
    }

    UpdateCheckResult {
        update_available: true,
        current_version: current_version.to_string(),
        latest_version,
        release_notes: release.body.clone(),
        release_url: release.html_url.clone(),
        update_mode: "none".to_string(),
        download_url: String::new(),
        expected_sha256: String::new(),
        asset_name: String::new(),
    }
}

/// Checks GitHub Releases for a newer version of CastPlay using separate per-request timeouts
/// for the GitHub Releases API JSON (`release_timeout_ms`) and the manifest / checksums asset
/// fetches (`manifest_timeout_ms`, accounting for CDN redirects).
pub async fn check_for_updates(
    release_timeout_ms: u64,
    manifest_timeout_ms: u64,
) -> Result<UpdateCheckResult, String> {
    let release_timeout = Duration::from_millis(release_timeout_ms.max(1500));
    let manifest_timeout = Duration::from_millis(manifest_timeout_ms.max(3000));
    let connect_timeout = Duration::from_millis(release_timeout_ms.clamp(1500, 5000));

    let client = reqwest::Client::builder()
        .connect_timeout(connect_timeout)
        .user_agent(format!("CastPlay/{CURRENT_APP_VERSION}"))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(GITHUB_LATEST_RELEASE_URL)
        .timeout(release_timeout)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Network check failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API returned HTTP {}", resp.status()));
    }

    let release: GitHubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Invalid release JSON: {e}"))?;

    let latest_version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    if !is_newer_version(CURRENT_APP_VERSION, &latest_version) {
        return Ok(select_update_plan(
            CURRENT_APP_VERSION,
            CURRENT_ENGINE_VERSION,
            &release,
            None,
            &HashMap::new(),
            false,
        ));
    }

    // Fetch update-manifest.json and/or SHA256SUMS.txt with dedicated manifest timeout
    let mut checksums: HashMap<String, String> = HashMap::new();
    let mut manifest: Option<UpdateManifest> = None;

    if let Some(m_asset) = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("update-manifest.json"))
    {
        if let Ok(r) = client
            .get(&m_asset.browser_download_url)
            .timeout(manifest_timeout)
            .send()
            .await
        {
            if r.status().is_success() {
                if let Ok(m) = r.json::<UpdateManifest>().await {
                    let version_matches = m.version.trim().is_empty()
                        || parse_semver(&m.version) == parse_semver(&latest_version);
                    if version_matches {
                        if !m.app_exe_name.is_empty() {
                            if let Some(sha) = normalize_sha256(&m.app_sha256) {
                                checksums.insert(m.app_exe_name.to_ascii_lowercase(), sha);
                            }
                        }
                        if !m.web_installer_name.is_empty() {
                            if let Some(sha) = normalize_sha256(&m.web_installer_sha256) {
                                checksums.insert(m.web_installer_name.to_ascii_lowercase(), sha);
                            }
                        }
                        if !m.installer_name.is_empty() {
                            if let Some(sha) = normalize_sha256(&m.installer_sha256) {
                                checksums.insert(m.installer_name.to_ascii_lowercase(), sha);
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
        }
    }

    // Fall back to SHA256SUMS.txt if manifest was missing or lacked any required asset hash
    let app_key = release
        .assets
        .iter()
        .find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower == "castplay.exe" || lower == "castplay-win-x64.exe"
        })
        .map(|a| a.name.to_ascii_lowercase());
    let web_installer_key = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("castplaysetup.exe"))
        .map(|a| a.name.to_ascii_lowercase());
    let installer_key = release
        .assets
        .iter()
        .find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.starts_with("castplay-setup") && lower.ends_with(".exe")
        })
        .map(|a| a.name.to_ascii_lowercase());

    let missing_hash = app_key
        .as_ref()
        .is_some_and(|k| !checksums.contains_key(k))
        || web_installer_key
            .as_ref()
            .is_some_and(|k| !checksums.contains_key(k))
        || installer_key
            .as_ref()
            .is_some_and(|k| !checksums.contains_key(k));

    if checksums.is_empty() || missing_hash {
        if let Some(sums_asset) = release.assets.iter().find(|a| {
            let n = a.name.to_ascii_lowercase();
            n == "sha256sums.txt" || n.ends_with(".sha256")
        }) {
            if let Ok(r) = client
                .get(&sums_asset.browser_download_url)
                .timeout(manifest_timeout)
                .send()
                .await
            {
                if r.status().is_success() {
                    if let Ok(text) = r.text().await {
                        for (k, v) in parse_sha256_sums(&text) {
                            checksums.entry(k).or_insert(v);
                        }
                    }
                }
            }
        }
    }

    let writable = is_current_exe_dir_writable();
    Ok(select_update_plan(
        CURRENT_APP_VERSION,
        CURRENT_ENGINE_VERSION,
        &release,
        manifest.as_ref(),
        &checksums,
        writable,
    ))
}

/// Verifies a computed SHA-256 hex digest against `expected_sha256`.
/// Removes `staged_file` immediately on mismatch so untrusted bytes never remain on disk.
fn verify_staged_sha256(
    staged_file: &Path,
    actual_sha: &str,
    expected_sha256: &str,
) -> Result<(), String> {
    let Some(expected) = normalize_sha256(expected_sha256) else {
        let _ = fs::remove_file(staged_file);
        return Err(
            "Missing or malformed SHA-256 checksum for update verification; aborting for safety."
                .to_string(),
        );
    };
    if !actual_sha.eq_ignore_ascii_case(&expected) {
        let _ = fs::remove_file(staged_file);
        return Err(format!(
            "SHA-256 checksum mismatch! Expected {expected}, got {actual_sha}"
        ));
    }
    Ok(())
}

/// Downloads the update asset to a temporary file and strictly verifies its SHA-256 checksum
/// while the running app stays live (so network or hash errors never interrupt the user).
pub async fn download_and_stage_update<F>(
    info: &UpdateCheckResult,
    on_progress: F,
) -> Result<StagedUpdate, String>
where
    F: Fn(UpdaterProgressEvent) + Send + Sync,
{
    if info.download_url.is_empty() {
        return Err("No downloadable update asset found in this release.".to_string());
    }
    if normalize_sha256(&info.expected_sha256).is_none() {
        return Err(
            "Missing SHA-256 checksum for update verification; aborting for safety.".to_string(),
        );
    }

    on_progress(UpdaterProgressEvent {
        stage: "downloading".to_string(),
        percent: 0.0,
        message: format!("Downloading {}...", info.asset_name),
        latest_version: Some(info.latest_version.clone()),
    });

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .user_agent(format!("CastPlay/{CURRENT_APP_VERSION}"))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(&info.download_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let target_dir = if info.update_mode == "fast" {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(std::env::temp_dir)
    } else {
        std::env::temp_dir()
    };

    let tmp_path = target_dir.join(format!("CastPlay_update_{}.tmp", uuid::Uuid::new_v4()));
    let mut file = fs::File::create(&tmp_path)
        .map_err(|e| format!("Failed to create temp update file: {e}"))?;

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_pct: i32 = -1;
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(&tmp_path);
                return Err(format!("Stream download interrupted: {e}"));
            }
        };
        if let Err(e) = file.write_all(&chunk) {
            drop(file);
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("Failed to write update chunk: {e}"));
        }
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        if total_bytes > 0 {
            let pct = ((downloaded as f64 / total_bytes as f64) * 100.0).min(100.0);
            let rounded = pct as i32;
            if rounded != last_pct {
                last_pct = rounded;
                on_progress(UpdaterProgressEvent {
                    stage: "downloading".to_string(),
                    percent: pct,
                    message: format!("Downloading {} ({rounded}%)", info.asset_name),
                    latest_version: Some(info.latest_version.clone()),
                });
            }
        }
    }
    if let Err(e) = file.flush() {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to flush downloaded update: {e}"));
    }
    drop(file);

    on_progress(UpdaterProgressEvent {
        stage: "verifying".to_string(),
        percent: 100.0,
        message: "Verifying SHA-256 checksum...".to_string(),
        latest_version: Some(info.latest_version.clone()),
    });

    let digest = hasher.finalize();
    let mut actual_sha = String::with_capacity(64);
    for b in digest {
        actual_sha.push_str(&format!("{b:02x}"));
    }

    verify_staged_sha256(&tmp_path, &actual_sha, &info.expected_sha256)?;

    on_progress(UpdaterProgressEvent {
        stage: "applying".to_string(),
        percent: 100.0,
        message: "Applying update & restarting...".to_string(),
        latest_version: Some(info.latest_version.clone()),
    });

    Ok(StagedUpdate {
        tmp_path,
        update_mode: info.update_mode.clone(),
    })
}

/// Atomically swaps `current_exe` -> `current_exe.old` and moves `staged_tmp` -> `current_exe`.
/// Rolls back cleanly to the original binary if moving `staged_tmp` fails.
fn swap_binary_with_rollback(current_exe: &Path, staged_tmp: &Path) -> Result<PathBuf, String> {
    let old_exe = old_binary_path(current_exe);
    let _ = fs::remove_file(&old_exe);
    fs::rename(current_exe, &old_exe)
        .map_err(|e| format!("Failed to stage old executable: {e}"))?;

    if let Err(e) = fs::rename(staged_tmp, current_exe) {
        // Roll back immediately so the user is never left without CastPlay.exe
        let _ = fs::rename(&old_exe, current_exe);
        let _ = fs::remove_file(staged_tmp);
        return Err(format!("Failed to install new executable: {e}"));
    }

    Ok(old_exe)
}

/// Performs the binary swap (`fast` mode), prepares the Zero-UAC One-Click Web Installer
/// (`web_installer` mode), or prepares the silent offline installer (`installer` mode).
/// Call AFTER stopping `uxplay.exe` and BEFORE releasing `NativeTray` + single-instance mutex
/// and calling [`spawn_prepared_relaunch`].
pub fn prepare_staged_update(staged: &StagedUpdate) -> Result<PreparedRelaunch, String> {
    if staged.update_mode == "fast" {
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Cannot locate current executable: {e}"))?;
        let old_exe = swap_binary_with_rollback(&current_exe, &staged.tmp_path)?;
        Ok(PreparedRelaunch {
            executable: current_exe,
            args: vec![RELAUNCH_ARG.to_string()],
            old_backup: Some(old_exe),
        })
    } else if staged.update_mode == "web_installer" {
        let web_setup_exe = staged.tmp_path.with_extension("exe");
        fs::rename(&staged.tmp_path, &web_setup_exe)
            .map_err(|e| format!("Failed to prepare Web Installer executable: {e}"))?;
        Ok(PreparedRelaunch {
            executable: web_setup_exe,
            args: vec!["--update".to_string()],
            old_backup: None,
        })
    } else {
        let installer_exe = staged.tmp_path.with_extension("exe");
        fs::rename(&staged.tmp_path, &installer_exe)
            .map_err(|e| format!("Failed to prepare installer executable: {e}"))?;
        Ok(PreparedRelaunch {
            executable: installer_exe,
            args: vec!["/VERYSILENT".to_string(), "/NORESTART".to_string()],
            old_backup: None,
        })
    }
}

/// Spawns the prepared updated binary (or silent installer).
/// If spawning a fast-swapped binary fails, restores `old_backup` -> `executable` automatically.
pub fn spawn_prepared_relaunch(prepared: &PreparedRelaunch) -> Result<(), String> {
    let res = std::process::Command::new(&prepared.executable)
        .args(&prepared.args)
        .spawn();

    match res {
        Ok(_) => Ok(()),
        Err(e) => {
            if let Some(old_exe) = &prepared.old_backup {
                if old_exe.exists() {
                    let _ = fs::remove_file(&prepared.executable);
                    let _ = fs::rename(old_exe, &prepared.executable);
                }
            }
            Err(format!("Failed to launch updated CastPlay: {e}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_release_v161() -> GitHubRelease {
        GitHubRelease {
            tag_name: "v1.6.1".to_string(),
            html_url: "https://github.com/Goichi24/CastPlay/releases/tag/v1.6.1".to_string(),
            body: "Stability & performance optimizations".to_string(),
            assets: vec![
                GitHubAsset {
                    name: "CastPlay.exe".to_string(),
                    browser_download_url: "https://example.invalid/CastPlay.exe".to_string(),
                },
                GitHubAsset {
                    name: "CastPlay-Setup-v1.6.1.exe".to_string(),
                    browser_download_url: "https://example.invalid/CastPlay-Setup-v1.6.1.exe"
                        .to_string(),
                },
                GitHubAsset {
                    name: "SHA256SUMS.txt".to_string(),
                    browser_download_url: "https://example.invalid/SHA256SUMS.txt".to_string(),
                },
                GitHubAsset {
                    name: "update-manifest.json".to_string(),
                    browser_download_url: "https://example.invalid/update-manifest.json"
                        .to_string(),
                },
            ],
        }
    }

    #[test]
    fn compares_semver_versions_accurately() {
        assert!(is_newer_version("1.5.0", "1.6.0"));
        assert!(is_newer_version("1.5.0", "v1.6.0"));
        assert!(is_newer_version("1.6.0", "1.6.1"));
        assert!(is_newer_version("1.6.0", "v1.6.1"));
        assert!(is_newer_version("1.6.0", "2.0.0"));
        assert!(!is_newer_version("1.6.1", "1.6.1"));
        assert!(!is_newer_version("1.6.1", "v1.6.1"));
        assert!(!is_newer_version("1.6.1", "1.6.0"));
        assert!(!is_newer_version("1.6.0", "invalid"));
    }

    #[test]
    fn computes_sha256_and_parses_checksums_file() {
        // Standard NIST SHA-256 test vector for "abc"
        let hash = compute_sha256_hex(b"abc");
        assert_eq!(hash.len(), 64);
        assert_eq!(
            hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        let sums = format!(
            "# CastPlay checksums\n{hash}  CastPlay.exe\n{hash} *releases/CastPlay-Setup-v1.6.1.exe\n"
        );
        let parsed = parse_sha256_sums(&sums);
        assert_eq!(
            parsed.get("castplay.exe").map(String::as_str),
            Some(hash.as_str())
        );
        assert_eq!(
            parsed.get("castplay-setup-v1.6.1.exe").map(String::as_str),
            Some(hash.as_str())
        );
    }

    #[test]
    fn parses_update_manifest_json() {
        // Legacy v1.6.1 / v1.6.2 manifest (backward compatible without engine_zip_name / engine_sha256)
        let legacy_json = r#"{
            "version": "1.6.1",
            "engine_version": "1.74",
            "app_exe_name": "CastPlay.exe",
            "app_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "installer_name": "CastPlay-Setup-v1.6.1.exe",
            "installer_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
        }"#;
        let legacy: UpdateManifest = serde_json::from_str(legacy_json).expect("legacy manifest parses");
        assert_eq!(legacy.version, "1.6.1");
        assert_eq!(legacy.engine_version, "1.74");
        assert_eq!(legacy.app_exe_name, "CastPlay.exe");
        assert!(legacy.engine_zip_name.is_empty());
        assert!(legacy.engine_sha256.is_empty());

        // Extended v1.6.3+ manifest with engine zip & web installer fields
        let v163_json = r#"{
            "version": "1.6.3",
            "engine_version": "1.74",
            "app_exe_name": "CastPlay.exe",
            "app_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "web_installer_name": "CastPlaySetup.exe",
            "web_installer_sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            "installer_name": "CastPlay-Setup-v1.6.3-Offline.exe",
            "installer_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "engine_zip_name": "CastPlay-Engine-v1.74.zip",
            "engine_sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"
        }"#;
        let m: UpdateManifest = serde_json::from_str(v163_json).expect("v1.6.3 manifest parses");
        assert_eq!(m.version, "1.6.3");
        assert_eq!(m.web_installer_name, "CastPlaySetup.exe");
        assert_eq!(m.engine_zip_name, "CastPlay-Engine-v1.74.zip");
        assert_eq!(m.engine_sha256.len(), 64);
    }

    #[test]
    fn selects_fast_swap_for_v160_to_v161_and_falls_back_to_installer_when_needed() {
        let release = sample_release_v161();
        let app_hash = "a".repeat(64);
        let inst_hash = "b".repeat(64);
        let manifest = UpdateManifest {
            version: "1.6.1".to_string(),
            engine_version: "1.74".to_string(),
            app_exe_name: "CastPlay.exe".to_string(),
            app_sha256: app_hash.clone(),
            web_installer_name: String::new(),
            web_installer_sha256: String::new(),
            installer_name: "CastPlay-Setup-v1.6.1.exe".to_string(),
            installer_sha256: inst_hash.clone(),
            engine_zip_name: String::new(),
            engine_sha256: String::new(),
        };
        let mut checksums = HashMap::new();
        checksums.insert("castplay.exe".to_string(), app_hash.clone());
        checksums.insert("castplay-setup-v1.6.1.exe".to_string(), inst_hash.clone());

        // Case 1: v1.6.0 -> v1.6.1 in writable %LocalAppData%\Programs\CastPlay with same engine -> fast swap
        let fast = select_update_plan("1.6.0", "1.74", &release, Some(&manifest), &checksums, true);
        assert!(fast.update_available);
        assert_eq!(fast.current_version, "1.6.0");
        assert_eq!(fast.latest_version, "1.6.1");
        assert_eq!(fast.update_mode, "fast");
        assert_eq!(fast.asset_name, "CastPlay.exe");
        assert_eq!(fast.expected_sha256, app_hash);

        // Case 2: Non-writable directory (e.g. legacy Program Files) -> fallback to installer
        let inst_unwritable =
            select_update_plan("1.6.0", "1.74", &release, Some(&manifest), &checksums, false);
        assert!(inst_unwritable.update_available);
        assert_eq!(inst_unwritable.update_mode, "installer");
        assert_eq!(inst_unwritable.asset_name, "CastPlay-Setup-v1.6.1.exe");
        assert_eq!(inst_unwritable.expected_sha256, inst_hash);

        // Case 3: Engine version upgraded (1.74 -> 1.75) without Web Installer -> fallback to offline installer
        let mut engine_bump = manifest.clone();
        engine_bump.engine_version = "1.75".to_string();
        let inst_engine = select_update_plan(
            "1.6.0",
            "1.74",
            &release,
            Some(&engine_bump),
            &checksums,
            true,
        );
        assert_eq!(inst_engine.update_mode, "installer");
        assert_eq!(inst_engine.asset_name, "CastPlay-Setup-v1.6.1.exe");

        // Case 4: Engine version upgraded with Web Installer present -> Zero-UAC web_installer
        let web_hash = "c".repeat(64);
        let mut release_with_web = release.clone();
        release_with_web.tag_name = "v1.6.3".to_string();
        release_with_web.assets.push(GitHubAsset {
            name: "CastPlaySetup.exe".to_string(),
            browser_download_url: "https://example.invalid/CastPlaySetup.exe".to_string(),
        });
        checksums.insert("castplaysetup.exe".to_string(), web_hash.clone());
        let web_engine = select_update_plan(
            "1.6.2",
            "1.74",
            &release_with_web,
            Some(&engine_bump),
            &checksums,
            true,
        );
        assert_eq!(web_engine.update_mode, "web_installer");
        assert_eq!(web_engine.asset_name, "CastPlaySetup.exe");
        assert_eq!(web_engine.expected_sha256, web_hash);

        // Case 5: Already on v1.6.1 -> no update
        let same = select_update_plan("1.6.1", "1.74", &release, Some(&manifest), &checksums, true);
        assert!(!same.update_available);
        assert_eq!(same.update_mode, "none");
    }

    #[test]
    fn prepares_web_installer_and_offline_installer_modes_correctly() {
        let dir = std::env::temp_dir().join(format!("castplay_upd_prep_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("create temp dir");

        let web_tmp = dir.join("CastPlay_update_web.tmp");
        fs::write(&web_tmp, b"web-installer").expect("write web tmp");
        let prep_web = prepare_staged_update(&StagedUpdate {
            tmp_path: web_tmp,
            update_mode: "web_installer".to_string(),
        })
        .expect("prepare web_installer");
        assert_eq!(prep_web.args, vec!["--update".to_string()]);
        assert!(prep_web.executable.exists());
        assert!(prep_web.old_backup.is_none());

        let off_tmp = dir.join("CastPlay_update_off.tmp");
        fs::write(&off_tmp, b"offline-installer").expect("write off tmp");
        let prep_off = prepare_staged_update(&StagedUpdate {
            tmp_path: off_tmp,
            update_mode: "installer".to_string(),
        })
        .expect("prepare offline installer");
        assert_eq!(
            prep_off.args,
            vec!["/VERYSILENT".to_string(), "/NORESTART".to_string()]
        );
        assert!(prep_off.executable.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_sha256_mismatch_and_deletes_untrusted_temp_file() {
        let dir = std::env::temp_dir().join(format!("castplay_upd_hash_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("create temp dir");
        let tmp = dir.join("CastPlay_update.tmp");
        fs::write(&tmp, b"corrupted payload").expect("write tmp");

        let actual = compute_sha256_hex(b"corrupted payload");
        let expected = compute_sha256_hex(b"authentic payload");

        let err = verify_staged_sha256(&tmp, &actual, &expected).unwrap_err();
        assert!(err.contains("SHA-256 checksum mismatch"));
        assert!(!tmp.exists(), "temp file must be deleted on checksum mismatch");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fast_swap_replaces_binary_and_rolls_back_cleanly_on_error() {
        let dir = std::env::temp_dir().join(format!("castplay_upd_swap_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("create temp dir");

        let exe = dir.join("CastPlay.exe");
        let staged = dir.join("CastPlay_update.tmp");
        fs::write(&exe, b"old-v1.6.0-binary").expect("write old exe");
        fs::write(&staged, b"new-v1.6.1-binary").expect("write staged exe");

        // Happy path: swap succeeds and creates CastPlay.exe.old
        let old_backup = swap_binary_with_rollback(&exe, &staged).expect("swap should succeed");
        assert_eq!(fs::read(&exe).expect("read new"), b"new-v1.6.1-binary");
        assert_eq!(fs::read(&old_backup).expect("read old"), b"old-v1.6.0-binary");
        assert!(!staged.exists());

        // Cleanup removes CastPlay.exe.old
        cleanup_old_binary_with_temp_dir(&exe, None);
        assert!(!old_backup.exists());

        // Failure path: missing staged file must roll back CastPlay.exe.old -> CastPlay.exe
        let missing_staged = dir.join("does_not_exist.tmp");
        let err = swap_binary_with_rollback(&exe, &missing_staged).unwrap_err();
        assert!(err.contains("Failed to install new executable"));
        assert_eq!(
            fs::read(&exe).expect("original exe must be restored"),
            b"new-v1.6.1-binary"
        );
        assert!(!old_backup.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleans_up_temp_update_installers_and_tmp_files_in_temp_and_exe_dir() {
        let root = std::env::temp_dir().join(format!("castplay_upd_clean_{}", uuid::Uuid::new_v4()));
        let app_dir = root.join("app");
        let fake_temp_dir = root.join("temp");
        fs::create_dir_all(&app_dir).expect("create app dir");
        fs::create_dir_all(&fake_temp_dir).expect("create fake temp dir");

        let exe = app_dir.join("CastPlay.exe");
        let exe_old = app_dir.join("CastPlay.exe.old");
        let app_tmp = app_dir.join("CastPlay_update_1111.tmp");
        let app_upd_exe = app_dir.join("CastPlay_update_2222.exe");
        let app_keep = app_dir.join("settings.json");

        let temp_upd_exe = fake_temp_dir.join("CastPlay_update_3333.exe");
        let temp_upd_tmp = fake_temp_dir.join("castplay_update_4444.TMP");
        let temp_keep = fake_temp_dir.join("unrelated_file.tmp");
        let temp_dir_keep = fake_temp_dir.join("CastPlay_update_folder.exe");

        fs::write(&exe, b"current-exe").expect("write exe");
        fs::write(&exe_old, b"old-exe").expect("write exe.old");
        fs::write(&app_tmp, b"staged-tmp").expect("write app tmp");
        fs::write(&app_upd_exe, b"staged-exe").expect("write app upd exe");
        fs::write(&app_keep, b"{}").expect("write keep");

        fs::write(&temp_upd_exe, b"silent-installer").expect("write temp exe");
        fs::write(&temp_upd_tmp, b"partial-download").expect("write temp tmp");
        fs::write(&temp_keep, b"do-not-delete").expect("write unrelated");
        fs::create_dir_all(&temp_dir_keep).expect("create unrelated dir");

        cleanup_old_binary_with_temp_dir(&exe, Some(&fake_temp_dir));

        // All stale updater artifacts must be removed
        assert!(!exe_old.exists(), "CastPlay.exe.old should be deleted");
        assert!(!app_tmp.exists(), "CastPlay_update_*.tmp in app dir should be deleted");
        assert!(!app_upd_exe.exists(), "CastPlay_update_*.exe in app dir should be deleted");
        assert!(!temp_upd_exe.exists(), "CastPlay_update_*.exe in %TEMP% should be deleted");
        assert!(!temp_upd_tmp.exists(), "CastPlay_update_*.tmp in %TEMP% should be deleted");

        // Unrelated files & directories must remain untouched
        assert!(exe.exists(), "CastPlay.exe must remain");
        assert!(app_keep.exists(), "unrelated files in app dir must remain");
        assert!(temp_keep.exists(), "unrelated files in %TEMP% must remain");
        assert!(temp_dir_keep.is_dir(), "directories must never be deleted");

        let _ = fs::remove_dir_all(&root);
    }
}
