//! Per-platform spacing of requests, plus a stop switch.

use std::time::Duration;

use handlescout_domain::errors::ProviderError;
use tokio::{sync::Mutex, time::Instant};

#[derive(Default)]
pub(crate) struct Pacer {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    next: Option<Instant>,
    /// Set when further requests would be pointless or harmful.
    blocked: Option<(ProviderError, Option<Instant>)>,
}

impl Pacer {
    /// Waits for this platform's turn. Fails if the platform is blocked.
    pub async fn wait(&self, delay: Duration) -> Result<(), ProviderError> {
        // The lock is held while sleeping so callers queue one at a time.
        let mut state = self.state.lock().await;
        if let Some((error, until)) = &state.blocked {
            if until.is_none_or(|t| Instant::now() < t) {
                return Err(error.clone());
            }
            state.blocked = None;
        }
        if let Some(next) = state.next {
            tokio::time::sleep_until(next).await;
        }
        state.next = Some(Instant::now() + delay);
        Ok(())
    }

    pub async fn defer(&self, pause: Duration) {
        let mut state = self.state.lock().await;
        let until = Instant::now() + pause;
        state.next = Some(state.next.map_or(until, |n| n.max(until)));
    }

    /// `pause` of `None` blocks for the lifetime of the engine.
    pub async fn block(&self, error: ProviderError, pause: Option<Duration>) {
        self.state.lock().await.blocked = Some((error, pause.map(|p| Instant::now() + p)));
    }
}
