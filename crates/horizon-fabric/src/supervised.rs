//! Deterministic crash-restart supervisor pairing [`FabricHost`] with [`CircuitBreaker`].
//!
//! All time checks accept an explicit `now: Instant` so recovery, backoff, cooldown, and
//! half-open probe logic execute deterministically with zero wall-clock sleeps.

use std::time::{Duration, Instant};

use crate::circuit_breaker::{
    CircuitBreaker, CircuitBreakerConfig, CircuitState, RefuseReason, RestartDecision,
};
use crate::host::FabricHost;

/// Minimal sidecar instance interface managed by [`SupervisedHost`].
pub trait HostRunner: Send {
    /// Lightweight liveness probe.
    fn ping(&self, seq: u64) -> Result<(), String>;
    /// Gracefully stop this instance.
    fn shutdown(&mut self, reason: &str) -> Result<(), String>;
}

impl HostRunner for FabricHost {
    fn ping(&self, seq: u64) -> Result<(), String> {
        FabricHost::ping(self, seq)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn shutdown(&mut self, reason: &str) -> Result<(), String> {
        FabricHost::shutdown(self, reason)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// Point-in-time health snapshot reported by [`SupervisedHost::health`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthSnapshot {
    pub state: CircuitState,
    pub running: bool,
    pub restart_count: u64,
    pub crashes_in_window: usize,
    pub intentionally_stopped: bool,
    pub last_error: Option<String>,
    pub uptime: Option<Duration>,
}

/// Outcome returned by [`SupervisedHost::start`] and [`SupervisedHost::poll_restart`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupervisionOutcome {
    /// Sidecar instance started (or restarted) successfully.
    Started { is_restart: bool },
    /// A sidecar instance is already active.
    AlreadyRunning,
    /// Intentional [`SupervisedHost::stop`] is in effect; automatic restart is suppressed.
    StoppedByRequest,
    /// Backoff window after a crash has not yet elapsed.
    BackoffPending { delay: Duration, attempt: usize },
    /// Crash budget exceeded (or half-open probe failed); circuit tripped open.
    TrippedOpen {
        cooldown_remaining: Duration,
        crashes_in_window: usize,
    },
    /// Restart refused by the circuit breaker without altering crash history.
    Refused { reason: RefuseReason },
}

/// Supervises a sidecar host lifecycle using [`CircuitBreaker`] backoff and cooldown rules.
pub struct SupervisedHost<R: HostRunner, F>
where
    F: FnMut() -> Result<R, String>,
{
    breaker: CircuitBreaker,
    launcher: F,
    active: Option<R>,
    started_at: Option<Instant>,
    next_restart_at: Option<(Instant, usize)>,
    has_started_once: bool,
    intentionally_stopped: bool,
    restart_count: u64,
    next_ping_seq: u64,
    last_error: Option<String>,
}

impl<R: HostRunner, F> SupervisedHost<R, F>
where
    F: FnMut() -> Result<R, String>,
{
    /// Construct a new supervisor in the idle, closed state.
    pub fn new(config: CircuitBreakerConfig, launcher: F) -> Result<Self, &'static str> {
        Ok(Self {
            breaker: CircuitBreaker::new(config)?,
            launcher,
            active: None,
            started_at: None,
            next_restart_at: None,
            has_started_once: false,
            intentionally_stopped: false,
            restart_count: 0,
            next_ping_seq: 1,
            last_error: None,
        })
    }

    /// Borrow the active runner instance, if running.
    pub fn active(&self) -> Option<&R> {
        self.active.as_ref()
    }

    /// Mutably borrow the active runner instance, if running.
    pub fn active_mut(&mut self) -> Option<&mut R> {
        self.active.as_mut()
    }

    /// Start the sidecar explicitly (clears a prior intentional [`Self::stop`]).
    ///
    /// Does not mark the breaker healthy until [`Self::ping_check`] or [`Self::confirm_healthy`]
    /// succeeds, so a crash-looping host that exits immediately after launch cannot bypass the
    /// sliding crash budget.
    pub fn start(&mut self, now: Instant) -> SupervisionOutcome {
        if self.active.is_some() {
            return SupervisionOutcome::AlreadyRunning;
        }
        self.intentionally_stopped = false;
        self.try_launch(now)
    }

    /// Attempt an automatic restart at `now` if crashed and not intentionally stopped.
    pub fn poll_restart(&mut self, now: Instant) -> SupervisionOutcome {
        if self.active.is_some() {
            return SupervisionOutcome::AlreadyRunning;
        }
        if self.intentionally_stopped {
            return SupervisionOutcome::StoppedByRequest;
        }
        if let Some((ready_at, attempt)) = self.next_restart_at {
            if now < ready_at {
                return SupervisionOutcome::BackoffPending {
                    delay: ready_at.duration_since(now),
                    attempt,
                };
            }
            self.next_restart_at = None;
        }
        self.try_launch(now)
    }

    /// Run a liveness ping against the active runner.
    ///
    /// On success, clears prior crash history and closes any half-open probe.
    /// On failure, drops the crashed instance and records the crash against the circuit breaker.
    pub fn ping_check(&mut self, now: Instant) -> Result<(), RestartDecision> {
        let Some(runner) = self.active.as_ref() else {
            return Err(self.breaker.record_crash(now));
        };
        let seq = self.next_ping_seq;
        self.next_ping_seq = self.next_ping_seq.wrapping_add(1);

        match runner.ping(seq) {
            Ok(()) => {
                self.confirm_healthy();
                Ok(())
            }
            Err(err) => Err(self.record_crash(now, err)),
        }
    }

    /// Mark the active runner healthy after external verification (e.g. steady-state tick).
    pub fn confirm_healthy(&mut self) {
        self.breaker.record_healthy();
        self.last_error = None;
        self.next_restart_at = None;
    }

    /// Record an unexpected crash (or detected disconnect), tear down the active handle, and
    /// return the circuit breaker's resulting [`RestartDecision`].
    pub fn record_crash(&mut self, now: Instant, error: impl Into<String>) -> RestartDecision {
        let msg = error.into();
        if let Some(mut runner) = self.active.take() {
            let _ = runner.shutdown("crash_cleanup");
        }
        self.started_at = None;
        self.last_error = Some(msg);
        let decision = self.breaker.record_crash(now);
        match decision {
            RestartDecision::AllowRestart { delay, attempt } => {
                self.next_restart_at = Some((now + delay, attempt));
            }
            RestartDecision::TripOpen { .. } | RestartDecision::Refuse { .. } => {
                self.next_restart_at = None;
            }
        }
        decision
    }

    /// Intentionally stop the sidecar. Never trips the circuit breaker and suppresses automatic
    /// restarts until an explicit [`Self::start`] call.
    pub fn stop(&mut self, reason: &str) -> Result<(), String> {
        self.intentionally_stopped = true;
        self.next_restart_at = None;
        self.started_at = None;
        let result = if let Some(mut runner) = self.active.take() {
            runner.shutdown(reason)
        } else {
            Ok(())
        };
        self.breaker.record_clean_shutdown();
        result
    }

    /// Capture a point-in-time health snapshot at `now`.
    pub fn health(&mut self, now: Instant) -> HealthSnapshot {
        HealthSnapshot {
            state: self.breaker.state(),
            running: self.active.is_some(),
            restart_count: self.restart_count,
            crashes_in_window: self.breaker.crashes_in_window(now),
            intentionally_stopped: self.intentionally_stopped,
            last_error: self.last_error.clone(),
            uptime: self.started_at.map(|t| now.saturating_duration_since(t)),
        }
    }

    fn try_launch(&mut self, now: Instant) -> SupervisionOutcome {
        match self.breaker.can_start(now) {
            RestartDecision::AllowRestart { .. } => {}
            RestartDecision::TripOpen {
                cooldown_remaining,
                crashes_in_window,
            } => {
                return SupervisionOutcome::TrippedOpen {
                    cooldown_remaining,
                    crashes_in_window,
                };
            }
            RestartDecision::Refuse { reason } => {
                return SupervisionOutcome::Refused { reason };
            }
        }

        match (self.launcher)() {
            Ok(runner) => {
                let is_restart = self.has_started_once;
                self.has_started_once = true;
                if is_restart {
                    self.restart_count += 1;
                }
                self.active = Some(runner);
                self.started_at = Some(now);
                SupervisionOutcome::Started { is_restart }
            }
            Err(err) => {
                self.last_error = Some(err);
                match self.breaker.record_crash(now) {
                    RestartDecision::AllowRestart { delay, attempt } => {
                        self.next_restart_at = Some((now + delay, attempt));
                        SupervisionOutcome::BackoffPending { delay, attempt }
                    }
                    RestartDecision::TripOpen {
                        cooldown_remaining,
                        crashes_in_window,
                    } => {
                        self.next_restart_at = None;
                        SupervisionOutcome::TrippedOpen {
                            cooldown_remaining,
                            crashes_in_window,
                        }
                    }
                    RestartDecision::Refuse { reason } => SupervisionOutcome::Refused { reason },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    struct MockRunner {
        ping_ok: Arc<Mutex<bool>>,
        shutdowns: Arc<Mutex<Vec<String>>>,
    }

    impl HostRunner for MockRunner {
        fn ping(&self, _seq: u64) -> Result<(), String> {
            if *self.ping_ok.lock().unwrap() {
                Ok(())
            } else {
                Err("connection reset".to_owned())
            }
        }

        fn shutdown(&mut self, reason: &str) -> Result<(), String> {
            self.shutdowns.lock().unwrap().push(reason.to_owned());
            Ok(())
        }
    }

    fn cfg() -> CircuitBreakerConfig {
        CircuitBreakerConfig {
            max_crashes_in_window: 3,
            crash_window: Duration::from_secs(60),
            base_backoff: Duration::from_secs(2),
            max_backoff: Duration::from_secs(10),
            open_cooldown: Duration::from_secs(30),
            max_half_open_probes: 1,
        }
    }

    #[test]
    fn single_transient_crash_recovers_after_backoff() {
        let t0 = Instant::now();
        let ping_ok = Arc::new(Mutex::new(false));
        let shutdowns = Arc::new(Mutex::new(Vec::new()));

        let ping_clone = Arc::clone(&ping_ok);
        let shut_clone = Arc::clone(&shutdowns);
        let mut sup = SupervisedHost::new(cfg(), move || {
            Ok(MockRunner {
                ping_ok: Arc::clone(&ping_clone),
                shutdowns: Arc::clone(&shut_clone),
            })
        })
        .unwrap();

        assert_eq!(
            sup.start(t0),
            SupervisionOutcome::Started { is_restart: false }
        );
        assert_eq!(sup.start(t0), SupervisionOutcome::AlreadyRunning);

        // First ping fails -> backoff 2s.
        assert_eq!(
            sup.ping_check(t0 + Duration::from_secs(1)),
            Err(RestartDecision::AllowRestart {
                delay: Duration::from_secs(2),
                attempt: 1,
            })
        );
        assert!(!sup.health(t0 + Duration::from_secs(1)).running);

        // Too early -> BackoffPending.
        assert_eq!(
            sup.poll_restart(t0 + Duration::from_secs(2)),
            SupervisionOutcome::BackoffPending {
                delay: Duration::from_secs(1),
                attempt: 1,
            }
        );

        // Backoff elapsed -> restarts cleanly, ping succeeds, breaker resets.
        *ping_ok.lock().unwrap() = true;
        assert_eq!(
            sup.poll_restart(t0 + Duration::from_secs(3)),
            SupervisionOutcome::Started { is_restart: true }
        );
        assert!(sup.ping_check(t0 + Duration::from_secs(4)).is_ok());

        let health = sup.health(t0 + Duration::from_secs(10));
        assert!(health.running);
        assert_eq!(health.restart_count, 1);
        assert_eq!(health.crashes_in_window, 0);
        assert_eq!(health.last_error, None);
        assert_eq!(health.uptime, Some(Duration::from_secs(7)));
        assert_eq!(health.state, CircuitState::Closed);
    }

    #[test]
    fn crash_loop_trips_open_half_open_fail_reopens_then_recovers() {
        let t0 = Instant::now();
        let outcomes = Arc::new(Mutex::new(VecDeque::from([
            Err("boot crash 1".to_owned()),
            Err("boot crash 2".to_owned()),
            Err("boot crash 3".to_owned()),
            Err("probe fail".to_owned()),
            Ok(true),
        ])));
        let shutdowns = Arc::new(Mutex::new(Vec::new()));

        let out_clone = Arc::clone(&outcomes);
        let shut_clone = Arc::clone(&shutdowns);
        let mut sup = SupervisedHost::new(cfg(), move || {
            match out_clone.lock().unwrap().pop_front().unwrap() {
                Ok(healthy) => Ok(MockRunner {
                    ping_ok: Arc::new(Mutex::new(healthy)),
                    shutdowns: Arc::clone(&shut_clone),
                }),
                Err(e) => Err(e),
            }
        })
        .unwrap();

        // Crash 1 -> 2s backoff.
        assert_eq!(
            sup.start(t0),
            SupervisionOutcome::BackoffPending {
                delay: Duration::from_secs(2),
                attempt: 1,
            }
        );
        // Crash 2 -> 4s backoff.
        assert_eq!(
            sup.poll_restart(t0 + Duration::from_secs(2)),
            SupervisionOutcome::BackoffPending {
                delay: Duration::from_secs(4),
                attempt: 2,
            }
        );
        // Crash 3 -> TrippedOpen for 30s.
        assert_eq!(
            sup.poll_restart(t0 + Duration::from_secs(6)),
            SupervisionOutcome::TrippedOpen {
                cooldown_remaining: Duration::from_secs(30),
                crashes_in_window: 3,
            }
        );

        // Refused during cooldown.
        assert_eq!(
            sup.poll_restart(t0 + Duration::from_secs(20)),
            SupervisionOutcome::Refused {
                reason: RefuseReason::OpenCooldown {
                    remaining: Duration::from_secs(16),
                },
            }
        );

        // Cooldown expires -> half-open probe fails -> re-opens for another 30s.
        assert_eq!(
            sup.poll_restart(t0 + Duration::from_secs(36)),
            SupervisionOutcome::TrippedOpen {
                cooldown_remaining: Duration::from_secs(30),
                crashes_in_window: 4,
            }
        );
        assert!(matches!(
            sup.health(t0 + Duration::from_secs(37)).state,
            CircuitState::Open { .. }
        ));

        // Second cooldown expires -> probe succeeds -> healthy ping closes circuit.
        assert_eq!(
            sup.poll_restart(t0 + Duration::from_secs(66)),
            SupervisionOutcome::Started { is_restart: false }
        );
        assert_eq!(
            sup.health(t0 + Duration::from_secs(66)).state,
            CircuitState::HalfOpen
        );
        assert!(sup.ping_check(t0 + Duration::from_secs(67)).is_ok());
        assert_eq!(
            sup.health(t0 + Duration::from_secs(67)).state,
            CircuitState::Closed
        );
    }

    #[test]
    fn clean_stop_never_restarts_and_clears_breaker_history() {
        let t0 = Instant::now();
        let shutdowns = Arc::new(Mutex::new(Vec::new()));
        let shut_clone = Arc::clone(&shutdowns);

        let mut sup = SupervisedHost::new(cfg(), move || {
            Ok(MockRunner {
                ping_ok: Arc::new(Mutex::new(true)),
                shutdowns: Arc::clone(&shut_clone),
            })
        })
        .unwrap();

        assert_eq!(
            sup.start(t0),
            SupervisionOutcome::Started { is_restart: false }
        );
        // Simulate one prior crash before intentional stop.
        let _ = sup.record_crash(t0 + Duration::from_secs(1), "blip");
        assert_eq!(sup.health(t0 + Duration::from_secs(1)).crashes_in_window, 1);

        sup.stop("server stopping").expect("clean stop");
        assert_eq!(
            sup.poll_restart(t0 + Duration::from_secs(10)),
            SupervisionOutcome::StoppedByRequest
        );
        let h = sup.health(t0 + Duration::from_secs(10));
        assert!(h.intentionally_stopped);
        assert!(!h.running);
        assert_eq!(h.crashes_in_window, 0);
        assert_eq!(h.state, CircuitState::Closed);

        // Explicit start works immediately with zero backoff.
        assert_eq!(
            sup.start(t0 + Duration::from_secs(11)),
            SupervisionOutcome::Started { is_restart: true }
        );
    }
}
