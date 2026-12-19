//! Typed error hierarchy for `enactr-sdk`.

/// Errors returned by Enactr SDK operations.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Invalid local configuration (missing URL, missing or conflicting tokens,
    /// plaintext non-loopback URL, etc.).
    #[error("configuration error: {0}")]
    Config(String),

    /// Failed to exchange a workspace API token via `POST /auth/token`.
    #[error("token exchange failed: {0}")]
    TokenExchange(String),

    /// Authentication failed or credentials were rejected (`unauthenticated`).
    #[error("unauthenticated: {0}")]
    Unauthenticated(String),

    /// Caller lacks required workspace role or permission (`permission_denied`).
    #[error("permission denied: {0}")]
    PermissionDenied(String),

    /// Requested resource was not found or workspace mismatch (`not_found`).
    #[error("not found: {0}")]
    NotFound(String),

    /// Operation rejected due to current resource state (`failed_precondition`).
    #[error("failed precondition: {0}")]
    FailedPrecondition(String),

    /// Request payload or parameter was invalid (`invalid_argument`).
    #[error("invalid argument: {0}")]
    InvalidArgument(String),

    /// Quota, rate limit, or resource cap exceeded (`resource_exhausted`).
    #[error("resource exhausted: {0}")]
    ResourceExhausted(String),

    /// Transient service unavailability or deadline exceeded (`unavailable` / `deadline_exceeded`).
    #[error("unavailable: {0}")]
    Unavailable(String),

    /// Offline structural validation failed on a [`Flow`](crate::flow::Flow) or action slice.
    #[error("flow validation failed: {0}")]
    FlowValidation(String),

    /// Unmapped ConnectRPC transport or protocol error.
    #[cfg(feature = "client")]
    #[error("rpc error: {0}")]
    Rpc(connectrpc::ConnectError),
}

#[cfg(feature = "client")]
impl Error {
    /// Maps a [`connectrpc::ConnectError`] into the corresponding typed [`Error`] variant.
    pub fn from_connect_error(err: connectrpc::ConnectError) -> Self {
        use connectrpc::ErrorCode;

        let msg = err
            .message
            .clone()
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| err.to_string());

        match err.code {
            ErrorCode::Unauthenticated => Self::Unauthenticated(msg),
            ErrorCode::PermissionDenied => Self::PermissionDenied(msg),
            ErrorCode::NotFound => Self::NotFound(msg),
            ErrorCode::FailedPrecondition => Self::FailedPrecondition(msg),
            ErrorCode::InvalidArgument => Self::InvalidArgument(msg),
            ErrorCode::ResourceExhausted => Self::ResourceExhausted(msg),
            ErrorCode::Unavailable | ErrorCode::DeadlineExceeded => Self::Unavailable(msg),
            _ => Self::Rpc(err),
        }
    }

    /// Returns true if a [`connectrpc::ConnectError`] represents a transient failure
    /// eligible for automatic retry on idempotent read-only RPCs.
    pub(crate) fn is_retryable_connect(err: &connectrpc::ConnectError) -> bool {
        use connectrpc::ErrorCode;
        // Connect maps HTTP 429/502/503/504 and transport resets to Unavailable,
        // and rate limits may also surface as ResourceExhausted with Retry-After.
        matches!(err.code, ErrorCode::Unavailable)
            || (err.code == ErrorCode::ResourceExhausted
                && err.response_headers().contains_key("retry-after"))
    }
}

#[cfg(feature = "client")]
impl From<connectrpc::ConnectError> for Error {
    fn from(err: connectrpc::ConnectError) -> Self {
        Self::from_connect_error(err)
    }
}

#[cfg(all(test, feature = "client"))]
mod tests {
    use super::*;
    use connectrpc::{ConnectError, ErrorCode};
    use http::{HeaderMap, HeaderValue};

    #[test]
    fn is_retryable_connect_requires_retry_after_for_resource_exhausted() {
        assert!(Error::is_retryable_connect(&ConnectError::new(
            ErrorCode::Unavailable,
            "down"
        )));
        assert!(!Error::is_retryable_connect(&ConnectError::new(
            ErrorCode::ResourceExhausted,
            "quota"
        )));

        let mut headers = HeaderMap::new();
        headers.insert("retry-after", HeaderValue::from_static("1"));
        let rate_limited =
            ConnectError::new(ErrorCode::ResourceExhausted, "rate limited").with_headers(headers);
        assert!(Error::is_retryable_connect(&rate_limited));

        assert!(!Error::is_retryable_connect(&ConnectError::new(
            ErrorCode::InvalidArgument,
            "bad"
        )));
    }
}
