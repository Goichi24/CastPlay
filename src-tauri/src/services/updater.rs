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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub update_available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_notes: String,
    pub release_url: String,
    /// `"fast"` (replace CastPlay.exe in-place), `"installer"` (run Setup /VERYSILENT), or `"none"`.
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
    pub installer_name: String,
    #[serde(default)]
    pub installer_sha256: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Removes any leftover `CastPlay.exe.old` created by a previous fast self-update.
pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = old_binary_path(&exe);
        if old.exists() {
            let _ = fs::remove_file(&old);
        }
    }
}

fn old_binary_path(exe: &Path) -> PathBuf {
    let mut os = exe.as_os_str().to_os_string();
    os.push(".old");
    PathBuf::from(os)
}

/// Parses a semantic version string such as `"v1.6.0"` or `"1.6.0-rc1"` into `(major, minor, patch)`.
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
        let clean_hash = hash.trim().to_ascii_lowercase();
        if clean_hash.len() == 64 && clean_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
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

/// Checks GitHub Releases for a newer version of CastPlay within `timeout_ms`.
pub async fn check_for_updates(timeout_ms: u64) -> Result<UpdateCheckResult, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(timeout_ms.max(1000)))
        .user_agent(format!("CastPlay/{CURRENT_APP_VERSION}"))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(GITHUB_LATEST_RELEASE_URL)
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

    let latest_version = release.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(CURRENT_APP_VERSION, &latest_version);

    if !update_available {
        return Ok(UpdateCheckResult {
            update_available: false,
            current_version: CURRENT_APP_VERSION.to_string(),
            latest_version,
            release_notes: release.body,
            release_url: release.html_url,
            update_mode: "none".to_string(),
            download_url: String::new(),
            expected_sha256: String::new(),
            asset_name: String::new(),
        });
    }

    // Fetch optional update-manifest.json and/or SHA256SUMS.txt for verified checksums
    let mut checksums: HashMap<String, String> = HashMap::new();
    let mut manifest: Option<UpdateManifest> = None;

    if let Some(m_asset) = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("update-manifest.json"))
    {
        if let Ok(r) = client.get(&m_asset.browser_download_url).send().await {
            if r.status().is_success() {
                if let Ok(m) = r.json::<UpdateManifest>().await {
                    if !m.app_exe_name.is_empty() && !m.app_sha256.is_empty() {
                        checksums.insert(
                            m.app_exe_name.to_ascii_lowercase(),
                            m.app_sha256.to_ascii_lowercase(),
                        );
                    }
                    if !m.installer_name.is_empty() && !m.installer_sha256.is_empty() {
                        checksums.insert(
                            m.installer_name.to_ascii_lowercase(),
                            m.installer_sha256.to_ascii_lowercase(),
                        );
                    }
                    manifest = Some(m);
                }
            }
        }
    }

    if checksums.is_empty() {
        if let Some(sums_asset) = release.assets.iter().find(|a| {
            let n = a.name.to_ascii_lowercase();
            n == "sha256sums.txt" || n.ends_with(".sha256")
        }) {
            if let Ok(r) = client.get(&sums_asset.browser_download_url).send().await {
                if r.status().is_success() {
                    if let Ok(text) = r.text().await {
                        checksums.extend(parse_sha256_sums(&text));
                    }
                }
            }
        }
    }

    let engine_unchanged = manifest
        .as_ref()
        .map(|m| m.engine_version.is_empty() || m.engine_version == CURRENT_ENGINE_VERSION)
        .unwrap_or(true);
    let writable = is_current_exe_dir_writable();

    // Prefer fast app-only binary swap when directory is writable & engine is unchanged
    let app_asset = release.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower == "castplay.exe" || lower == "castplay-win-x64.exe"
    });
    let installer_asset = release.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower.starts_with("castplay-setup") && lower.ends_with(".exe")
    });

    if writable && engine_unchanged {
        if let Some(asset) = app_asset {
            if let Some(sha) = checksums.get(&asset.name.to_ascii_lowercase()) {
                return Ok(UpdateCheckResult {
                    update_available: true,
                    current_version: CURRENT_APP_VERSION.to_string(),
                    latest_version,
                    release_notes: release.body,
                    release_url: release.html_url,
                    update_mode: "fast".to_string(),
                    download_url: asset.browser_download_url.clone(),
                    expected_sha256: sha.clone(),
                    asset_name: asset.name.clone(),
                });
            }
        }
    }

    if let Some(asset) = installer_asset {
        let sha = checksums
            .get(&asset.name.to_ascii_lowercase())
            .cloned()
            .unwrap_or_default();
        return Ok(UpdateCheckResult {
            update_available: true,
            current_version: CURRENT_APP_VERSION.to_string(),
            latest_version,
            release_notes: release.body,
            release_url: release.html_url,
            update_mode: "installer".to_string(),
            download_url: asset.browser_download_url.clone(),
            expected_sha256: sha,
            asset_name: asset.name.clone(),
        });
    }

    Ok(UpdateCheckResult {
        update_available: true,
        current_version: CURRENT_APP_VERSION.to_string(),
        latest_version,
        release_notes: release.body,
        release_url: release.html_url,
        update_mode: "none".to_string(),
        download_url: String::new(),
        expected_sha256: String::new(),
        asset_name: String::new(),
    })
}

/// Downloads the update asset, strictly verifies its SHA-256 checksum, and either:
/// - swaps `CastPlay.exe` -> `CastPlay.exe.old` and relaunches (`fast` mode), or
/// - launches the Inno Setup installer silently with `/VERYSILENT /NORESTART` (`installer` mode).
pub async fn download_and_apply_update<F>(
    info: &UpdateCheckResult,
    on_progress: F,
) -> Result<(), String>
where
    F: Fn(UpdaterProgressEvent) + Send + Sync,
{
    if info.download_url.is_empty() {
        return Err("No downloadable update asset found in this release.".to_string());
    }
    if info.expected_sha256.len() != 64 {
        return Err("Missing SHA-256 checksum for update verification; aborting for safety.".to_string());
    }

    on_progress(UpdaterProgressEvent {
        stage: "downloading".to_string(),
        percent: 0.0,
        message: format!("Downloading {}...", info.asset_name),
        latest_version: Some(info.latest_version.clone()),
    });

    let client = reqwest::Client::builder()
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
    let mut file =
        fs::File::create(&tmp_path).map_err(|e| format!("Failed to create temp update file: {e}"))?;

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_pct: i32 = -1;
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                let _ = fs::remove_file(&tmp_path);
                return Err(format!("Stream download interrupted: {e}"));
            }
        };
        if let Err(e) = file.write_all(&chunk) {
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

    if !actual_sha.eq_ignore_ascii_case(&info.expected_sha256) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "SHA-256 checksum mismatch! Expected {}, got {actual_sha}",
            info.expected_sha256
        ));
    }

    on_progress(UpdaterProgressEvent {
        stage: "applying".to_string(),
        percent: 100.0,
        message: "Applying update & restarting...".to_string(),
        latest_version: Some(info.latest_version.clone()),
    });

    if info.update_mode == "fast" {
        let current_exe =
            std::env::current_exe().map_err(|e| format!("Cannot locate current executable: {e}"))?;
        let old_exe = old_binary_path(&current_exe);
        let _ = fs::remove_file(&old_exe);
        fs::rename(&current_exe, &old_exe)
            .map_err(|e| format!("Failed to stage old executable: {e}"))?;

        if let Err(e) = fs::rename(&tmp_path, &current_exe) {
            // Rollback if moving new exe fails
            let _ = fs::rename(&old_exe, &current_exe);
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("Failed to install new executable: {e}"));
        }

        std::process::Command::new(&current_exe)
            .spawn()
            .map_err(|e| format!("Failed to relaunch updated CastPlay: {e}"))?;
        Ok(())
    } else {
        let installer_exe = tmp_path.with_extension("exe");
        fs::rename(&tmp_path, &installer_exe)
            .map_err(|e| format!("Failed to prepare installer executable: {e}"))?;

        std::process::Command::new(&installer_exe)
            .args(["/VERYSILENT", "/NORESTART"])
            .spawn()
            .map_err(|e| format!("Failed to launch silent installer: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_accurately() {
        assert!(is_newer_version("1.5.0", "1.6.0"));
        assert!(is_newer_version("1.5.0", "v1.6.0"));
        assert!(is_newer_version("1.6.0", "1.6.1"));
        assert!(is_newer_version("1.6.0", "2.0.0"));
        assert!(!is_newer_version("1.6.0", "1.6.0"));
        assert!(!is_newer_version("1.6.0", "v1.6.0"));
        assert!(!is_newer_version("1.6.0", "1.5.9"));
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
            "# CastPlay checksums\n{hash}  CastPlay.exe\n{hash} *releases/CastPlay-Setup-v1.6.0.exe\n"
        );
        let parsed = parse_sha256_sums(&sums);
        assert_eq!(parsed.get("castplay.exe").map(String::as_str), Some(hash.as_str()));
        assert_eq!(
            parsed.get("castplay-setup-v1.6.0.exe").map(String::as_str),
            Some(hash.as_str())
        );
    }

    #[test]
    fn parses_update_manifest_json() {
        let json = r#"{
            "version": "1.6.0",
            "engine_version": "1.74",
            "app_exe_name": "CastPlay.exe",
            "app_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "installer_name": "CastPlay-Setup-v1.6.0.exe",
            "installer_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
        }"#;
        let m: UpdateManifest = serde_json::from_str(json).expect("manifest parses");
        assert_eq!(m.version, "1.6.0");
        assert_eq!(m.engine_version, "1.74");
        assert_eq!(m.app_exe_name, "CastPlay.exe");
    }
}
