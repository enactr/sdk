//! Singleflight ES256 JWT `TokenManager` and idempotent read / non-retryable
//! mutation RPC execution wrappers.

use std::fmt;
use std::future::Future;
use std::time::{Duration, Instant};

use connectrpc::client::CallOptions;
use connectrpc::{ConnectError, ErrorCode};
use tokio::sync::{Mutex, RwLock};

use crate::error::Error;
use crate::transport::{
    MAX_RETRY_ATTEMPTS, SecretString, backoff_delay, bearer_options,
    exchange_raw_token_with_timeout, retry_after_from_connect_error,
};

#[derive(Clone)]
struct CachedJwt {
    token: SecretString,
    refresh_at: Instant,
    generation: u64,
}

/// Manages the lifecycle of the short-lived ES256 JWT exchanged from a raw
/// workspace API token (`ENACTR_TOKEN`).
///
/// - Fast path: shared `RwLock` read while `now < refresh_at`.
/// - Singleflight refresh: concurrent callers coalesce behind `refresh_lock` so
///   only one `POST /auth/token` executes per expiry window.
/// - Reactive 401 retry-once: `refresh_after_unauthenticated` forces a single
///   refresh if the token generation has not already advanced.
pub(crate) struct TokenManager {
    raw_token: SecretString,
    server_url: String,
    http: reqwest::Client,
    timeout: Duration,
    cached: RwLock<Option<CachedJwt>>,
    refresh_lock: Mutex<()>,
}

impl fmt::Debug for TokenManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenManager")
            .field("server_url", &self.server_url)
            .field("raw_token", &"[REDACTED]")
            .field("cached", &"[REDACTED]")
            .finish()
    }
}

impl TokenManager {
    pub(crate) fn new(
        server_url: String,
        raw_token: SecretString,
        http: reqwest::Client,
        timeout: Duration,
    ) -> Self {
        Self {
            raw_token,
            server_url,
            http,
            timeout,
            cached: RwLock::new(None),
            refresh_lock: Mutex::new(()),
        }
    }

    /// Returns a valid `(jwt, generation)`, refreshing proactively once
    /// `now >= obtained_at + max(expires_in - 120, expires_in / 2)`.
    pub(crate) async fn get_token(&self) -> Result<(SecretString, u64), Error> {
        let now = Instant::now();
        let prev_gen = {
            let guard = self.cached.read().await;
            if let Some(c) = guard.as_ref() {
                if now < c.refresh_at {
                    return Ok((c.token.clone(), c.generation));
                }
                Some(c.generation)
            } else {
                None
            }
        };

        self.refresh_singleflight(prev_gen, false).await
    }

    /// Forces a singleflight refresh after an unexpected `Unauthenticated` RPC
    /// response, unless another caller has already advanced the generation.
    pub(crate) async fn refresh_after_unauthenticated(
        &self,
        failed_generation: u64,
    ) -> Result<(SecretString, u64), Error> {
        self.refresh_singleflight(Some(failed_generation), true)
            .await
    }

    async fn refresh_singleflight(
        &self,
        expected_gen: Option<u64>,
        force: bool,
    ) -> Result<(SecretString, u64), Error> {
        let _lock = self.refresh_lock.lock().await;
        let now = Instant::now();

        {
            let guard = self.cached.read().await;
            if let Some(c) = guard.as_ref() {
                let already_advanced = match expected_gen {
                    Some(g) => c.generation != g,
                    None => true,
                };
                if already_advanced && (force || now < c.refresh_at) {
                    return Ok((c.token.clone(), c.generation));
                }
                if !force && now < c.refresh_at {
                    return Ok((c.token.clone(), c.generation));
                }
            }
        }

        let obtained_at = Instant::now();
        let (jwt, expires_in) = exchange_raw_token_with_timeout(
            &self.http,
            &self.server_url,
            &self.raw_token,
            self.timeout,
        )
        .await?;
        let refresh_after_secs = expires_in.saturating_sub(120).max(expires_in / 2);
        let refresh_at = obtained_at + Duration::from_secs(refresh_after_secs);

        let mut guard = self.cached.write().await;
        let next_gen = guard.as_ref().map_or(1, |c| c.generation + 1);
        *guard = Some(CachedJwt {
            token: jwt.clone(),
            refresh_at,
            generation: next_gen,
        });
        Ok((jwt, next_gen))
    }

    /// Executes an idempotent read-only unary RPC with:
    /// 1. Proactive singleflight JWT acquisition;
    /// 2. Reactive 401 refresh + replay at most once;
    /// 3. Automatic full-jitter backoff retries on transient `Unavailable`
    ///    (up to 3 total attempts).
    pub(crate) async fn call_read<T, F, Fut>(
        &self,
        workspace: Option<&str>,
        mut f: F,
    ) -> Result<T, Error>
    where
        F: FnMut(CallOptions) -> Fut,
        Fut: Future<Output = Result<T, ConnectError>>,
    {
        let mut auth_retried = false;
        let mut transient_attempt = 0usize;

        loop {
            let (token, generation) = self.get_token().await?;
            let opts = bearer_options(&token, workspace)?;
            match f(opts).await {
                Ok(val) => return Ok(val),
                Err(err) if err.code == ErrorCode::Unauthenticated && !auth_retried => {
                    auth_retried = true;
                    let (fresh, _) = self.refresh_after_unauthenticated(generation).await?;
                    let retry_opts = bearer_options(&fresh, workspace)?;
                    match f(retry_opts).await {
                        Ok(val) => return Ok(val),
                        Err(e)
                            if Error::is_retryable_connect(&e)
                                && transient_attempt + 1 < MAX_RETRY_ATTEMPTS =>
                        {
                            let delay = backoff_delay(
                                transient_attempt,
                                retry_after_from_connect_error(&e),
                                self.timeout,
                            );
                            transient_attempt += 1;
                            tokio::time::sleep(delay).await;
                        }
                        Err(e) => return Err(Error::from_connect_error(e)),
                    }
                }
                Err(err)
                    if Error::is_retryable_connect(&err)
                        && transient_attempt + 1 < MAX_RETRY_ATTEMPTS =>
                {
                    let delay = backoff_delay(
                        transient_attempt,
                        retry_after_from_connect_error(&err),
                        self.timeout,
                    );
                    transient_attempt += 1;
                    tokio::time::sleep(delay).await;
                }
                Err(err) => return Err(Error::from_connect_error(err)),
            }
        }
    }

    /// Executes a non-idempotent mutating unary RPC.
    ///
    /// Never retries transient network/503/`Unavailable` failures. Still
    /// performs reactive 401 refresh + replay at most once if the cached JWT
    /// was rejected as `Unauthenticated`.
    pub(crate) async fn call_mutation<T, F, Fut>(
        &self,
        workspace: Option<&str>,
        mut f: F,
    ) -> Result<T, Error>
    where
        F: FnMut(CallOptions) -> Fut,
        Fut: Future<Output = Result<T, ConnectError>>,
    {
        let (token, generation) = self.get_token().await?;
        let opts = bearer_options(&token, workspace)?;
        match f(opts).await {
            Ok(val) => Ok(val),
            Err(err) if err.code == ErrorCode::Unauthenticated => {
                let (fresh, _) = self.refresh_after_unauthenticated(generation).await?;
                let retry_opts = bearer_options(&fresh, workspace)?;
                f(retry_opts).await.map_err(Error::from_connect_error)
            }
            Err(err) => Err(Error::from_connect_error(err)),
        }
    }
}
