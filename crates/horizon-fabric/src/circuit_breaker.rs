//! Deterministic restart circuit breaker and capped exponential backoff for sidecar JVM crashes.
//!
//! All time inputs are injected explicitly as [`Instant`] values so callers and tests never depend
//! on wall-clock sleeps.

use std::collections::VecDeque;
use std::fmt;
use std::time::{Duration, Instant};

/// Configuration governing sidecar restart budgets, backoff, and cooldown periods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CircuitBreakerConfig {
    /// Maximum crashes tolerated within `crash_window` before tripping open.
    pub max_crashes_in_window: usize,
    /// Sliding window length used to count recent crashes.
    pub crash_window: Duration,
    /// Backoff delay after the first crash (`attempt = 1`).
    pub base_backoff: Duration,
    /// Upper bound on exponential backoff delay.
    pub max_backoff: Duration,
    /// Cooldown duration while open before a half-open probe is permitted.
    pub open_cooldown: Duration,
    /// Maximum concurrent restart probes allowed while in [`CircuitState::HalfOpen`].
    pub max_half_open_probes: usize,
}

impl Default for CircuitBreakerConfig {
    fn default() -> Self {
        Self {
            max_crashes_in_window: 3,
            crash_window: Duration::from_secs(60),
            base_backoff: Duration::from_secs(1),
            max_backoff: Duration::from_secs(30),
            open_cooldown: Duration::from_secs(60),
            max_half_open_probes: 1,
        }
    }
}

impl CircuitBreakerConfig {
    /// Validate configuration invariants.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.max_crashes_in_window == 0 {
            return Err("max_crashes_in_window must be >= 1");
        }
        if self.crash_window.is_zero() {
            return Err("crash_window must be non-zero");
        }
        if self.base_backoff.is_zero() {
            return Err("base_backoff must be non-zero");
        }
        if self.max_backoff < self.base_backoff {
            return Err("max_backoff must be >= base_backoff");
        }
        if self.open_cooldown.is_zero() {
            return Err("open_cooldown must be non-zero");
        }
        if self.max_half_open_probes == 0 {
            return Err("max_half_open_probes must be >= 1");
        }
        Ok(())
    }
}

/// Current state of a [`CircuitBreaker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    /// Normal operation; restarts are permitted up to the sliding crash-window budget.
    Closed,
    /// Crash budget exceeded; restarts are refused until `cooldown` elapses after `opened_at`.
    Open {
        opened_at: Instant,
        cooldown: Duration,
    },
    /// Cooldown elapsed; a bounded number of probe restarts are permitted to verify recovery.
    HalfOpen,
}

/// Reason a restart attempt was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefuseReason {
    /// Circuit is open and cooldown has not yet elapsed.
    OpenCooldown { remaining: Duration },
    /// Maximum concurrent half-open probe restarts are already in flight.
    HalfOpenProbeInFlight,
}

impl fmt::Display for RefuseReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OpenCooldown { remaining } => {
                write!(f, "circuit breaker open; retry allowed after {remaining:?}")
            }
            Self::HalfOpenProbeInFlight => {
                f.write_str("circuit breaker half-open; probe restart already in flight")
            }
        }
    }
}

/// Decision returned by [`CircuitBreaker::can_start`] or [`CircuitBreaker::record_crash`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartDecision {
    /// Restart is permitted after waiting `delay`.
    AllowRestart { delay: Duration, attempt: usize },
    /// Crash budget was exceeded (or a half-open probe failed); circuit tripped open.
    TripOpen {
        cooldown_remaining: Duration,
        crashes_in_window: usize,
    },
    /// Start attempt is refused without modifying the crash budget.
    Refuse { reason: RefuseReason },
}

/// Sliding-window circuit breaker with capped exponential backoff for sidecar JVM restarts.
#[derive(Debug, Clone)]
pub struct CircuitBreaker {
    config: CircuitBreakerConfig,
    state: CircuitState,
    crashes: VecDeque<Instant>,
    half_open_in_flight: usize,
}

impl CircuitBreaker {
    /// Create a new closed circuit breaker with the given configuration.
    pub fn new(config: CircuitBreakerConfig) -> Result<Self, &'static str> {
        config.validate()?;
        Ok(Self {
            config,
            state: CircuitState::Closed,
            crashes: VecDeque::with_capacity(config.max_crashes_in_window),
            half_open_in_flight: 0,
        })
    }

    /// Return the active configuration.
    pub fn config(&self) -> &CircuitBreakerConfig {
        &self.config
    }

    /// Return the current circuit state without mutating it.
    pub fn state(&self) -> CircuitState {
        self.state
    }

    /// Prune expired crashes and return the count still inside `crash_window` at `now`.
    pub fn crashes_in_window(&mut self, now: Instant) -> usize {
        self.prune(now);
        self.crashes.len()
    }

    /// Evaluate whether starting (or restarting) the sidecar is permitted at `now`.
    ///
    /// Transitions [`CircuitState::Open`] to [`CircuitState::HalfOpen`] once the cooldown elapses.
    pub fn can_start(&mut self, now: Instant) -> RestartDecision {
        self.prune(now);
        match self.state {
            CircuitState::Closed => RestartDecision::AllowRestart {
                delay: Duration::ZERO,
                attempt: self.crashes.len(),
            },
            CircuitState::Open {
                opened_at,
                cooldown,
            } => {
                let elapsed = now.saturating_duration_since(opened_at);
                if elapsed >= cooldown {
                    self.state = CircuitState::HalfOpen;
                    self.half_open_in_flight = 1;
                    RestartDecision::AllowRestart {
                        delay: Duration::ZERO,
                        attempt: 1,
                    }
                } else {
                    RestartDecision::Refuse {
                        reason: RefuseReason::OpenCooldown {
                            remaining: cooldown - elapsed,
                        },
                    }
                }
            }
            CircuitState::HalfOpen => {
                if self.half_open_in_flight < self.config.max_half_open_probes {
                    self.half_open_in_flight += 1;
                    RestartDecision::AllowRestart {
                        delay: Duration::ZERO,
                        attempt: self.half_open_in_flight,
                    }
                } else {
                    RestartDecision::Refuse {
                        reason: RefuseReason::HalfOpenProbeInFlight,
                    }
                }
            }
        }
    }

    /// Record an unexpected sidecar crash at `now` and return the resulting restart decision.
    pub fn record_crash(&mut self, now: Instant) -> RestartDecision {
        self.prune(now);
        self.crashes.push_back(now);

        match self.state {
            CircuitState::HalfOpen => {
                self.half_open_in_flight = 0;
                self.state = CircuitState::Open {
                    opened_at: now,
                    cooldown: self.config.open_cooldown,
                };
                RestartDecision::TripOpen {
                    cooldown_remaining: self.config.open_cooldown,
                    crashes_in_window: self.crashes.len(),
                }
            }
            CircuitState::Open { .. } => {
                self.state = CircuitState::Open {
                    opened_at: now,
                    cooldown: self.config.open_cooldown,
                };
                RestartDecision::TripOpen {
                    cooldown_remaining: self.config.open_cooldown,
                    crashes_in_window: self.crashes.len(),
                }
            }
            CircuitState::Closed => {
                let count = self.crashes.len();
                if count >= self.config.max_crashes_in_window {
                    self.state = CircuitState::Open {
                        opened_at: now,
                        cooldown: self.config.open_cooldown,
                    };
                    RestartDecision::TripOpen {
                        cooldown_remaining: self.config.open_cooldown,
                        crashes_in_window: count,
                    }
                } else {
                    let delay =
                        compute_backoff(self.config.base_backoff, self.config.max_backoff, count);
                    RestartDecision::AllowRestart {
                        delay,
                        attempt: count,
                    }
                }
            }
        }
    }

    /// Mark the sidecar healthy (e.g. after a successful boot/ping), closing any half-open probe
    /// and clearing prior crash history.
    pub fn record_healthy(&mut self) {
        self.reset();
    }

    /// Record an intentional graceful shutdown (e.g. `/stop`). Never trips the breaker and
    /// clears prior crash history so subsequent starts have zero backoff.
    pub fn record_clean_shutdown(&mut self) {
        self.reset();
    }

    /// Reset to [`CircuitState::Closed`] with empty crash history.
    pub fn reset(&mut self) {
        self.state = CircuitState::Closed;
        self.crashes.clear();
        self.half_open_in_flight = 0;
    }

    fn prune(&mut self, now: Instant) {
        while let Some(&front) = self.crashes.front() {
            if now.saturating_duration_since(front) >= self.config.crash_window {
                self.crashes.pop_front();
            } else {
                break;
            }
        }
    }
}

fn compute_backoff(base: Duration, max: Duration, attempt: usize) -> Duration {
    let shift = attempt.saturating_sub(1).min(31) as u32;
    let multiplier = 1u32 << shift;
    base.saturating_mul(multiplier).min(max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> CircuitBreakerConfig {
        CircuitBreakerConfig {
            max_crashes_in_window: 3,
            crash_window: Duration::from_secs(60),
            base_backoff: Duration::from_secs(2),
            max_backoff: Duration::from_secs(5),
            open_cooldown: Duration::from_secs(30),
            max_half_open_probes: 1,
        }
    }

    #[test]
    fn config_validation_rejects_invalid_bounds() {
        assert!(CircuitBreaker::new(test_config()).is_ok());

        let mut bad = test_config();
        bad.max_crashes_in_window = 0;
        assert!(CircuitBreaker::new(bad).is_err());

        let mut bad = test_config();
        bad.max_backoff = Duration::from_secs(1);
        assert!(CircuitBreaker::new(bad).is_err());

        let mut bad = test_config();
        bad.crash_window = Duration::ZERO;
        assert!(CircuitBreaker::new(bad).is_err());

        let mut bad = test_config();
        bad.open_cooldown = Duration::ZERO;
        assert!(CircuitBreaker::new(bad).is_err());

        let mut bad = test_config();
        bad.max_half_open_probes = 0;
        assert!(CircuitBreaker::new(bad).is_err());
    }

    #[test]
    fn backoff_caps_trips_open_cooldown_and_half_open_recovery() {
        let t0 = Instant::now();
        let mut cb = CircuitBreaker::new(test_config()).unwrap();

        assert_eq!(cb.state(), CircuitState::Closed);
        assert_eq!(
            cb.can_start(t0),
            RestartDecision::AllowRestart {
                delay: Duration::ZERO,
                attempt: 0,
            }
        );

        // Crash 1: backoff = 2s.
        assert_eq!(
            cb.record_crash(t0 + Duration::from_secs(1)),
            RestartDecision::AllowRestart {
                delay: Duration::from_secs(2),
                attempt: 1,
            }
        );
        // Crash 2: exponential 4s (under 5s cap).
        assert_eq!(
            cb.record_crash(t0 + Duration::from_secs(5)),
            RestartDecision::AllowRestart {
                delay: Duration::from_secs(4),
                attempt: 2,
            }
        );
        // Crash 3: hits budget -> TripOpen for 30s.
        assert_eq!(
            cb.record_crash(t0 + Duration::from_secs(10)),
            RestartDecision::TripOpen {
                cooldown_remaining: Duration::from_secs(30),
                crashes_in_window: 3,
            }
        );

        // Refused during cooldown.
        assert_eq!(
            cb.can_start(t0 + Duration::from_secs(25)),
            RestartDecision::Refuse {
                reason: RefuseReason::OpenCooldown {
                    remaining: Duration::from_secs(15),
                },
            }
        );

        // After cooldown elapses -> transitions to HalfOpen and permits one probe.
        assert_eq!(
            cb.can_start(t0 + Duration::from_secs(40)),
            RestartDecision::AllowRestart {
                delay: Duration::ZERO,
                attempt: 1,
            }
        );
        assert_eq!(cb.state(), CircuitState::HalfOpen);

        // Second concurrent probe refused while first is in flight.
        assert_eq!(
            cb.can_start(t0 + Duration::from_secs(41)),
            RestartDecision::Refuse {
                reason: RefuseReason::HalfOpenProbeInFlight,
            }
        );

        // Failed probe immediately re-opens circuit.
        assert_eq!(
            cb.record_crash(t0 + Duration::from_secs(42)),
            RestartDecision::TripOpen {
                cooldown_remaining: Duration::from_secs(30),
                crashes_in_window: 4,
            }
        );
        assert!(matches!(cb.state(), CircuitState::Open { .. }));

        // Cooldown elapses again -> probe succeeds -> Closed with cleared crash window.
        assert_eq!(
            cb.can_start(t0 + Duration::from_secs(72)),
            RestartDecision::AllowRestart {
                delay: Duration::ZERO,
                attempt: 1,
            }
        );
        cb.record_healthy();
        assert_eq!(cb.state(), CircuitState::Closed);
        assert_eq!(cb.crashes_in_window(t0 + Duration::from_secs(73)), 0);
    }

    #[test]
    fn sliding_window_expires_old_crashes_and_caps_backoff() {
        let t0 = Instant::now();
        let cfg = CircuitBreakerConfig {
            max_crashes_in_window: 5,
            crash_window: Duration::from_secs(60),
            base_backoff: Duration::from_secs(2),
            max_backoff: Duration::from_secs(5),
            open_cooldown: Duration::from_secs(30),
            max_half_open_probes: 1,
        };
        let mut cb = CircuitBreaker::new(cfg).unwrap();

        assert_eq!(
            cb.record_crash(t0),
            RestartDecision::AllowRestart {
                delay: Duration::from_secs(2),
                attempt: 1,
            }
        );
        assert_eq!(
            cb.record_crash(t0 + Duration::from_secs(5)),
            RestartDecision::AllowRestart {
                delay: Duration::from_secs(4),
                attempt: 2,
            }
        );
        // Attempt 3 would be 8s, capped at 5s.
        assert_eq!(
            cb.record_crash(t0 + Duration::from_secs(10)),
            RestartDecision::AllowRestart {
                delay: Duration::from_secs(5),
                attempt: 3,
            }
        );

        // After 61s from t0, the first crash expired; only 2 remain.
        assert_eq!(cb.crashes_in_window(t0 + Duration::from_secs(61)), 2);
    }

    #[test]
    fn clean_shutdown_never_trips_and_clears_history() {
        let t0 = Instant::now();
        let mut cb = CircuitBreaker::new(test_config()).unwrap();

        for i in 0..10u64 {
            assert_eq!(
                cb.record_crash(t0 + Duration::from_secs(i)),
                RestartDecision::AllowRestart {
                    delay: Duration::from_secs(2),
                    attempt: 1,
                }
            );
            cb.record_clean_shutdown();
            assert_eq!(cb.state(), CircuitState::Closed);
            assert_eq!(cb.crashes_in_window(t0 + Duration::from_secs(i)), 0);
        }
    }

    #[test]
    fn compute_backoff_never_overflows_large_attempt() {
        let d = compute_backoff(Duration::from_secs(1), Duration::from_secs(30), usize::MAX);
        assert_eq!(d, Duration::from_secs(30));
    }
}
