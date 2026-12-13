//! Consent-gated crash report intake.
//!
//! The desktop client only uploads a report after the user enables the
//! optional crash-reporting preference and confirms the upload. The server
//! applies the same redaction rules again before anything is stored, so a
//! modified or older client cannot bypass them.

use std::sync::OnceLock;

use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

use crate::database::Database;

const MAX_MESSAGE_CHARS: usize = 600;
const MAX_EVENTS: usize = 200;
const MAX_IDENTIFIER_CHARS: usize = 128;
const MAX_PAYLOAD_BYTES: usize = 64 * 1024;
pub const REPORTS_PER_HOUR: i64 = 10;

/// Compiled once per process: a report can contain hundreds of strings, and
/// recompiling the same pattern for each of them would be a needless CPU cost.
fn pattern(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("redaction pattern is valid"))
}

static SECRET_ASSIGNMENT: OnceLock<Regex> = OnceLock::new();
static BEARER: OnceLock<Regex> = OnceLock::new();
static KNOWN_PREFIX: OnceLock<Regex> = OnceLock::new();
static EMAIL: OnceLock<Regex> = OnceLock::new();
static URL_QUERY: OnceLock<Regex> = OnceLock::new();
static LONG_HEX: OnceLock<Regex> = OnceLock::new();
static LONG_TOKEN: OnceLock<Regex> = OnceLock::new();

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReportEvent {
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReportSubmission {
    pub device_id: String,
    pub app_version: String,
    pub platform: String,
    pub generated_at: String,
    #[serde(default)]
    pub events: Vec<ReportEvent>,
    #[serde(default)]
    pub diagnostics: Value,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ReportRecord {
    pub id: Uuid,
    pub device_id: String,
    pub app_version: String,
    pub platform: String,
    pub received_at: DateTime<Utc>,
    pub payload: Value,
}

/// Remove credentials, addresses and opaque identifiers before a report is
/// persisted. This mirrors `apps/desktop/src-tauri/src/reporting.rs` so the
/// client and server accept and reject the same data.
pub fn redact(input: &str) -> String {
    let mut value = input.to_string();

    value = pattern(
        &SECRET_ASSIGNMENT,
        r"(?i)\b(api[_-]?key|apikey|password|passphrase|secret|token|authorization|private[_-]?key)\b\s*[:=]\s*\S+",
    )
    .replace_all(&value, "$1=[redacted]")
    .to_string();
    value = pattern(&BEARER, r"(?i)\bbearer\s+[A-Za-z0-9._~+/=-]{16,}")
        .replace_all(&value, "Bearer [redacted]")
        .to_string();
    value = pattern(
        &KNOWN_PREFIX,
        r"(?i)\b(?:sk|pk|rk|ghp|gho|glpat|xox[baprs]|ya29)[-_][A-Za-z0-9_-]{12,}",
    )
    .replace_all(&value, "[redacted]")
    .to_string();
    value = pattern(&EMAIL, r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}")
        .replace_all(&value, "[email]")
        .to_string();
    value = pattern(&URL_QUERY, r"(https?://[^\s?#]+)[?#][^\s]*")
        .replace_all(&value, "$1")
        .to_string();
    value = pattern(&LONG_HEX, r"\b[A-Fa-f0-9]{32,}\b")
        .replace_all(&value, "[redacted]")
        .to_string();
    value = pattern(&LONG_TOKEN, r"\b[A-Za-z0-9+/]{40,}={0,2}\b")
        .replace_all(&value, "[redacted]")
        .to_string();

    value.trim().chars().take(MAX_MESSAGE_CHARS).collect()
}

fn sensitive_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    [
        "api_key",
        "apikey",
        "password",
        "passphrase",
        "secret",
        "token",
        "authorization",
        "private_key",
    ]
    .into_iter()
    .any(|needle| key.contains(needle))
}

fn redact_value(value: &mut Value) {
    match value {
        Value::String(text) => *text = redact(text),
        Value::Array(items) => items.iter_mut().for_each(redact_value),
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                if sensitive_key(key) {
                    *item = Value::String("[redacted]".into());
                } else {
                    redact_value(item);
                }
            }
        }
        _ => {}
    }
}

fn limited_identifier(value: &str, field: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("{field} is required"));
    }
    if trimmed.chars().count() > MAX_IDENTIFIER_CHARS {
        return Err(format!("{field} is too long"));
    }
    Ok(trimmed.to_string())
}

/// Validate a submission, redact every string and enforce the stored payload
/// size. The returned value is exactly what the API stores and returns.
pub fn sanitize(input: &ReportSubmission) -> Result<Value, String> {
    let device_id = limited_identifier(&input.device_id, "device_id")?;
    let app_version = limited_identifier(&input.app_version, "app_version")?;
    let platform = limited_identifier(&input.platform, "platform")?;
    let generated_at = limited_identifier(&input.generated_at, "generated_at")?;
    if input.events.len() > MAX_EVENTS {
        return Err(format!("a report may contain at most {MAX_EVENTS} events"));
    }
    if !input.diagnostics.is_object() && !input.diagnostics.is_null() {
        return Err("diagnostics must be a JSON object".into());
    }

    let mut payload = serde_json::json!({
        "format": "elyra-crash-report",
        "schema": 1,
        "device_id": device_id,
        "app_version": app_version,
        "platform": platform,
        "generated_at": generated_at,
        "events": input.events,
        "diagnostics": input.diagnostics,
    });
    redact_value(&mut payload);

    let bytes = serde_json::to_vec(&payload).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_PAYLOAD_BYTES {
        return Err("report payload is too large".into());
    }
    Ok(payload)
}

pub async fn recent_count(database: &Database, user_id: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM crash_reports
         WHERE user_id = $1 AND received_at > NOW() - INTERVAL '1 hour'",
    )
    .bind(user_id)
    .fetch_one(&database.0)
    .await
}

pub async fn insert(
    database: &Database,
    user_id: Uuid,
    submission: &ReportSubmission,
    payload: &Value,
) -> Result<ReportRecord, sqlx::Error> {
    sqlx::query_as::<_, ReportRecord>(
        "INSERT INTO crash_reports (id, user_id, device_id, app_version, platform, payload)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, device_id, app_version, platform, received_at, payload",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(submission.device_id.trim())
    .bind(submission.app_version.trim())
    .bind(submission.platform.trim())
    .bind(payload.clone())
    .fetch_one(&database.0)
    .await
}

pub async fn list(
    database: &Database,
    user_id: Uuid,
    limit: i64,
) -> Result<Vec<ReportRecord>, sqlx::Error> {
    sqlx::query_as::<_, ReportRecord>(
        "SELECT id, device_id, app_version, platform, received_at, payload
         FROM crash_reports WHERE user_id = $1
         ORDER BY received_at DESC LIMIT $2",
    )
    .bind(user_id)
    .bind(limit.clamp(1, 100))
    .fetch_all(&database.0)
    .await
}

pub async fn delete(
    database: &Database,
    user_id: Uuid,
    report_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM crash_reports WHERE id = $1 AND user_id = $2")
        .bind(report_id)
        .bind(user_id)
        .execute(&database.0)
        .await?;
    Ok(result.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn submission() -> ReportSubmission {
        ReportSubmission {
            device_id: "device-1".into(),
            app_version: "0.5.1".into(),
            platform: "windows x86_64".into(),
            generated_at: "2026-12-13 10:00:00".into(),
            events: vec![ReportEvent {
                level: "error".into(),
                category: "sync".into(),
                code: "sync.status".into(),
                message: "Failed for ada@example.com with api_key=abc123XYZ".into(),
                created_at: Some("2026-12-13 10:00:00".into()),
            }],
            diagnostics: serde_json::json!({
                "app_version": "0.5.1",
                "nested": { "token": "secret-token-value", "note": "mail from ada@example.com" }
            }),
        }
    }

    #[test]
    fn redaction_removes_secrets_and_addresses() {
        let message =
            "Failed for ada@example.com with api_key=abc123XYZ and Bearer sk-live-12345678901234567890";
        let redacted = redact(message);
        assert!(!redacted.contains("ada@example.com"));
        assert!(!redacted.contains("abc123XYZ"));
        assert!(!redacted.contains("sk-live"));
        assert!(redacted.contains("[email]"));
        assert!(redacted.contains("[redacted]"));
    }

    #[test]
    fn sanitize_redacts_nested_diagnostics() {
        let payload = sanitize(&submission()).expect("valid report");
        assert_eq!(
            payload["events"][0]["message"],
            "Failed for [email] with api_key=[redacted]"
        );
        assert_eq!(payload["diagnostics"]["nested"]["token"], "[redacted]");
        assert_eq!(
            payload["diagnostics"]["nested"]["note"],
            "mail from [email]"
        );
        assert!(!payload.to_string().contains("ada@example.com"));
    }

    #[test]
    fn sanitize_rejects_oversized_or_invalid_reports() {
        let mut report = submission();
        report.device_id = " ".into();
        assert!(sanitize(&report).is_err());

        let mut report = submission();
        report.events = (0..=MAX_EVENTS)
            .map(|_| ReportEvent {
                level: "info".into(),
                category: "app".into(),
                code: "app.start".into(),
                message: "started".into(),
                created_at: None,
            })
            .collect();
        assert!(sanitize(&report).is_err());

        let mut report = submission();
        // Redaction truncates each string to 600 characters, so a single huge
        // blob cannot overshoot the limit; many redacted strings can.
        let chunk = "ab ".repeat(200);
        report.diagnostics = serde_json::json!({
            "items": (0..300).map(|_| chunk.clone()).collect::<Vec<_>>()
        });
        assert!(sanitize(&report).is_err());
    }

    #[test]
    fn sanitize_limits_identifier_length() {
        let mut report = submission();
        report.platform = "p".repeat(MAX_IDENTIFIER_CHARS + 1);
        assert!(sanitize(&report).is_err());
    }
}
