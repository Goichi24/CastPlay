use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use tokio_util::sync::CancellationToken;

use crate::services::settings::SettingsService;

/// Downloads a portable Windows UxPlay + GStreamer bundle from GitHub Releases
/// and extracts it into `%LocalAppData%\AirPlayReceiver\engine\`.
pub async fn download_and_install<F>(
    settings_service: &SettingsService,
    cancel: CancellationToken,
    is_en: bool,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: Fn(f64, String) + Send + Sync + 'static,
{
    on_progress(
        2.0,
        if is_en {
            "Finding the latest UxPlay Engine release..."
        } else {
            "กำลังค้นหาเวอร์ชันล่าสุดของ UxPlay Engine..."
        }
        .to_string(),
    );

    let client = reqwest::Client::builder()
        .user_agent(format!("CastPlay/{}", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| {
            if is_en {
                format!("Failed to initialize HTTP client: {e}")
            } else {
                format!("ไม่สามารถสร้าง HTTP Client ได้: {e}")
            }
        })?;

    let download_url = resolve_portable_zip_url(&client, &cancel, is_en)
        .await?
        .ok_or_else(|| {
            if is_en {
                "UxPlay Portable for Windows x64 was not found on GitHub.".to_string()
            } else {
                "ไม่พบไฟล์ UxPlay Portable สำหรับ Windows x64 บน GitHub".to_string()
            }
        })?;

    let temp_zip = std::env::temp_dir().join(format!(
        "uxplay-engine-{}.zip",
        uuid::Uuid::new_v4().simple()
    ));
    let target_dir = settings_service.default_engine_folder.clone();

    let result = async {
        on_progress(
            5.0,
            if is_en {
                "Downloading AirPlay Engine (UxPlay + GStreamer)..."
            } else {
                "กำลังดาวน์โหลด AirPlay Engine (UxPlay + GStreamer)..."
            }
            .to_string(),
        );

        let resp = tokio::select! {
            _ = cancel.cancelled() => return Err(if is_en {
                "Download cancelled.".to_string()
            } else {
                "ยกเลิกการดาวน์โหลดแล้ว".to_string()
            }),
            r = client.get(&download_url).send() => r.map_err(|e| if is_en {
                format!("Download failed: {e}")
            } else {
                format!("ดาวน์โหลดไม่สำเร็จ: {e}")
            })?,
        };

        if !resp.status().is_success() {
            return Err(if is_en {
                format!("Server returned an error (HTTP {})", resp.status())
            } else {
                format!("เซิร์ฟเวอร์ตอบกลับผิดพลาด (HTTP {})", resp.status())
            });
        }

        let total_bytes = resp.content_length().unwrap_or(0);
        let mut file = File::create(&temp_zip).map_err(|e| {
            if is_en {
                format!("Failed to create temporary file: {e}")
            } else {
                format!("ไม่สามารถสร้างไฟล์ชั่วคราวได้: {e}")
            }
        })?;

        let mut stream = resp.bytes_stream();
        let mut total_read: u64 = 0;
        let mut last_reported_pct: f64 = -1.0;

        while let Some(chunk_res) = tokio::select! {
            _ = cancel.cancelled() => return Err(if is_en {
                "Download cancelled.".to_string()
            } else {
                "ยกเลิกการดาวน์โหลดแล้ว".to_string()
            }),
            next = stream.next() => next,
        } {
            let chunk = chunk_res.map_err(|e| {
                if is_en {
                    format!("Connection lost while downloading: {e}")
                } else {
                    format!("การเชื่อมต่อขาดหายขณะดาวน์โหลด: {e}")
                }
            })?;
            file.write_all(&chunk).map_err(|e| {
                if is_en {
                    format!("Failed to write downloaded data: {e}")
                } else {
                    format!("ไม่สามารถเขียนไฟล์ดาวน์โหลดได้: {e}")
                }
            })?;
            total_read += chunk.len() as u64;

            if total_bytes > 0 {
                let pct = 5.0 + (total_read as f64 * 75.0 / total_bytes as f64);
                if (pct - last_reported_pct).abs() >= 0.8 || total_read == total_bytes {
                    last_reported_pct = pct;
                    let mb_read = total_read as f64 / (1024.0 * 1024.0);
                    let mb_total = total_bytes as f64 / (1024.0 * 1024.0);
                    on_progress(
                        pct,
                        if is_en {
                            format!("Downloading... {mb_read:.1} / {mb_total:.1} MB")
                        } else {
                            format!("กำลังดาวน์โหลด... {mb_read:.1} / {mb_total:.1} MB")
                        },
                    );
                }
            } else {
                let mb_read = total_read as f64 / (1024.0 * 1024.0);
                on_progress(
                    40.0,
                    if is_en {
                        format!("Downloading... {mb_read:.1} MB")
                    } else {
                        format!("กำลังดาวน์โหลด... {mb_read:.1} MB")
                    },
                );
            }
        }
        drop(file);

        on_progress(
            82.0,
            if is_en {
                "Extracting AirPlay Engine..."
            } else {
                "กำลังแตกไฟล์ Engine ลงเครื่อง..."
            }
            .to_string(),
        );

        let zip_clone = temp_zip.clone();
        let dir_clone = target_dir.clone();
        let exe_path = tokio::task::spawn_blocking(move || {
            extract_zip_and_locate(&zip_clone, &dir_clone, is_en)
        })
        .await
        .map_err(|e| {
            if is_en {
                format!("Extraction failed: {e}")
            } else {
                format!("แตกไฟล์ไม่สำเร็จ: {e}")
            }
        })??;

        on_progress(
            100.0,
            if is_en {
                "AirPlay Engine installed successfully!"
            } else {
                "ติดตั้ง AirPlay Engine เรียบร้อยแล้ว!"
            }
            .to_string(),
        );
        Ok(exe_path)
    }
    .await;

    let _ = fs::remove_file(&temp_zip);
    result
}

async fn resolve_portable_zip_url(
    client: &reqwest::Client,
    cancel: &CancellationToken,
    is_en: bool,
) -> Result<Option<String>, String> {
    let repos = [("jorjanion/uxplay-desktop", "win-x64.zip")];

    for (repo, asset_match) in repos {
        let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let resp = tokio::select! {
            _ = cancel.cancelled() => return Err(if is_en {
                "Download cancelled.".to_string()
            } else {
                "ยกเลิกการดาวน์โหลดแล้ว".to_string()
            }),
            r = client.get(&api_url).send() => r,
        };

        let Ok(resp) = resp else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        if let Some(assets) = val.get("assets").and_then(|a| a.as_array()) {
            for asset in assets {
                let name = asset
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or_default();
                if name.to_ascii_lowercase().ends_with(asset_match) {
                    if let Some(url) = asset
                        .get("browser_download_url")
                        .and_then(|u| u.as_str())
                    {
                        return Ok(Some(url.to_string()));
                    }
                }
            }
        }
    }

    Ok(None)
}

fn extract_zip_and_locate(zip_path: &Path, target_dir: &Path, is_en: bool) -> Result<PathBuf, String> {
    if target_dir.exists() {
        let _ = fs::remove_dir_all(target_dir);
    }
    fs::create_dir_all(target_dir).map_err(|e| {
        if is_en {
            format!("Failed to create Engine directory: {e}")
        } else {
            format!("ไม่สามารถสร้างโฟลเดอร์ Engine ได้: {e}")
        }
    })?;

    let file = File::open(zip_path).map_err(|e| {
        if is_en {
            format!("Failed to open zip archive: {e}")
        } else {
            format!("ไม่สามารถเปิดไฟล์ zip ได้: {e}")
        }
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        if is_en {
            format!("Corrupted Engine archive: {e}")
        } else {
            format!("ไฟล์แพ็กเกจ Engine เสียหาย: {e}")
        }
    })?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| {
            if is_en {
                format!("Failed to read zip entry: {e}")
            } else {
                format!("อ่านข้อมูลใน zip ไม่สำเร็จ: {e}")
            }
        })?;
        let Some(rel_path) = entry.enclosed_name() else {
            continue;
        };
        let out_path = target_dir.join(rel_path);
        if entry.is_dir() {
            let _ = fs::create_dir_all(&out_path);
        } else {
            if let Some(parent) = out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let mut out_file = File::create(&out_path).map_err(|e| {
                if is_en {
                    format!("Failed to write {}: {e}", out_path.display())
                } else {
                    format!("ไม่สามารถเขียนไฟล์ {}: {e}", out_path.display())
                }
            })?;
            std::io::copy(&mut entry, &mut out_file).map_err(|e| {
                if is_en {
                    format!("Failed to extract {}: {e}", out_path.display())
                } else {
                    format!("แตกไฟล์ {} ไม่สำเร็จ: {e}", out_path.display())
                }
            })?;
        }
    }

    find_uxplay_in_dir(target_dir).ok_or_else(|| {
        if is_en {
            "Extraction completed but uxplay.exe was not found in the archive.".to_string()
        } else {
            "แตกไฟล์สำเร็จแต่ไม่พบไฟล์ uxplay.exe ภายในแพ็กเกจ".to_string()
        }
    })
}

fn find_uxplay_in_dir(root: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("uxplay.exe"))
                .unwrap_or(false)
            {
                return Some(path);
            }
        } else if path.is_dir() {
            if let Some(found) = find_uxplay_in_dir(&path) {
                return Some(found);
            }
        }
    }
    None
}
