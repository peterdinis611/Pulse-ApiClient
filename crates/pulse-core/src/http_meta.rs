//! Small HTTP metadata helpers shared by history analytics, runners, and CLI/MCP.
//!
//! Covers status classification, content-type sniffing, and common response headers
//! (`Retry-After`, rate-limit hints) without pulling in a full HTTP stack.

use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Coarse HTTP status class used in analytics / filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusClass {
    Informational,
    Success,
    Redirect,
    ClientError,
    ServerError,
    /// Status `0` or otherwise invalid / transport failure marker.
    Error,
}

impl StatusClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Informational => "1xx",
            Self::Success => "2xx",
            Self::Redirect => "3xx",
            Self::ClientError => "4xx",
            Self::ServerError => "5xx",
            Self::Error => "err",
        }
    }

    /// Bucket used by Overview history analytics (`2xx` / `3xx` / `4xx` / `5xx` / `err`).
    pub fn analytics_bucket(self) -> &'static str {
        match self {
            Self::Informational | Self::Success => "2xx",
            Self::Redirect => "3xx",
            Self::ClientError => "4xx",
            Self::ServerError => "5xx",
            Self::Error => "err",
        }
    }
}

/// True for transport failure (`0`) or HTTP ≥ 400.
pub fn is_failed_status(status: u16) -> bool {
    status == 0 || status >= 400
}

pub fn status_class(status: u16) -> StatusClass {
    if status == 0 || status < 100 {
        StatusClass::Error
    } else if status < 200 {
        StatusClass::Informational
    } else if status < 300 {
        StatusClass::Success
    } else if status < 400 {
        StatusClass::Redirect
    } else if status < 500 {
        StatusClass::ClientError
    } else if status < 600 {
        StatusClass::ServerError
    } else {
        StatusClass::Error
    }
}

/// Analytics-oriented bucket (`2xx` / `3xx` / `4xx` / `5xx` / `err`).
pub fn status_bucket(status: u16) -> &'static str {
    status_class(status).analytics_bucket()
}

/// Strip parameters from a Content-Type header (`application/json; charset=utf-8` → `application/json`).
pub fn content_type_mime(raw: &str) -> &str {
    raw.split(';').next().unwrap_or(raw).trim()
}

pub fn is_json_content_type(raw: &str) -> bool {
    let mime = content_type_mime(raw).to_ascii_lowercase();
    mime == "application/json"
        || mime.ends_with("+json")
        || mime == "text/json"
        || mime == "application/json-patch+json"
}

pub fn is_graphql_content_type(raw: &str) -> bool {
    let mime = content_type_mime(raw).to_ascii_lowercase();
    mime == "application/graphql" || mime == "application/graphql+json"
}

pub fn looks_like_json_body(body: &str) -> bool {
    let trimmed = body.trim_start();
    trimmed.starts_with('{') || trimmed.starts_with('[')
}

/// Parsed `Retry-After` — either a delay in seconds or an absolute HTTP-date (as unix seconds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetryAfter {
    Delay(Duration),
    At(SystemTime),
}

impl RetryAfter {
    /// Best-effort seconds to wait from now (absolute dates clamp to zero when past).
    pub fn wait_secs_from(&self, now: SystemTime) -> u64 {
        match self {
            Self::Delay(duration) => duration.as_secs(),
            Self::At(at) => at.duration_since(now).unwrap_or_default().as_secs(),
        }
    }
}

/// Parse `Retry-After` as delta-seconds or (limited) HTTP-date (`RFC 7231` IMF-fix).
pub fn parse_retry_after(raw: &str) -> Option<RetryAfter> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(secs) = trimmed.parse::<u64>() {
        return Some(RetryAfter::Delay(Duration::from_secs(secs)));
    }
    // Minimal IMF-fixdate: `Sun, 18 Dec 2026 19:40:00 GMT`
    parse_http_date(trimmed).map(RetryAfter::At)
}

fn parse_http_date(raw: &str) -> Option<SystemTime> {
    // Avoid pulling chrono — accept a small subset via `httpdate`-less manual parse for GMT.
    // Format: `Wdy, DD Mon YYYY HH:MM:SS GMT`
    let parts: Vec<&str> = raw.split_whitespace().collect();
    if parts.len() < 6 {
        return None;
    }
    let day: u32 = parts[1].parse().ok()?;
    let month = match parts[2] {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year: i32 = parts[3].parse().ok()?;
    let time: Vec<&str> = parts[4].split(':').collect();
    if time.len() != 3 {
        return None;
    }
    let hour: u32 = time[0].parse().ok()?;
    let min: u32 = time[1].parse().ok()?;
    let sec: u32 = time[2].parse().ok()?;
    if !parts[5].eq_ignore_ascii_case("GMT") && !parts[5].eq_ignore_ascii_case("UTC") {
        return None;
    }
    let days = days_from_civil(year, month, day)?;
    let secs = days * 86400 + hour as i64 * 3600 + min as i64 * 60 + sec as i64;
    if secs < 0 {
        return None;
    }
    Some(UNIX_EPOCH + Duration::from_secs(secs as u64))
}

/// Howard Hinnant's civil-from-days inverse (proleptic Gregorian → days since 1970-01-01).
fn days_from_civil(year: i32, month: u32, day: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe as i64 * 365 + yoe as i64 / 4 - yoe as i64 / 100 + doy;
    Some(era as i64 * 146_097 + doe - 719_468)
}

/// Best-effort rate-limit snapshot from common response headers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RateLimitInfo {
    pub limit: Option<u64>,
    pub remaining: Option<u64>,
    pub reset_unix: Option<u64>,
    pub retry_after: Option<RetryAfter>,
}

/// Scan header pairs `(name, value)` for `Retry-After` and `X-RateLimit-*` / IETF RateLimit fields.
pub fn parse_rate_limit_headers<'a, I>(headers: I) -> RateLimitInfo
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let mut info = RateLimitInfo::default();
    for (name, value) in headers {
        let key = name.trim();
        if key.eq_ignore_ascii_case("retry-after") {
            info.retry_after = parse_retry_after(value);
            continue;
        }
        if key.eq_ignore_ascii_case("x-ratelimit-limit")
            || key.eq_ignore_ascii_case("ratelimit-limit")
        {
            info.limit = value.trim().split(',').next().and_then(|part| {
                part.trim()
                    .split_whitespace()
                    .next()
                    .and_then(|token| token.parse().ok())
            });
            continue;
        }
        if key.eq_ignore_ascii_case("x-ratelimit-remaining")
            || key.eq_ignore_ascii_case("ratelimit-remaining")
        {
            info.remaining = value.trim().split(',').next().and_then(|part| {
                part.trim()
                    .split_whitespace()
                    .next()
                    .and_then(|token| token.parse().ok())
            });
            continue;
        }
        if key.eq_ignore_ascii_case("x-ratelimit-reset")
            || key.eq_ignore_ascii_case("ratelimit-reset")
        {
            info.reset_unix = value.trim().parse().ok();
        }
    }
    info
}

/// JSON view of [`RateLimitInfo`] for CLI / MCP / PyO3.
pub fn rate_limit_to_json(info: &RateLimitInfo) -> Value {
    json!({
        "limit": info.limit,
        "remaining": info.remaining,
        "resetUnix": info.reset_unix,
        "retryAfterSecs": info.retry_after.as_ref().map(|item| item.wait_secs_from(SystemTime::now())),
    })
}

/// Safe (read-only) HTTP methods — inverse of mutating.
pub fn is_safe_method(method: &str) -> bool {
    matches!(
        method.trim().to_ascii_uppercase().as_str(),
        "GET" | "HEAD" | "OPTIONS" | "TRACE"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_status() {
        assert!(is_failed_status(0));
        assert!(is_failed_status(404));
        assert!(!is_failed_status(204));
        assert_eq!(status_bucket(201), "2xx");
        assert_eq!(status_bucket(302), "3xx");
        assert_eq!(status_bucket(503), "5xx");
        assert_eq!(status_class(101), StatusClass::Informational);
    }

    #[test]
    fn content_type_helpers() {
        assert!(is_json_content_type("application/json; charset=utf-8"));
        assert!(is_json_content_type("application/vnd.api+json"));
        assert!(!is_json_content_type("text/plain"));
        assert!(looks_like_json_body("\n{\"a\":1}"));
        assert_eq!(content_type_mime("text/html; charset=utf-8"), "text/html");
    }

    #[test]
    fn retry_after_delta() {
        let parsed = parse_retry_after("120").unwrap();
        assert_eq!(parsed, RetryAfter::Delay(Duration::from_secs(120)));
        assert_eq!(parsed.wait_secs_from(SystemTime::now()), 120);
    }

    #[test]
    fn retry_after_http_date() {
        let parsed = parse_retry_after("Wed, 01 Jan 2020 00:00:00 GMT").unwrap();
        match parsed {
            RetryAfter::At(_) => {}
            other => panic!("expected At, got {other:?}"),
        }
    }

    #[test]
    fn rate_limit_headers() {
        let info = parse_rate_limit_headers([
            ("X-RateLimit-Limit", "60"),
            ("X-RateLimit-Remaining", "12"),
            ("X-RateLimit-Reset", "1700000000"),
            ("Retry-After", "30"),
        ]);
        assert_eq!(info.limit, Some(60));
        assert_eq!(info.remaining, Some(12));
        assert_eq!(info.reset_unix, Some(1_700_000_000));
        assert_eq!(info.retry_after, Some(RetryAfter::Delay(Duration::from_secs(30))));
    }

    #[test]
    fn safe_methods() {
        assert!(is_safe_method("get"));
        assert!(!is_safe_method("POST"));
    }
}
