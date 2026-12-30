//! Extension point for an external mod-runtime sidecar and its configuration-phase handshake
//! (`docs/layers.md`).
//!
//! `horizon-hooks` sits in the `engine` layer and names no platform or mod-loader crate. Higher
//! layers (`platform`) register an [`ExternalSidecar`] before the game starts; when none is
//! registered, every dispatch helper below is a fast no-op.

use std::path::Path;

use crate::TooLate;
use crate::registry::Registry;

/// Action emitted by a [`ConfigHandshakeSession`] for the connection layer to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigHandshakeAction {
    /// Send a configuration-phase custom payload packet.
    SendPayload { channel: String, data: Vec<u8> },
    /// Send a configuration-phase ping probe packet.
    SendPing(i32),
    /// Reject and disconnect the client with a human-readable reason.
    Reject(String),
}

/// Per-connection configuration-phase handshake session driven by the network loop.
pub trait ConfigHandshakeSession: Send {
    /// Emit initial probe packets before known-pack exchange completes.
    fn start(&mut self) -> Result<Vec<ConfigHandshakeAction>, String>;

    /// Handle an incoming client custom payload during configuration.
    fn on_payload(
        &mut self,
        channel: &str,
        data: &[u8],
    ) -> Result<Vec<ConfigHandshakeAction>, String>;

    /// Handle an incoming client pong packet during configuration.
    fn on_pong(&mut self, id: i32) -> Result<Vec<ConfigHandshakeAction>, String>;

    /// Returns `true` when `FinishConfiguration` may be sent to the client.
    fn ready_to_finish(&self) -> bool;
}

/// Lifecycle and handshake provider for an external mod-runtime sidecar.
pub trait ExternalSidecar: Send + Sync {
    /// Start the sidecar for the given directories and game version (no-op when no matching mods
    /// are present).
    fn start(&self, mods_dir: &Path, game_dir: &Path, mc_version: &str) -> Result<(), String>;

    /// Gracefully stop the sidecar and clean up any child process.
    fn stop(&self, reason: &str);

    /// Construct a fresh configuration-phase handshake session, if the sidecar requires one.
    fn new_config_handshake(&self) -> Option<Box<dyn ConfigHandshakeSession>> {
        None
    }
}

static SIDECARS: Registry<dyn ExternalSidecar> = Registry::new();

/// Register an [`ExternalSidecar`] before the engine seals extension lists.
pub fn register(sidecar: &'static dyn ExternalSidecar) -> Result<(), TooLate> {
    SIDECARS.register(sidecar)
}

/// Seal the registered sidecars list so later registrations return [`TooLate`].
pub fn seal() {
    let _ = SIDECARS.all();
}

/// Start every registered sidecar in registration order. No-op when none are registered.
pub fn start(mods_dir: &Path, game_dir: &Path, mc_version: &str) -> Result<(), String> {
    for sidecar in SIDECARS.all() {
        sidecar.start(mods_dir, game_dir, mc_version)?;
    }
    Ok(())
}

/// Stop every registered sidecar in reverse registration order. No-op when none are registered.
pub fn stop(reason: &str) {
    for sidecar in SIDECARS.all().iter().rev() {
        sidecar.stop(reason);
    }
}

/// Ask registered sidecars for a configuration-phase handshake session, returning the first
/// `Some(...)`. Returns `None` when no sidecar is registered.
pub fn new_config_handshake() -> Option<Box<dyn ConfigHandshakeSession>> {
    SIDECARS
        .all()
        .iter()
        .find_map(|sidecar| sidecar.new_config_handshake())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct MockSession {
        ready: bool,
    }

    impl ConfigHandshakeSession for MockSession {
        fn start(&mut self) -> Result<Vec<ConfigHandshakeAction>, String> {
            Ok(vec![
                ConfigHandshakeAction::SendPayload {
                    channel: "example:hello".to_owned(),
                    data: vec![1, 2, 3],
                },
                ConfigHandshakeAction::SendPing(42),
            ])
        }

        fn on_payload(
            &mut self,
            channel: &str,
            data: &[u8],
        ) -> Result<Vec<ConfigHandshakeAction>, String> {
            if channel == "example:ack" && data.is_empty() {
                self.ready = true;
                return Ok(Vec::new());
            }
            Ok(vec![ConfigHandshakeAction::Reject("unexpected".to_owned())])
        }

        fn on_pong(&mut self, id: i32) -> Result<Vec<ConfigHandshakeAction>, String> {
            if id == 42 {
                self.ready = true;
            }
            Ok(Vec::new())
        }

        fn ready_to_finish(&self) -> bool {
            self.ready
        }
    }

    struct MockSidecar {
        started: AtomicBool,
        stopped: AtomicBool,
    }

    impl ExternalSidecar for MockSidecar {
        fn start(
            &self,
            _mods_dir: &Path,
            _game_dir: &Path,
            _mc_version: &str,
        ) -> Result<(), String> {
            self.started.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn stop(&self, _reason: &str) {
            self.stopped.store(true, Ordering::SeqCst);
        }

        fn new_config_handshake(&self) -> Option<Box<dyn ConfigHandshakeSession>> {
            Some(Box::new(MockSession { ready: false }))
        }
    }

    #[test]
    fn unregistered_global_sidecar_is_a_noop() {
        // Uses an isolated Registry to avoid racing with process-global registration tests.
        static EMPTY: Registry<dyn ExternalSidecar> = Registry::new();
        assert!(EMPTY.all().is_empty());
        assert!(
            EMPTY
                .all()
                .iter()
                .find_map(|s| s.new_config_handshake())
                .is_none()
        );
    }

    #[test]
    fn registered_mock_sidecar_lifecycle_and_seal_semantics() {
        static LOCAL: Registry<dyn ExternalSidecar> = Registry::new();
        static MOCK: MockSidecar = MockSidecar {
            started: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
        };
        LOCAL.register(&MOCK).unwrap();

        let all = LOCAL.all();
        assert_eq!(all.len(), 1);
        // Registration after sealing must be refused.
        assert_eq!(LOCAL.register(&MOCK), Err(TooLate));

        all[0]
            .start(Path::new("mods"), Path::new("."), "26.4.1")
            .unwrap();
        assert!(MOCK.started.load(Ordering::SeqCst));

        let mut session = all[0].new_config_handshake().expect("session expected");
        assert!(!session.ready_to_finish());
        assert_eq!(session.start().unwrap().len(), 2);
        session.on_payload("example:ack", &[]).unwrap();
        assert!(session.ready_to_finish());

        all[0].stop("shutdown");
        assert!(MOCK.stopped.load(Ordering::SeqCst));
    }
}
