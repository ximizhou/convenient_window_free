use std::time::{Duration, Instant};

const MIN_VIEW: Duration = Duration::from_millis(500);
// Edge hide can poll as slowly as 250 ms. Longer gaps cannot prove continuity.
const MAX_SAMPLE_GAP: Duration = Duration::from_millis(350);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ViewUpdate {
    pub views: u64,
    pub duration: Duration,
}

#[derive(Default)]
pub(crate) struct ViewSession {
    last_observed: Option<Instant>,
    dwell: Duration,
    counted: bool,
}

impl ViewSession {
    pub fn observe(&mut self, now: Instant, visible: bool, explicit: bool) -> ViewUpdate {
        if !visible {
            self.last_observed = None;
            self.dwell = Duration::ZERO;
            return ViewUpdate::default();
        }
        let elapsed = self.last_observed.replace(now).and_then(|last| {
            now.checked_duration_since(last)
                .filter(|elapsed| *elapsed <= MAX_SAMPLE_GAP)
        });
        if elapsed.is_none() {
            self.dwell = Duration::ZERO;
        }
        let elapsed = elapsed.unwrap_or_default();
        if self.counted {
            return ViewUpdate {
                views: 0,
                duration: elapsed,
            };
        }

        self.dwell += elapsed;
        if explicit || self.dwell >= MIN_VIEW {
            self.counted = true;
            ViewUpdate {
                views: 1,
                duration: self.dwell,
            }
        } else {
            ViewUpdate::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_requires_half_a_second_of_continuous_visibility() {
        let start = Instant::now();
        let mut view = ViewSession::default();
        let sample = |view: &mut ViewSession, ms, visible| {
            view.observe(start + Duration::from_millis(ms), visible, false)
        };
        assert_eq!(sample(&mut view, 0, true), ViewUpdate::default());
        assert_eq!(sample(&mut view, 249, true), ViewUpdate::default());
        assert_eq!(sample(&mut view, 250, false), ViewUpdate::default());
        for ms in [300, 499, 750, 799] {
            assert_eq!(sample(&mut view, ms, true), ViewUpdate::default());
        }
        assert_eq!(
            sample(&mut view, 800, true),
            ViewUpdate {
                views: 1,
                duration: MIN_VIEW,
            }
        );
        assert_eq!(sample(&mut view, 800, true), ViewUpdate::default());
        assert_eq!(sample(&mut view, 810, false), ViewUpdate::default());
        assert_eq!(sample(&mut view, 900, true), ViewUpdate::default());
        assert_eq!(sample(&mut view, 10_000, true), ViewUpdate::default());
        assert_eq!(
            sample(&mut view, 10_025, true),
            ViewUpdate {
                views: 0,
                duration: Duration::from_millis(25),
            }
        );
    }

    #[test]
    fn explicit_action_counts_once_per_visible_expansion() {
        let now = Instant::now();
        let mut view = ViewSession::default();
        assert_eq!(view.observe(now, false, true), ViewUpdate::default());
        assert_eq!(view.observe(now, true, true).views, 1);
        assert_eq!(view.observe(now, true, true), ViewUpdate::default());
        assert_eq!(ViewSession::default().observe(now, true, true).views, 1);
    }
}
