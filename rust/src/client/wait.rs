//! Adaptive polling waiter (`WaitOptions`, callbacks, and `wait_for_run`)
//! and lazy `RunsClient::stream` paginator.

use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::pin::Pin;
use std::time::{Duration, Instant};

use futures::Stream;

use crate::error::Error;

use super::run_types::{ActionInfo, ListRunsOptions, RunInfo, RunSnapshot};
use super::runs::RunsClient;

/// Callback invoked when a run or any action state changes during `runs().wait()`.
pub type OnUpdateCallback = Box<dyn FnMut(&RunSnapshot) + Send>;

/// Callback invoked once per newly blocked action during `runs().wait()`.
pub type OnBlockedActionCallback = Box<dyn FnMut(&ActionInfo) + Send>;

/// Options controlling `runs().wait()`.
pub struct WaitOptions {
    pub timeout: Option<Duration>,
    pub max_poll_interval: Duration,
    pub stop_on_blocked: bool,
    pub on_update: Option<OnUpdateCallback>,
    pub on_blocked_action: Option<OnBlockedActionCallback>,
}

impl Default for WaitOptions {
    fn default() -> Self {
        Self {
            timeout: None,
            max_poll_interval: Duration::from_secs(5),
            stop_on_blocked: false,
            on_update: None,
            on_blocked_action: None,
        }
    }
}

impl fmt::Debug for WaitOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WaitOptions")
            .field("timeout", &self.timeout)
            .field("max_poll_interval", &self.max_poll_interval)
            .field("stop_on_blocked", &self.stop_on_blocked)
            .finish()
    }
}

impl WaitOptions {
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    pub fn max_poll_interval(mut self, interval: Duration) -> Self {
        self.max_poll_interval = interval;
        self
    }

    pub fn stop_on_blocked(mut self, stop: bool) -> Self {
        self.stop_on_blocked = stop;
        self
    }

    pub fn on_update<F>(mut self, f: F) -> Self
    where
        F: FnMut(&RunSnapshot) + Send + 'static,
    {
        self.on_update = Some(Box::new(f));
        self
    }

    pub fn on_blocked_action<F>(mut self, f: F) -> Self
    where
        F: FnMut(&ActionInfo) + Send + 'static,
    {
        self.on_blocked_action = Some(Box::new(f));
        self
    }
}

/// Polls `GetRun` with an adaptive schedule (`1s` < 30s, `2s` < 2m, `5s` thereafter,
/// capped by `max_poll_interval`, ±20% jitter) until terminal, blocked (if
/// `stop_on_blocked`), or timeout.
pub(crate) async fn wait_for_run(
    runs: &RunsClient,
    flow_ref: &str,
    run_number: i32,
    mut opts: WaitOptions,
) -> Result<RunSnapshot, Error> {
    let start = Instant::now();
    let deadline = opts.timeout.map(|t| start + t);
    let mut last_signature: Option<(String, Vec<(String, String)>)> = None;
    let mut seen_blocked_actions: HashSet<String> = HashSet::new();

    loop {
        let snap = if let Some(dl) = deadline {
            let Some(remaining) = dl.checked_duration_since(Instant::now()) else {
                return Err(Error::Unavailable(format!(
                    "timed out waiting for run {flow_ref}#{run_number}"
                )));
            };
            if remaining.is_zero() {
                return Err(Error::Unavailable(format!(
                    "timed out waiting for run {flow_ref}#{run_number}"
                )));
            }
            match tokio::time::timeout(remaining, runs.get(flow_ref, run_number)).await {
                Ok(res) => res?,
                Err(_) => {
                    return Err(Error::Unavailable(format!(
                        "timed out waiting for run {flow_ref}#{run_number}"
                    )));
                }
            }
        } else {
            runs.get(flow_ref, run_number).await?
        };

        let sig = snapshot_signature(&snap);
        if last_signature.as_ref() != Some(&sig) {
            if let Some(cb) = opts.on_update.as_mut() {
                cb(&snap);
            }
            last_signature = Some(sig);
        }

        let mut any_action_blocked = false;
        for entry in &snap.graph.entries {
            if let Some(act) = &entry.action
                && act.state == "blocked"
            {
                any_action_blocked = true;
                if seen_blocked_actions.insert(act.id.clone())
                    && let Some(cb) = opts.on_blocked_action.as_mut()
                {
                    cb(act);
                }
            }
        }

        if snap.run.is_terminal {
            return Ok(snap);
        }
        if opts.stop_on_blocked && (snap.run.state == "blocked" || any_action_blocked) {
            return Ok(snap);
        }

        let mut delay = adaptive_poll_delay(start.elapsed(), opts.max_poll_interval);
        if let Some(dl) = deadline {
            let Some(remaining) = dl.checked_duration_since(Instant::now()) else {
                return Err(Error::Unavailable(format!(
                    "timed out waiting for run {flow_ref}#{run_number}"
                )));
            };
            if remaining.is_zero() {
                return Err(Error::Unavailable(format!(
                    "timed out waiting for run {flow_ref}#{run_number}"
                )));
            }
            delay = delay.min(remaining);
        }
        tokio::time::sleep(delay).await;
    }
}

fn snapshot_signature(snap: &RunSnapshot) -> (String, Vec<(String, String)>) {
    let actions = snap
        .graph
        .entries
        .iter()
        .filter_map(|e| e.action.as_ref())
        .map(|a| (a.id.clone(), a.state.clone()))
        .collect();
    (snap.run.state.clone(), actions)
}

fn adaptive_poll_delay(elapsed: Duration, max_interval: Duration) -> Duration {
    let base = if elapsed < Duration::from_secs(30) {
        Duration::from_secs(1)
    } else if elapsed < Duration::from_secs(120) {
        Duration::from_secs(2)
    } else {
        Duration::from_secs(5)
    };
    let base_ms = base.as_millis() as u64;
    let max_ms = max_interval.as_millis() as u64;
    if base_ms == 0 || max_ms == 0 {
        return Duration::ZERO;
    }
    let low = base_ms.saturating_mul(80) / 100;
    let high = (base_ms.saturating_mul(120) / 100).max(low);
    let jittered_ms = fastrand::u64(low..=high).min(max_ms);
    Duration::from_millis(jittered_ms)
}

/// Lazily paginates `RunService/ListRuns` using `page_token` -> `next_page_token`.
pub(crate) fn stream_runs(
    client: RunsClient,
    opts: ListRunsOptions,
) -> Pin<Box<dyn Stream<Item = Result<RunInfo, Error>> + Send + 'static>> {
    struct State {
        client: RunsClient,
        opts: ListRunsOptions,
        buffer: VecDeque<RunInfo>,
        started: bool,
        done: bool,
    }

    let state = State {
        client,
        opts,
        buffer: VecDeque::new(),
        started: false,
        done: false,
    };

    Box::pin(futures::stream::unfold(state, |mut st| async move {
        loop {
            if let Some(item) = st.buffer.pop_front() {
                return Some((Ok(item), st));
            }
            if st.done {
                return None;
            }
            if st.started && st.opts.page_token.is_empty() {
                return None;
            }
            st.started = true;
            match st.client.list(st.opts.clone()).await {
                Ok(page) => {
                    if page.runs.is_empty() {
                        return None;
                    }
                    st.opts.page_token = page.next_page_token;
                    if st.opts.page_token.is_empty() {
                        st.done = true;
                    }
                    st.buffer = page.runs.into();
                    if let Some(item) = st.buffer.pop_front() {
                        return Some((Ok(item), st));
                    }
                }
                Err(err) => {
                    st.done = true;
                    return Some((Err(err), st));
                }
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_poll_delay_never_exceeds_max_interval() {
        for elapsed in [
            Duration::from_secs(0),
            Duration::from_secs(60),
            Duration::from_secs(300),
        ] {
            for max_interval in [
                Duration::from_millis(50),
                Duration::from_secs(1),
                Duration::from_secs(5),
            ] {
                for _ in 0..100 {
                    let delay = adaptive_poll_delay(elapsed, max_interval);
                    assert!(
                        delay <= max_interval,
                        "delay {delay:?} exceeded max_interval {max_interval:?} at elapsed {elapsed:?}"
                    );
                }
            }
        }
    }
}
