//! Backing off from a fight with Explorer.
//!
//! Some corrections (the work area, the taskbar's z-order, snapped window
//! sizes) are things Explorer also sets. When Explorer puts its own value
//! back as fast as we correct it, correcting every tick floods it with work
//! until it stops responding. A `Backoff` counts corrections and, when there
//! are too many in a short time, pauses that correction for a while.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// This many corrections within `WINDOW` count as a fight.
pub const LIMIT: usize = 5;
pub const WINDOW: Duration = Duration::from_secs(10);
/// How long a correction stays paused once a fight is seen.
pub const PAUSE: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
pub struct Backoff {
    recent: VecDeque<Instant>,
    paused_until: Option<Instant>,
}

impl Backoff {
    /// False while paused.
    pub fn allowed(&mut self, now: Instant) -> bool {
        match self.paused_until {
            Some(until) if now < until => false,
            Some(_) => {
                self.paused_until = None;
                true
            }
            None => true,
        }
    }

    /// Notes one correction. True when this one starts a pause.
    pub fn record(&mut self, now: Instant) -> bool {
        while self.recent.front().is_some_and(|&t| now.duration_since(t) >= WINDOW) {
            self.recent.pop_front();
        }
        self.recent.push_back(now);
        if self.recent.len() >= LIMIT {
            self.recent.clear();
            self.paused_until = Some(now + PAUSE);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occasional_corrections_never_pause() {
        let mut b = Backoff::default();
        let start = Instant::now();
        for i in 0..20u64 {
            let now = start + Duration::from_secs(3 * i);
            assert!(b.allowed(now));
            assert!(!b.record(now));
        }
    }

    #[test]
    fn a_fight_pauses_then_resumes() {
        let mut b = Backoff::default();
        let start = Instant::now();
        // One correction every tick, as when Explorer undoes each one at once.
        let mut paused_at = None;
        for i in 0..LIMIT as u64 {
            let now = start + Duration::from_millis(100 * i);
            assert!(b.allowed(now));
            if b.record(now) {
                paused_at = Some(now);
            }
        }
        let paused_at = paused_at.expect("a fight should pause");
        assert!(!b.allowed(paused_at + Duration::from_secs(1)));
        assert!(!b.allowed(paused_at + PAUSE - Duration::from_millis(1)));
        assert!(b.allowed(paused_at + PAUSE));
        // After the pause it counts from zero again.
        assert!(!b.record(paused_at + PAUSE));
    }
}
