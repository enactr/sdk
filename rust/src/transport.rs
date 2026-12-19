//! ConnectRPC HTTP/TLS transport, redacted secrets, loopback plaintext guard,
//! `POST /auth/token` exchange, and request header helpers.

use std::fmt;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use buffa::MessageField;
use buffa_types::google::protobuf::Timestamp;
use chrono::{DateTime, Utc};
use connectrpc::client::{CallOptions, ClientConfig, HttpClient};
use http::Uri;
use serde::Deserialize;
use url::Url;

use crate::error::Error;

/// Default timeout for unary ConnectRPC calls.
pub const DEFAULT_RPC_TIMEOUT: Duration = Duration::from_secs(30);

/// Default connect timeout for establishing TCP/TLS connections.
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Maximum attempts (1 initial + 2 retries) for idempotent operations.
pub(crate) const MAX_RETRY_ATTEMPTS: usize = 3;

/// Base backoff for retries (250ms, 2.0x multiplier, 2s cap, full jitter).
pub(crate) const RETRY_BASE_DELAY: Duration = Duration::from_millis(250);

/// Maximum backoff cap per retry attempt.
pub(crate) const RETRY_MAX_DELAY: Duration = Duration::from_secs(2);

/// Maximum bytes retained from an error response body on `POST /auth/token`.
const MAX_AUTH_ERROR_BODY_BYTES: usize = 512;

/// SDK `User-Agent` header value.
pub const USER_AGENT: &str = concat!("enactr-sdk-rust/", env!("CARGO_PKG_VERSION"));

/// Secret string wrapper that always renders as `"[REDACTED]"` in both
/// [`fmt::Debug`] and [`fmt::Display`].
#[derive(Clone, PartialEq, Eq)]
pub struct SecretString(String);

impl SecretString {
    /// Wraps a raw secret string.
    pub fn new(secret: impl Into<String>) -> Self {
        Self(secret.into())
    }

    /// Exposes the underlying secret value for wire transmission.
    pub fn expose_secret(&self) -> &str {
        &self.0
    }

    /// Returns true if the secret string is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<String> for SecretString {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for SecretString {
    fn from(s: &str) -> Self {
        Self(s.to_owned())
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl fmt::Display for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// Validates and normalizes `server_url`, enforcing that plaintext `http://` is
/// only allowed for loopback hosts (`localhost`, `127.0.0.1`, `[::1]`) unless
/// `allow_insecure_http` is true.
pub fn validate_server_url(server_url: &str, allow_insecure_http: bool) -> Result<String, Error> {
    let trimmed = server_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(Error::Config("server URL must not be empty".to_owned()));
    }
    let parsed = Url::parse(trimmed)
        .map_err(|e| Error::Config(format!("invalid server URL {trimmed:?}: {e}")))?;

    match parsed.scheme() {
        "https" => {}
        "http" => {
            if !allow_insecure_http && !is_loopback_host(&parsed) {
                return Err(Error::Config(format!(
                    "plaintext http:// is only permitted for loopback hosts (localhost, 127.0.0.1, ::1); \
                     use https:// or explicitly set allow_insecure_http(true) for {trimmed:?}"
                )));
            }
        }
        other => {
            return Err(Error::Config(format!(
                "unsupported server URL scheme {other:?}: expected https or http"
            )));
        }
    }

    if parsed.host_str().is_none() {
        return Err(Error::Config(format!(
            "server URL {trimmed:?} is missing a host"
        )));
    }

    Ok(trimmed.to_owned())
}

fn is_loopback_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    let stripped = host.trim_start_matches('[').trim_end_matches(']');
    stripped.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Builds a rustls [`rustls::ClientConfig`] combining Mozilla `webpki-roots`
/// with OS native certificates (`rustls-native-certs`, honoring `SSL_CERT_FILE`
/// and `SSL_CERT_DIR`).
pub fn build_tls_config() -> Arc<rustls::ClientConfig> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let native = rustls_native_certs::load_native_certs();
    for cert in native.certs {
        let _ = roots.add(cert);
    }
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Arc::new(
        rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("ring default TLS versions are valid")
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

/// Builds a ConnectRPC [`HttpClient`] and [`ClientConfig`] for `server_url`.
pub fn build_connect_transport(
    server_url: &str,
    timeout: Duration,
    allow_insecure_http: bool,
) -> Result<(HttpClient, ClientConfig), Error> {
    let normalized = validate_server_url(server_url, allow_insecure_http)?;
    let uri: Uri = normalized
        .parse()
        .map_err(|e| Error::Config(format!("invalid server URI {normalized:?}: {e}")))?;

    let is_https = uri
        .scheme_str()
        .is_some_and(|s| s.eq_ignore_ascii_case("https"));

    let http = if is_https {
        HttpClient::builder()
            .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
            .with_tls(build_tls_config())
    } else {
        HttpClient::builder()
            .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
            .plaintext()
    };

    let config = ClientConfig::new(uri).with_default_timeout(timeout);
    Ok((http, config))
}

/// Builds a [`reqwest::Client`] sharing the same TLS trust store and timeout
/// for `POST /auth/token` exchanges.
pub fn build_exchange_http_client(timeout: Duration) -> Result<reqwest::Client, Error> {
    let mut tls = (*build_tls_config()).clone();
    tls.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    reqwest::Client::builder()
        .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
        .timeout(timeout)
        .user_agent(USER_AGENT)
        .use_preconfigured_tls(tls)
        .build()
        .map_err(|e| Error::Config(format!("failed to construct HTTP client: {e}")))
}

#[derive(Debug, Deserialize)]
struct TokenExchangeResponse {
    access_token: String,
    #[serde(default)]
    expires_in: i64,
}

/// Exchanges a raw workspace API token via `POST {server_url}/auth/token` into
/// `(SecretString, expires_in_secs)`.
///
/// Retries transient transport failures and HTTP 429/502/503/504 up to 3 total
/// attempts with full-jitter exponential backoff. HTTP 401 and 403 fail
/// immediately without retry.
pub async fn exchange_raw_token(
    http: &reqwest::Client,
    server_url: &str,
    raw_token: &SecretString,
) -> Result<(SecretString, u64), Error> {
    exchange_raw_token_with_timeout(http, server_url, raw_token, DEFAULT_RPC_TIMEOUT).await
}

pub(crate) async fn exchange_raw_token_with_timeout(
    http: &reqwest::Client,
    server_url: &str,
    raw_token: &SecretString,
    timeout: Duration,
) -> Result<(SecretString, u64), Error> {
    let url = format!("{}/auth/token", server_url.trim_end_matches('/'));

    for attempt in 0..MAX_RETRY_ATTEMPTS {
        let resp = match http
            .post(&url)
            .json(&serde_json::json!({ "token": raw_token.expose_secret() }))
            .send()
            .await
        {
            Ok(r) => r,
            Err(err) => {
                if attempt + 1 < MAX_RETRY_ATTEMPTS {
                    tokio::time::sleep(backoff_delay(attempt, None, timeout)).await;
                    continue;
                }
                return Err(Error::TokenExchange(format!(
                    "POST /auth/token transport error: {err}"
                )));
            }
        };

        let status = resp.status();
        if status.is_success() {
            let parsed: TokenExchangeResponse = resp.json().await.map_err(|e| {
                Error::TokenExchange(format!("invalid /auth/token response JSON: {e}"))
            })?;
            if parsed.access_token.is_empty() {
                return Err(Error::TokenExchange(
                    "server returned empty access_token".to_owned(),
                ));
            }
            let ttl = if parsed.expires_in > 0 {
                parsed.expires_in as u64
            } else {
                900
            };
            return Ok((SecretString::new(parsed.access_token), ttl));
        }

        let retry_after = parse_retry_after(resp.headers().get("retry-after"));
        let body = read_bounded_error_body(resp).await;

        if status.as_u16() == 401 {
            return Err(Error::Unauthenticated(format!(
                "token exchange rejected (HTTP 401): {body}"
            )));
        }
        if status.as_u16() == 403 {
            return Err(Error::PermissionDenied(format!(
                "token exchange forbidden (HTTP 403): {body}"
            )));
        }
        if matches!(status.as_u16(), 429 | 502 | 503 | 504) && attempt + 1 < MAX_RETRY_ATTEMPTS {
            tokio::time::sleep(backoff_delay(attempt, retry_after, timeout)).await;
            continue;
        }
        return Err(Error::TokenExchange(format!("HTTP {status}: {body}")));
    }

    Err(Error::TokenExchange(
        "token exchange exhausted retry attempts".to_owned(),
    ))
}

async fn read_bounded_error_body(mut resp: reqwest::Response) -> String {
    let mut buf = Vec::new();
    while buf.len() < MAX_AUTH_ERROR_BODY_BYTES {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                let remaining = MAX_AUTH_ERROR_BODY_BYTES - buf.len();
                let take = chunk.len().min(remaining);
                buf.extend_from_slice(&chunk[..take]);
            }
            _ => break,
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// Builds ConnectRPC [`CallOptions`] carrying `Authorization: Bearer <token>`,
/// `User-Agent`, and an optional `enactr-workspace` header (attached strictly
/// when configured).
pub fn bearer_options(token: &SecretString, workspace: Option<&str>) -> Result<CallOptions, Error> {
    let mut opts = CallOptions::default()
        .try_with_header("authorization", format!("Bearer {}", token.expose_secret()))
        .map_err(|_| Error::Config("invalid authorization header value".to_owned()))?
        .try_with_header("user-agent", USER_AGENT)
        .map_err(|e| Error::Config(format!("invalid user-agent header: {e}")))?;

    if let Some(ws) = workspace.map(str::trim).filter(|s| !s.is_empty()) {
        opts = opts
            .try_with_header("enactr-workspace", ws)
            .map_err(|e| Error::Config(format!("invalid enactr-workspace header: {e}")))?;
    }

    Ok(opts)
}

/// Computes full-jitter exponential backoff (`uniform(0, min(RETRY_MAX_DELAY, base * 2^attempt))`),
/// honoring `retry_after` if present and bounded by `max_retry_after` (the configured request timeout).
pub(crate) fn backoff_delay(
    attempt: usize,
    retry_after: Option<Duration>,
    max_retry_after: Duration,
) -> Duration {
    if let Some(ra) = retry_after {
        return ra.min(max_retry_after);
    }
    let factor = 1u32.checked_shl(attempt as u32).unwrap_or(u32::MAX);
    let max_ms = (RETRY_BASE_DELAY.as_millis() as u64)
        .saturating_mul(u64::from(factor))
        .min(RETRY_MAX_DELAY.as_millis() as u64);
    if max_ms == 0 {
        return Duration::ZERO;
    }
    Duration::from_millis(fastrand::u64(0..=max_ms))
}

/// Parses an HTTP `Retry-After` header supporting both delta-seconds and RFC 7231 HTTP-date.
pub(crate) fn parse_retry_after(header: Option<&http::HeaderValue>) -> Option<Duration> {
    let s = header?.to_str().ok()?.trim();
    if let Ok(secs) = s.parse::<u64>() {
        return Some(Duration::from_secs(secs));
    }
    if let Ok(dt) = DateTime::parse_from_rfc2822(s) {
        let delta = dt.with_timezone(&Utc).signed_duration_since(Utc::now());
        return Some(delta.to_std().unwrap_or(Duration::ZERO));
    }
    None
}

/// Extracts a `Retry-After` delay from a ConnectRPC error's response headers.
pub(crate) fn retry_after_from_connect_error(err: &connectrpc::ConnectError) -> Option<Duration> {
    parse_retry_after(err.response_headers().get("retry-after"))
}

/// Converts a protobuf `MessageField<Timestamp>` into an `Option<DateTime<Utc>>`.
pub(crate) fn from_proto_ts(
    field: &MessageField<Timestamp, buffa::Inline<Timestamp>>,
) -> Option<DateTime<Utc>> {
    let ts = field.as_option()?;
    if ts.seconds == 0 && ts.nanos == 0 {
        return None;
    }
    let nanos = u32::try_from(ts.nanos).ok()?;
    DateTime::from_timestamp(ts.seconds, nanos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use http::HeaderValue;

    #[test]
    fn backoff_delay_caps_exponential_at_2s_and_bounds_retry_after_by_timeout() {
        let timeout = Duration::from_secs(30);
        for attempt in 0..8 {
            let d = backoff_delay(attempt, None, timeout);
            assert!(
                d <= RETRY_MAX_DELAY,
                "exponential backoff {d:?} exceeded 2s cap"
            );
        }

        // Retry-After > 2s is preserved up to configured request timeout.
        assert_eq!(
            backoff_delay(0, Some(Duration::from_secs(7)), timeout),
            Duration::from_secs(7)
        );
        // Retry-After exceeding request timeout is clamped to timeout.
        assert_eq!(
            backoff_delay(0, Some(Duration::from_secs(120)), Duration::from_secs(10)),
            Duration::from_secs(10)
        );
    }

    #[test]
    fn parse_retry_after_handles_delta_seconds_and_http_date() {
        assert_eq!(parse_retry_after(None), None);
        assert_eq!(
            parse_retry_after(Some(&HeaderValue::from_static(" 15 "))),
            Some(Duration::from_secs(15))
        );
        assert_eq!(
            parse_retry_after(Some(&HeaderValue::from_static("0"))),
            Some(Duration::ZERO)
        );
        assert_eq!(
            parse_retry_after(Some(&HeaderValue::from_static("not-a-date"))),
            None
        );

        let future = (Utc::now() + chrono::Duration::seconds(10))
            .format("%a, %d %b %Y %H:%M:%S GMT")
            .to_string();
        let future_hdr = HeaderValue::from_str(&future).unwrap();
        let parsed = parse_retry_after(Some(&future_hdr)).expect("RFC 7231 future HTTP-date");
        assert!(
            parsed >= Duration::from_secs(7) && parsed <= Duration::from_secs(11),
            "unexpected future Retry-After delta: {parsed:?}"
        );

        let past = HeaderValue::from_static("Wed, 21 Oct 2015 07:28:00 GMT");
        assert_eq!(parse_retry_after(Some(&past)), Some(Duration::ZERO));
    }
}
