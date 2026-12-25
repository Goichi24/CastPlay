//! Feedback submission service for CastPlay (`Cloudflare Worker -> GitHub Issues`).
//!
//! Architecture & security guarantees:
//! - Sends sanitized JSON payloads via HTTPS POST to a Cloudflare Worker (`FEEDBACK_ENDPOINT_URL`,
//!   or build-time `CASTPLAY_FEEDBACK_URL`), which creates a GitHub Issue on `Goichi24/CastPlay`.
//! - **ZERO secrets or GitHub Tokens** are ever embedded in CastPlay's source code or binary.
//! - Provides a pre-filled `github.com/Goichi24/CastPlay/issues/new` fallback URL so users can
//!   always submit feedback even when offline or before a Worker URL is configured.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::services::diag_log;

pub const GITHUB_NEW_ISSUE_BASE_URL: &str = "https://github.com/Goichi24/CastPlay/issues/new";
pub const FEEDBACK_MIN_CHARS: usize = 5;
pub const FEEDBACK_MAX_CHARS: usize = 2000;
pub const CONTACT_MAX_CHARS: usize = 120;
pub const DIAGNOSTICS_MAX_CHARS: usize = 1600;

/// Default Cloudflare Worker endpoint URL for direct in-app feedback submission.
/// Deploy `docs/feedback-worker/worker.js`, paste your Worker URL here (or set the
/// `CASTPLAY_FEEDBACK_URL` environment variable at compile time), and rebuild.
pub const FEEDBACK_ENDPOINT_URL: &str = "";

/// Returns the active feedback endpoint URL (prefers build-time `CASTPLAY_FEEDBACK_URL`).
pub fn feedback_endpoint_url() -> &'static str {
    option_env!("CASTPLAY_FEEDBACK_URL")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(FEEDBACK_ENDPOINT_URL)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FeedbackCategory {
    #[default]
    Bug,
    Feature,
    General,
}

impl FeedbackCategory {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Feature,
            2 => Self::General,
            _ => Self::Bug,
        }
    }

    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::Bug => "bug",
            Self::Feature => "feature",
            Self::General => "general",
        }
    }

    pub fn github_label(self) -> &'static str {
        match self {
            Self::Bug => "bug",
            Self::Feature => "enhancement",
            Self::General => "feedback",
        }
    }

    pub fn title_prefix(self) -> &'static str {
        match self {
            Self::Bug => "[Bug]",
            Self::Feature => "[Feature]",
            Self::General => "[Feedback]",
        }
    }
}

/// JSON payload sent to the CastPlay Feedback Cloudflare Worker.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeedbackPayload {
    pub category: String,
    pub message: String,
    pub contact: String,
    pub app_version: String,
    pub os_info: String,
    pub diagnostics_summary: String,
    pub language: String,
}

#[derive(Debug, Deserialize)]
struct WorkerResponse {
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    issue_number: Option<u64>,
    #[serde(default)]
    error: Option<String>,
}

/// Result of attempting to send feedback through the Cloudflare Worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedbackSubmitOutcome {
    Sent { issue_number: Option<u64> },
    NotConfigured { fallback_url: String },
    Failed { error: String, fallback_url: String },
}

/// Validates and trims the user's feedback message against min/max character limits.
pub fn validate_feedback_message(raw: &str, is_en: bool) -> Result<String, String> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 {
        return Err(if is_en {
            "Please enter your feedback message before sending.".to_string()
        } else {
            "กรุณาพิมพ์ข้อความข้อเสนอแนะก่อนส่ง".to_string()
        });
    }
    if count < FEEDBACK_MIN_CHARS {
        return Err(if is_en {
            format!("Please enter at least {FEEDBACK_MIN_CHARS} characters.")
        } else {
            format!("กรุณาพิมพ์อย่างน้อย {FEEDBACK_MIN_CHARS} ตัวอักษร")
        });
    }
    if count > FEEDBACK_MAX_CHARS {
        return Err(if is_en {
            format!("Message is too long ({count}/{FEEDBACK_MAX_CHARS} characters).")
        } else {
            format!("ข้อความยาวเกินกำหนด ({count}/{FEEDBACK_MAX_CHARS} ตัวอักษร)")
        });
    }
    Ok(trimmed.to_string())
}

/// Sanitizes optional diagnostics text by redacting `%USERPROFILE%`, `-pin XXXX`, and MAC addresses,
/// while bounding its length safely.
pub fn sanitize_diagnostics_summary(raw: &str) -> String {
    let mut cleaned_lines = Vec::new();
    for line in raw.lines() {
        let mut s = diag_log::sanitize_log_line(line.trim_end());
        s = redact_mac_addresses(&s);
        if !s.trim().is_empty() {
            cleaned_lines.push(s);
        }
    }
    let joined = cleaned_lines.join("\n");
    truncate_chars(&joined, DIAGNOSTICS_MAX_CHARS)
}

fn redact_mac_addresses(input: &str) -> String {
    // Redact standard 6-byte colon-separated MAC addresses (AA:BB:CC:DD:EE:FF).
    let bytes = input.as_bytes();
    if bytes.len() < 17 {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 17 <= bytes.len() && is_mac_slice(&bytes[i..i + 17]) {
            out.push_str("**:**:**:**:**:**");
            i += 17;
        } else if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn is_mac_slice(s: &[u8]) -> bool {
    if s.len() != 17 {
        return false;
    }
    for (idx, &b) in s.iter().enumerate() {
        if idx % 3 == 2 {
            if b != b':' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

/// Truncates `s` to at most `max_chars` Unicode scalar values cleanly without splitting UTF-8.
pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        s.chars().take(max_chars).collect()
    }
}

/// Collects a safe, privacy-preserving OS string (e.g. `"Windows 11 23H2 (Build 22631, x86_64)"`).
#[cfg(windows)]
pub fn collect_os_info() -> String {
    use winreg::{
        enums::{HKEY_LOCAL_MACHINE, KEY_READ},
        RegKey,
    };

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(cv) = hklm.open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        KEY_READ,
    ) {
        let build_str: String = cv.get_value("CurrentBuildNumber").unwrap_or_default();
        let build_num: u32 = build_str.trim().parse().unwrap_or(0);
        let display_ver: String = cv.get_value("DisplayVersion").unwrap_or_default();
        let os_name = if build_num >= 22000 {
            "Windows 11"
        } else if build_num > 0 {
            "Windows 10"
        } else {
            "Windows"
        };
        let ver_part = if display_ver.trim().is_empty() {
            String::new()
        } else {
            format!(" {}", display_ver.trim())
        };
        if build_num > 0 {
            return format!(
                "{os_name}{ver_part} (Build {build_num}, {})",
                std::env::consts::ARCH
            );
        }
    }
    format!("Windows ({})", std::env::consts::ARCH)
}

#[cfg(not(windows))]
pub fn collect_os_info() -> String {
    format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH)
}

/// Input parameters for constructing a validated [`FeedbackPayload`].
pub struct FeedbackInput<'a> {
    pub category: FeedbackCategory,
    pub message: &'a str,
    pub contact: &'a str,
    pub app_version: &'a str,
    pub os_info: &'a str,
    pub diagnostics_summary: Option<&'a str>,
    pub is_en: bool,
}

/// Builds a validated, sanitized [`FeedbackPayload`] ready to serialize to JSON.
pub fn build_feedback_payload(input: &FeedbackInput<'_>) -> Result<FeedbackPayload, String> {
    let message = validate_feedback_message(input.message, input.is_en)?;
    let contact = truncate_chars(input.contact.trim(), CONTACT_MAX_CHARS);
    let diag = input
        .diagnostics_summary
        .map(sanitize_diagnostics_summary)
        .unwrap_or_default();
    let lang = if input.is_en { "en" } else { "th" };

    Ok(FeedbackPayload {
        category: input.category.as_api_str().to_string(),
        message,
        contact,
        app_version: input.app_version.trim().to_string(),
        os_info: input.os_info.trim().to_string(),
        diagnostics_summary: diag,
        language: lang.to_string(),
    })
}

/// Builds a pre-filled `https://github.com/Goichi24/CastPlay/issues/new` URL containing
/// category labels, a concise title, message draft, app version, OS info, and optional diagnostics.
pub fn build_github_issue_url(
    category: FeedbackCategory,
    message: &str,
    app_version: &str,
    os_info: &str,
    diagnostics_summary: Option<&str>,
) -> String {
    let first_line = message
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let title_snippet = if first_line.is_empty() {
        match category {
            FeedbackCategory::Bug => "Bug report from CastPlay".to_string(),
            FeedbackCategory::Feature => "Feature request from CastPlay".to_string(),
            FeedbackCategory::General => "User feedback from CastPlay".to_string(),
        }
    } else {
        truncate_chars(first_line, 64)
    };
    let title = format!("{} {}", category.title_prefix(), title_snippet);
    let labels = format!("user-feedback,{}", category.github_label());

    let mut body = String::with_capacity(512);
    body.push_str("## Feedback\n");
    if message.trim().is_empty() {
        body.push_str("(Describe the issue or suggestion here)\n");
    } else {
        body.push_str(&truncate_chars(message.trim(), 1200));
        body.push('\n');
    }
    body.push_str("\n## Environment\n");
    body.push_str(&format!("- **CastPlay Version:** v{}\n", app_version.trim()));
    body.push_str(&format!("- **OS:** {}\n", os_info.trim()));

    if let Some(diag) = diagnostics_summary {
        let clean = sanitize_diagnostics_summary(diag);
        if !clean.is_empty() {
            body.push_str("\n## System Info\n```\n");
            body.push_str(&truncate_chars(&clean, 800));
            body.push_str("\n```\n");
        }
    }

    format!(
        "{GITHUB_NEW_ISSUE_BASE_URL}?title={}&labels={}&body={}",
        percent_encode(&title),
        percent_encode(&labels),
        percent_encode(&body),
    )
}

/// RFC 3986 percent-encoding for URL query parameters.
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + input.len() / 4);
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Submits a validated [`FeedbackPayload`] asynchronously to the Cloudflare Worker (10s timeout).
pub async fn submit_feedback(
    endpoint: &str,
    payload: &FeedbackPayload,
    fallback_url: String,
    is_en: bool,
) -> FeedbackSubmitOutcome {
    let trimmed = endpoint.trim();
    if trimmed.is_empty()
        || !(trimmed.starts_with("https://") || trimmed.starts_with("http://"))
    {
        return FeedbackSubmitOutcome::NotConfigured { fallback_url };
    }

    let client = match reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .user_agent(format!("CastPlay/{}", payload.app_version))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return FeedbackSubmitOutcome::Failed {
                error: if is_en {
                    format!("HTTP client error: {e}")
                } else {
                    format!("ไม่สามารถสร้างการเชื่อมต่อ HTTP ได้: {e}")
                },
                fallback_url,
            };
        }
    };

    let resp = match client.post(trimmed).json(payload).send().await {
        Ok(r) => r,
        Err(e) => {
            return FeedbackSubmitOutcome::Failed {
                error: if is_en {
                    format!("Could not reach feedback server: {e}")
                } else {
                    format!("ไม่สามารถเชื่อมต่อเซิร์ฟเวอร์รับข้อเสนอแนะได้: {e}")
                },
                fallback_url,
            };
        }
    };

    let status = resp.status();
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return FeedbackSubmitOutcome::Failed {
            error: if is_en {
                "Too many submissions. Please try again in 10 minutes.".to_string()
            } else {
                "ส่งข้อเสนอแนะถี่เกินไป กรุณาลองใหม่อีกครั้งใน 10 นาที".to_string()
            },
            fallback_url,
        };
    }

    let parsed = resp.json::<WorkerResponse>().await.ok();
    if status.is_success() {
        if let Some(body) = parsed {
            if body.ok {
                return FeedbackSubmitOutcome::Sent {
                    issue_number: body.issue_number,
                };
            }
            if let Some(err) = body.error {
                return FeedbackSubmitOutcome::Failed {
                    error: err,
                    fallback_url,
                };
            }
        }
        return FeedbackSubmitOutcome::Sent { issue_number: None };
    }

    let err_msg = parsed
        .and_then(|b| b.error)
        .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
    FeedbackSubmitOutcome::Failed {
        error: if is_en {
            format!("Feedback server error: {err_msg}")
        } else {
            format!("เซิร์ฟเวอร์ตอบกลับผิดพลาด: {err_msg}")
        },
        fallback_url,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_feedback_message_min_and_max_lengths() {
        assert!(validate_feedback_message("", true).is_err());
        assert!(validate_feedback_message("   ", false).is_err());
        assert!(validate_feedback_message("abcd", true).is_err());
        assert!(validate_feedback_message("กขคง", false).is_err());

        let exact_min = validate_feedback_message("  hello  ", true).unwrap();
        assert_eq!(exact_min, "hello");

        let exact_max = "a".repeat(FEEDBACK_MAX_CHARS);
        assert!(validate_feedback_message(&exact_max, true).is_ok());

        let too_long = "a".repeat(FEEDBACK_MAX_CHARS + 1);
        assert!(validate_feedback_message(&too_long, true).is_err());
        assert!(validate_feedback_message(&too_long, false).is_err());
    }

    #[test]
    fn sanitizes_diagnostics_redacting_pin_and_mac_addresses() {
        let raw = "App Version: v1.6.5\n[START] uxplay.exe -pin 4921 -m AA:BB:CC:DD:EE:FF\nAdapter: Wi-Fi";
        let clean = sanitize_diagnostics_summary(raw);
        assert!(clean.contains("-pin ****"));
        assert!(!clean.contains("4921"));
        assert!(clean.contains("**:**:**:**:**:**"));
        assert!(!clean.contains("AA:BB:CC:DD:EE:FF"));
    }

    #[test]
    fn builds_valid_json_payload_with_expected_schema() {
        let payload = build_feedback_payload(&FeedbackInput {
            category: FeedbackCategory::Feature,
            message: "Please add keyboard shortcut customization.",
            contact: "user@example.com",
            app_version: "1.6.5",
            os_info: "Windows 11 23H2 (Build 22631, x86_64)",
            diagnostics_summary: Some("Engine Found: Yes\nuxplay.exe -pin 8899"),
            is_en: true,
        })
        .expect("payload should build");

        let val = serde_json::to_value(&payload).expect("serialize payload");
        assert_eq!(val["category"], "feature");
        assert_eq!(val["message"], "Please add keyboard shortcut customization.");
        assert_eq!(val["contact"], "user@example.com");
        assert_eq!(val["app_version"], "1.6.5");
        assert_eq!(val["os_info"], "Windows 11 23H2 (Build 22631, x86_64)");
        assert_eq!(val["language"], "en");
        assert!(val["diagnostics_summary"].as_str().unwrap().contains("-pin ****"));
        assert!(!val["diagnostics_summary"].as_str().unwrap().contains("8899"));
    }

    #[test]
    fn builds_prefilled_github_issue_url_with_labels_and_encoded_fields() {
        let url = build_github_issue_url(
            FeedbackCategory::Bug,
            "Stream border resize check\nExtra details",
            "1.6.5",
            "Windows 11 (x86_64)",
            Some("Engine: Yes\nMAC: 11:22:33:44:55:66"),
        );

        assert!(url.starts_with("https://github.com/Goichi24/CastPlay/issues/new?"));
        assert!(url.contains("labels=user-feedback%2Cbug"));
        assert!(url.contains("title=%5BBug%5D%20Stream%20border%20resize%20check"));
        assert!(url.contains("v1.6.5"));
        assert!(!url.contains("11:22:33:44:55:66"));
        assert!(url.contains("%2A%2A%3A%2A%2A"));
    }
}
