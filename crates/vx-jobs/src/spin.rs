//! Bounded busy-waiting.

use std::hint;
use std::time::Instant;

use crate::config::Spin;

/// Polls between two clock reads in [`Spin::Duration`] mode.
const POLLS_PER_CLOCK_READ: u32 = 32;

/// Polls `ready` until it returns `true` or the spin budget is used up. Returns the last result.
pub(crate) fn spin_until(spin: Spin, mut ready: impl FnMut() -> bool) -> bool {
    if ready() {
        return true;
    }
    match spin {
        Spin::None => false,
        Spin::Iterations(n) => {
            for _ in 0..n {
                hint::spin_loop();
                if ready() {
                    return true;
                }
            }
            false
        }
        Spin::Duration(limit) => {
            if limit.is_zero() {
                return false;
            }
            let start = Instant::now();
            loop {
                for _ in 0..POLLS_PER_CLOCK_READ {
                    hint::spin_loop();
                    if ready() {
                        return true;
                    }
                }
                if start.elapsed() >= limit {
                    return ready();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn iterations_mode_polls_exactly_n_plus_one_times() {
        let mut polls = 0u32;
        assert!(!spin_until(Spin::Iterations(10), || {
            polls += 1;
            false
        }));
        assert_eq!(polls, 11);
        let mut polls = 0u32;
        assert!(!spin_until(Spin::None, || {
            polls += 1;
            false
        }));
        assert_eq!(polls, 1);
    }

    #[test]
    fn stops_as_soon_as_ready() {
        let mut polls = 0u32;
        assert!(spin_until(Spin::Iterations(1000), || {
            polls += 1;
            polls == 5
        }));
        assert_eq!(polls, 5);
    }

    #[test]
    fn duration_mode_gives_up_after_the_limit() {
        let start = Instant::now();
        assert!(!spin_until(Spin::Duration(Duration::from_millis(2)), || false));
        assert!(start.elapsed() >= Duration::from_millis(2));
        assert!(!spin_until(Spin::Duration(Duration::ZERO), || false));
    }
}
