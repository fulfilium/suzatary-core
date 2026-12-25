//! Hourly, every standing card a record has settled closes ([`done_elsewhere::RULES`]). A
//! `Silent` server sweeps nothing.

use std::time::Duration;

use suzatary_cards::secretary::done_elsewhere::{self, Records};

use super::State;
use super::noticing::Noticing;

const EVERY: Duration = Duration::from_hours(1);

pub(crate) async fn sweeping(state: State) {
    let mut every = tokio::time::interval(EVERY);
    loop {
        every.tick().await;
        once(&state).await;
    }
}

/// A failure is a log line; the next tick goes on.
async fn once(state: &State) {
    match state.filing {
        Noticing::Files => {}
        Noticing::Silent => return,
    }
    let (caps, zone) = (state.first.caps, state.deployment.zone);
    let accounts = state.live().accounts;
    let swept = tokio::task::spawn_blocking(move || {
        let sends_as = accounts.sendable();
        let records = Records {
            mail: caps.secretary.mail,
            sends_as: &sends_as,
            calendar: caps.secretary.calendar,
            repositories: caps.secretary.repositories,
            zone,
        };
        done_elsewhere::settle(
            caps.secretary.inbox,
            &done_elsewhere::RULES,
            &records,
            caps.secretary.clock.now(),
        )
    })
    .await;
    match swept {
        Ok(Ok(swept)) => {
            for why in &swept.unread {
                tracing::warn!("settled cards: a card was not checked: {why}");
            }
            if !swept.closed.is_empty() {
                tracing::info!(closed = swept.closed.len(), "settled cards: closed");
                state.heard(&suzatary_base::conversation_id::DEFAULT);
                state.notice();
            }
        }
        Ok(Err(failed)) => tracing::warn!("settled cards: {}", failed.message()),
        Err(panicked) => tracing::warn!("settled cards: {panicked}"),
    }
}
