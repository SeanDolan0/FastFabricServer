//! Adapter implementing [`horizon_hooks::fabric::ExternalSidecar`] and
//! [`horizon_hooks::fabric::ConfigHandshakeSession`] on top of [`FabricHost`] and
//! [`FabricHandshakeState`].
//!
//! No machine-specific paths or external download URLs are hardcoded here. Callers configure
//! paths explicitly via [`FabricSidecar::configure`] or environment variables:
//! - `FFS_JAVA_BRIDGE_DIR`: directory containing `launcher.jar` and `bridge.jar`
//! - `FFS_FABRIC_RUNTIME_DIR`: optional local seed directory for the 7 pinned runtime JARs
//! - `FFS_FABRIC_MAVEN_URL`: optional HTTPS Maven repository base URL
//! - `JAVA_HOME`: optional JDK 25 home (`$JAVA_HOME/bin/java`)

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use horizon_hooks::TooLate;
use horizon_hooks::fabric::{ConfigHandshakeAction, ConfigHandshakeSession, ExternalSidecar};

use crate::circuit_breaker::{CircuitBreaker, CircuitBreakerConfig, CircuitState, RestartDecision};
use crate::handshake::{FabricHandshakeConfig, FabricHandshakeState, HandshakeAction};
use crate::host::{FabricHost, HostConfig, IpcTransport, handshake_config_from_registry_responses};
use crate::ipc::BridgeEvent;
use crate::supervised::HealthSnapshot;
use crate::wire::COMMON_VERSION_SUPPORTED;

const LAUNCHER_JAR: &str = "launcher.jar";
const BRIDGE_JAR: &str = "bridge.jar";
const DEFAULT_SYNC_REGISTRIES: &[&str] = &["minecraft:block", "minecraft:item", "minecraft:fluid"];

/// Parse `FFS_FABRIC_IPC` transport selection (defaults to [`IpcTransport::Proto`];
/// set `"json"` to fall back to the legacy M0 line-delimited JSON transport).
pub fn parse_ipc_transport(raw: Option<&str>) -> IpcTransport {
    match raw.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("json") => IpcTransport::Json,
        _ => IpcTransport::Proto,
    }
}

/// Configurable paths for launching the Fabric sidecar JVM.
#[derive(Debug, Clone)]
pub struct FabricSidecarOptions {
    /// Directory containing `launcher.jar` and `bridge.jar` (`FFS_JAVA_BRIDGE_DIR`).
    pub bridge_dir: Option<PathBuf>,
    /// Optional local seed directory containing the 7 pinned runtime JARs (`FFS_FABRIC_RUNTIME_DIR`).
    pub runtime_dir: Option<PathBuf>,
    /// Optional HTTPS Maven base URL (`FFS_FABRIC_MAVEN_URL`).
    pub download_base_url: Option<String>,
    /// Optional explicit Java binary path (otherwise `$JAVA_HOME/bin/java` or `"java"`).
    pub java_bin: Option<PathBuf>,
    /// IPC transport selection (`FFS_FABRIC_IPC=proto|json`, defaults to `Proto`).
    pub ipc_transport: IpcTransport,
    /// Optional extra parent-classpath JARs (`FFS_FABRIC_EXTRA_CP`, path-separator list).
    pub extra_classpath: Vec<PathBuf>,
    /// Optional Knot-unlocked library JARs (`FFS_FABRIC_KNOT_LIBS`, path-separator list).
    pub knot_libs: Vec<PathBuf>,
}

impl Default for FabricSidecarOptions {
    fn default() -> Self {
        Self {
            bridge_dir: None,
            runtime_dir: None,
            download_base_url: None,
            java_bin: None,
            ipc_transport: IpcTransport::Proto,
            extra_classpath: Vec::new(),
            knot_libs: Vec::new(),
        }
    }
}

impl FabricSidecarOptions {
    /// Read sidecar paths from environment variables.
    pub fn from_env() -> Self {
        let java_bin = std::env::var_os("JAVA_HOME")
            .filter(|v| !v.is_empty())
            .map(|home| {
                let mut p = PathBuf::from(home);
                p.push("bin");
                p.push(if cfg!(windows) { "java.exe" } else { "java" });
                p
            });
        let ipc_env = std::env::var("FFS_FABRIC_IPC").ok();
        let extra_classpath = std::env::var_os("FFS_FABRIC_EXTRA_CP")
            .filter(|v| !v.is_empty())
            .map(|v| {
                std::env::split_paths(&v)
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let knot_libs = std::env::var_os("FFS_FABRIC_KNOT_LIBS")
            .filter(|v| !v.is_empty())
            .map(|v| {
                std::env::split_paths(&v)
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect()
            })
            .unwrap_or_default();
        Self {
            bridge_dir: std::env::var_os("FFS_JAVA_BRIDGE_DIR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
            runtime_dir: std::env::var_os("FFS_FABRIC_RUNTIME_DIR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
            download_base_url: std::env::var("FFS_FABRIC_MAVEN_URL")
                .ok()
                .filter(|v| !v.is_empty()),
            java_bin,
            ipc_transport: parse_ipc_transport(ipc_env.as_deref()),
            extra_classpath,
            knot_libs,
        }
    }

    fn resolve_java_bin(&self) -> PathBuf {
        self.java_bin
            .clone()
            .unwrap_or_else(|| PathBuf::from("java"))
    }
}

struct SidecarHealthState {
    breaker: CircuitBreaker,
    started_at: Option<Instant>,
    has_started_once: bool,
    intentionally_stopped: bool,
    restart_count: u64,
    last_error: Option<String>,
}

impl SidecarHealthState {
    fn new(config: CircuitBreakerConfig) -> Result<Self, &'static str> {
        Ok(Self {
            breaker: CircuitBreaker::new(config)?,
            started_at: None,
            has_started_once: false,
            intentionally_stopped: false,
            restart_count: 0,
            last_error: None,
        })
    }

    fn default_state() -> Self {
        Self::new(CircuitBreakerConfig::default()).expect("default circuit breaker config valid")
    }
}

/// Process-level [`ExternalSidecar`] wrapping [`FabricHost`], [`FabricHandshakeConfig`], and a
/// [`CircuitBreaker`] tracking unexpected sidecar exits.
pub struct FabricSidecar {
    options: Mutex<Option<FabricSidecarOptions>>,
    handshake_config: Mutex<Option<FabricHandshakeConfig>>,
    host: Mutex<Option<FabricHost>>,
    health: Mutex<Option<SidecarHealthState>>,
}

impl Default for FabricSidecar {
    fn default() -> Self {
        Self::new()
    }
}

impl FabricSidecar {
    /// Construct an unstarted sidecar ready for registration in `horizon_hooks::fabric`.
    pub const fn new() -> Self {
        Self {
            options: Mutex::new(None),
            handshake_config: Mutex::new(None),
            host: Mutex::new(None),
            health: Mutex::new(None),
        }
    }

    /// Override environment-derived sidecar launch options before [`ExternalSidecar::start`].
    pub fn configure(&self, options: FabricSidecarOptions) {
        *self.options.lock().unwrap_or_else(PoisonError::into_inner) = Some(options);
    }

    /// Override the [`CircuitBreakerConfig`] used for restart budgeting and health snapshots.
    pub fn configure_circuit_breaker(
        &self,
        config: CircuitBreakerConfig,
    ) -> Result<(), &'static str> {
        let state = SidecarHealthState::new(config)?;
        *self.health.lock().unwrap_or_else(PoisonError::into_inner) = Some(state);
        Ok(())
    }

    /// Set the configuration-phase handshake settings used for connecting clients.
    pub fn set_handshake_config(&self, config: FabricHandshakeConfig) {
        *self
            .handshake_config
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(config);
    }

    /// Returns `true` when a Fabric sidecar JVM is currently running.
    pub fn is_running(&self) -> bool {
        self.host
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    /// Capture a point-in-time [`HealthSnapshot`] using the current wall clock.
    pub fn health(&self) -> HealthSnapshot {
        self.health_at(Instant::now())
    }

    /// Capture a deterministic [`HealthSnapshot`] evaluated at `now`.
    pub fn health_at(&self, now: Instant) -> HealthSnapshot {
        let running = self.is_running();
        let mut guard = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        let state = guard.get_or_insert_with(SidecarHealthState::default_state);
        HealthSnapshot {
            state: state.breaker.state(),
            running,
            restart_count: state.restart_count,
            crashes_in_window: state.breaker.crashes_in_window(now),
            intentionally_stopped: state.intentionally_stopped,
            last_error: state.last_error.clone(),
            uptime: state.started_at.map(|t| now.saturating_duration_since(t)),
        }
    }

    /// Evaluate the restart circuit breaker at the current wall clock.
    pub fn check_restart_budget(&self) -> RestartDecision {
        self.check_restart_budget_at(Instant::now())
    }

    /// Evaluate the restart circuit breaker deterministically at `now`.
    pub fn check_restart_budget_at(&self, now: Instant) -> RestartDecision {
        let mut guard = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        let state = guard.get_or_insert_with(SidecarHealthState::default_state);
        state.breaker.can_start(now)
    }

    /// Record an unexpected sidecar exit, clean up any active handle, and return the resulting
    /// [`RestartDecision`].
    pub fn record_unexpected_exit(&self, error: impl Into<String>) -> RestartDecision {
        self.record_unexpected_exit_at(Instant::now(), error)
    }

    /// Record an unexpected sidecar exit deterministically at `now`.
    pub fn record_unexpected_exit_at(
        &self,
        now: Instant,
        error: impl Into<String>,
    ) -> RestartDecision {
        let previous = self
            .host
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(mut host) = previous {
            let _ = host.shutdown("crash_cleanup");
        }
        let mut guard = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        let state = guard.get_or_insert_with(SidecarHealthState::default_state);
        state.started_at = None;
        state.last_error = Some(error.into());
        state.breaker.record_crash(now)
    }

    /// Mark the running sidecar healthy, clearing prior crash history and closing any half-open
    /// probe.
    pub fn confirm_healthy(&self) {
        let mut guard = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        let state = guard.get_or_insert_with(SidecarHealthState::default_state);
        state.breaker.record_healthy();
        state.last_error = None;
    }

    /// Current circuit state without mutating history.
    pub fn circuit_state(&self) -> CircuitState {
        let mut guard = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        guard
            .get_or_insert_with(SidecarHealthState::default_state)
            .breaker
            .state()
    }
}

impl ExternalSidecar for FabricSidecar {
    fn start(&self, mods_dir: &Path, game_dir: &Path, _mc_version: &str) -> Result<(), String> {
        // Fast path: zero JVM spawned when mods/ is missing, empty, or holds no Fabric JARs.
        if !FabricHost::should_spawn(mods_dir) {
            return Ok(());
        }

        let now = Instant::now();
        match self.check_restart_budget_at(now) {
            RestartDecision::AllowRestart { .. } => {}
            RestartDecision::TripOpen {
                cooldown_remaining, ..
            } => {
                return Err(format!(
                    "Fabric sidecar circuit breaker open (retry in {cooldown_remaining:?})"
                ));
            }
            RestartDecision::Refuse { reason } => {
                return Err(format!("Fabric sidecar restart refused: {reason}"));
            }
        }

        let opts = self
            .options
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_else(FabricSidecarOptions::from_env);

        let bridge_dir = opts
            .bridge_dir
            .clone()
            .ok_or_else(|| "Fabric mods detected, but FFS_JAVA_BRIDGE_DIR is not set".to_owned())?;
        let launcher_jar = bridge_dir.join(LAUNCHER_JAR);
        let bridge_jar = bridge_dir.join(BRIDGE_JAR);
        if !launcher_jar.is_file() {
            return Err(format!(
                "missing Fabric launcher JAR: {}",
                launcher_jar.display()
            ));
        }
        if !bridge_jar.is_file() {
            return Err(format!(
                "missing Fabric bridge JAR: {}",
                bridge_jar.display()
            ));
        }

        let mut config = HostConfig::new(
            mods_dir.to_path_buf(),
            game_dir.to_path_buf(),
            launcher_jar,
            bridge_jar,
        );
        config.java_bin = opts.resolve_java_bin();
        config.runtime_cache.runtime_override_dir = opts.runtime_dir;
        config.runtime_cache.download_base_url = opts.download_base_url;
        config.ipc_transport = opts.ipc_transport;
        config.extra_classpath = opts.extra_classpath;
        config.knot_libs = opts.knot_libs;
        config.on_event = Some(Arc::new(|event| match event {
            BridgeEvent::Log(log) => {
                eprintln!("[Fabric/{}] [{}] {}", log.level, log.logger, log.message);
            }
            BridgeEvent::ModLoaded(mod_info) => {
                eprintln!(
                    "[Fabric/mod] loaded {} {} (nested_count={})",
                    mod_info.id, mod_info.version, mod_info.nested_count
                );
            }
            BridgeEvent::Entrypoint(ep) => {
                eprintln!(
                    "[Fabric/entrypoint] {} {} -> {}",
                    ep.stage, ep.mod_id, ep.class
                );
            }
            BridgeEvent::Fatal(fatal) => {
                eprintln!("[Fabric/FATAL] {}", fatal.message);
            }
            BridgeEvent::Ready(_) | BridgeEvent::Unknown { .. } => {}
        }));

        let host = match FabricHost::start(config) {
            Ok(host) => host,
            Err(err) => {
                let msg = err.to_string();
                let _ = self.record_unexpected_exit_at(now, msg.clone());
                return Err(msg);
            }
        };
        let boot = host.boot_result();
        eprintln!(
            "[Fabric] booted Minecraft {} with Fabric Loader {} ({} mod(s), {} entrypoint(s), ipc={:?})",
            boot.mc_version,
            boot.loader_version,
            boot.mods.len(),
            boot.entrypoints_invoked.len(),
            host.transport()
        );

        // In Proto mode, query live registry state from the bridge so non-OPTIONAL modded
        // registries trigger vanilla rejection during configuration.
        if host.transport() == IpcTransport::Proto {
            let mut responses = Vec::with_capacity(DEFAULT_SYNC_REGISTRIES.len());
            for key in DEFAULT_SYNC_REGISTRIES {
                match host.query_registries(key, true) {
                    Ok(resp) => responses.push(resp),
                    Err(err) => {
                        eprintln!("[Fabric/WARN] registry_query `{key}` failed: {err}");
                    }
                }
            }
            if !responses.is_empty() {
                match handshake_config_from_registry_responses(
                    &responses,
                    COMMON_VERSION_SUPPORTED.to_vec(),
                ) {
                    Ok(cfg) => {
                        *self
                            .handshake_config
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner) = Some(cfg);
                    }
                    Err(err) => {
                        eprintln!("[Fabric/WARN] invalid registry_query snapshot: {err}");
                    }
                }
            }
        }

        let mut slot = self.host.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(mut previous) = slot.replace(host) {
            drop(slot);
            let _ = previous.shutdown("replaced by new start");
        }
        let mut health = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        let state = health.get_or_insert_with(SidecarHealthState::default_state);
        if state.has_started_once {
            state.restart_count += 1;
        }
        state.has_started_once = true;
        state.intentionally_stopped = false;
        state.started_at = Some(now);
        Ok(())
    }

    fn stop(&self, reason: &str) {
        let host = self
            .host
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(mut host) = host {
            let _ = host.shutdown(reason);
        }
        let mut health = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        let state = health.get_or_insert_with(SidecarHealthState::default_state);
        state.started_at = None;
        state.intentionally_stopped = true;
        state.breaker.record_clean_shutdown();
    }

    fn new_config_handshake(&self) -> Option<Box<dyn ConfigHandshakeSession>> {
        if !self.is_running() {
            return None;
        }
        let config = self
            .handshake_config
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_default();
        Some(Box::new(FabricHandshakeAdapter::new(
            FabricHandshakeState::new(config),
        )))
    }
}

/// Global process-level Fabric sidecar instance registered by `horizon-game`.
pub static SIDECAR: FabricSidecar = FabricSidecar::new();

/// Register [`SIDECAR`] into `horizon_hooks::fabric`.
pub fn register() -> Result<(), TooLate> {
    horizon_hooks::fabric::register(&SIDECAR)
}

/// Adapter mapping [`FabricHandshakeState`] to [`ConfigHandshakeSession`].
pub struct FabricHandshakeAdapter {
    inner: FabricHandshakeState,
}

impl FabricHandshakeAdapter {
    pub fn new(inner: FabricHandshakeState) -> Self {
        Self { inner }
    }
}

fn map_actions(actions: Vec<HandshakeAction>) -> Vec<ConfigHandshakeAction> {
    actions
        .into_iter()
        .filter_map(|action| match action {
            HandshakeAction::SendPayload { channel, data } => {
                Some(ConfigHandshakeAction::SendPayload { channel, data })
            }
            HandshakeAction::SendPing { id } => Some(ConfigHandshakeAction::SendPing(id)),
            HandshakeAction::Reject { reason } => Some(ConfigHandshakeAction::Reject(reason)),
            // Both transition `inner.ready_to_finish()` to `true`.
            HandshakeAction::FinishVanilla | HandshakeAction::ReadyToFinish => None,
        })
        .collect()
}

impl ConfigHandshakeSession for FabricHandshakeAdapter {
    fn start(&mut self) -> Result<Vec<ConfigHandshakeAction>, String> {
        self.inner
            .start()
            .map(map_actions)
            .map_err(|e| e.to_string())
    }

    fn on_payload(
        &mut self,
        channel: &str,
        data: &[u8],
    ) -> Result<Vec<ConfigHandshakeAction>, String> {
        self.inner
            .on_payload(channel, data)
            .map(map_actions)
            .map_err(|e| e.to_string())
    }

    fn on_pong(&mut self, id: i32) -> Result<Vec<ConfigHandshakeAction>, String> {
        self.inner
            .on_pong(id)
            .map(map_actions)
            .map_err(|e| e.to_string())
    }

    fn ready_to_finish(&self) -> bool {
        self.inner.ready_to_finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry_store::{Identifier, RegistryAttributes, RegistryStore};
    use crate::wire::{
        CHANNEL_COMMON_REGISTER, CHANNEL_COMMON_VERSION, CHANNEL_REGISTRY_SYNC,
        CHANNEL_REGISTRY_SYNC_COMPLETE, CommonVersionPayload, FABRIC_PING_ID, SyncCompletePayload,
    };
    use std::collections::BTreeSet;
    use std::fs;
    use std::io::{Cursor, Write};
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    fn make_temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "horizon-fabric-sidecar-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_minimal_fabric_jar(path: &Path) {
        let mut buf = Vec::new();
        {
            let mut zw = ZipWriter::new(Cursor::new(&mut buf));
            zw.start_file("fabric.mod.json", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(br#"{"schemaVersion":1,"id":"demo_mod","version":"1.0.0"}"#)
                .unwrap();
            zw.finish().unwrap();
        }
        fs::write(path, buf).unwrap();
    }

    #[test]
    fn start_is_noop_when_mods_dir_has_no_fabric_jars() {
        let dir = make_temp_dir("empty");
        let sidecar = FabricSidecar::new();
        // Configure an invalid bridge dir to prove it is never touched when no Fabric JARs exist.
        sidecar.configure(FabricSidecarOptions {
            bridge_dir: None,
            runtime_dir: None,
            download_base_url: None,
            java_bin: None,
            ipc_transport: IpcTransport::Json,
            extra_classpath: Vec::new(),
            knot_libs: Vec::new(),
        });
        sidecar.start(&dir, &dir, "26.4.1").unwrap();
        assert!(!sidecar.is_running());
        assert!(sidecar.new_config_handshake().is_none());
        sidecar.stop("done");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn start_reports_clear_error_when_fabric_mod_present_without_bridge_dir() {
        let dir = make_temp_dir("missing-bridge");
        write_minimal_fabric_jar(&dir.join("demo.jar"));
        let sidecar = FabricSidecar::new();
        sidecar.configure(FabricSidecarOptions::default());
        let err = sidecar.start(&dir, &dir, "26.4.1").unwrap_err();
        assert!(err.contains("FFS_JAVA_BRIDGE_DIR"));
        assert!(!sidecar.is_running());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handshake_adapter_maps_fabric_actions_and_ready_gate() {
        let mut store = RegistryStore::new();
        let reg = store.get_or_create(
            Identifier::minecraft("block").unwrap(),
            RegistryAttributes::SYNCED.union(RegistryAttributes::MODDED),
        );
        reg.register(Identifier::parse("mymod:ruby").unwrap())
            .unwrap();
        let cfg = FabricHandshakeConfig::from_registry_store(&store, vec![1], BTreeSet::new());

        let mut adapter = FabricHandshakeAdapter::new(FabricHandshakeState::new(cfg));
        let start = adapter.start().unwrap();
        assert!(
            start
                .iter()
                .any(|a| matches!(a, ConfigHandshakeAction::SendPing(id) if *id == FABRIC_PING_ID))
        );
        assert!(!adapter.ready_to_finish());

        let ver = CommonVersionPayload { versions: vec![1] }.encode().unwrap();
        let ver_reply = adapter.on_payload(CHANNEL_COMMON_VERSION, &ver).unwrap();
        assert!(matches!(
            ver_reply.as_slice(),
            [ConfigHandshakeAction::SendPayload { channel, .. }]
                if channel == CHANNEL_COMMON_REGISTER
        ));

        let sync = adapter.on_pong(FABRIC_PING_ID).unwrap();
        assert!(matches!(
            sync.as_slice(),
            [ConfigHandshakeAction::SendPayload { channel, .. }]
                if channel == CHANNEL_REGISTRY_SYNC
        ));
        assert!(!adapter.ready_to_finish());

        let done = adapter
            .on_payload(
                CHANNEL_REGISTRY_SYNC_COMPLETE,
                &SyncCompletePayload.encode(),
            )
            .unwrap();
        assert!(done.is_empty());
        assert!(adapter.ready_to_finish());
    }

    #[test]
    fn parse_ipc_transport_defaults_to_proto_and_allows_json_fallback() {
        assert_eq!(parse_ipc_transport(None), IpcTransport::Proto);
        assert_eq!(parse_ipc_transport(Some("")), IpcTransport::Proto);
        assert_eq!(parse_ipc_transport(Some("proto")), IpcTransport::Proto);
        assert_eq!(parse_ipc_transport(Some("PROTO")), IpcTransport::Proto);
        assert_eq!(parse_ipc_transport(Some("json")), IpcTransport::Json);
        assert_eq!(parse_ipc_transport(Some("JSON")), IpcTransport::Json);
        assert_eq!(
            FabricSidecarOptions::default().ipc_transport,
            IpcTransport::Proto
        );
    }

    #[test]
    fn health_and_circuit_breaker_track_crashes_cooldown_and_clean_stop() {
        use crate::circuit_breaker::RefuseReason;
        use std::time::Duration;

        let t0 = Instant::now();
        let sidecar = FabricSidecar::new();
        sidecar
            .configure_circuit_breaker(CircuitBreakerConfig {
                max_crashes_in_window: 2,
                crash_window: Duration::from_secs(60),
                base_backoff: Duration::from_secs(2),
                max_backoff: Duration::from_secs(10),
                open_cooldown: Duration::from_secs(30),
                max_half_open_probes: 1,
            })
            .unwrap();

        let h0 = sidecar.health_at(t0);
        assert_eq!(h0.state, CircuitState::Closed);
        assert!(!h0.running);
        assert_eq!(h0.crashes_in_window, 0);
        assert_eq!(h0.last_error, None);

        // First unexpected exit allows restart after 2s backoff.
        assert_eq!(
            sidecar.record_unexpected_exit_at(t0 + Duration::from_secs(1), "boom 1"),
            RestartDecision::AllowRestart {
                delay: Duration::from_secs(2),
                attempt: 1,
            }
        );
        let h1 = sidecar.health_at(t0 + Duration::from_secs(2));
        assert_eq!(h1.crashes_in_window, 1);
        assert_eq!(h1.last_error.as_deref(), Some("boom 1"));

        // Second crash trips circuit open.
        assert_eq!(
            sidecar.record_unexpected_exit_at(t0 + Duration::from_secs(3), "boom 2"),
            RestartDecision::TripOpen {
                cooldown_remaining: Duration::from_secs(30),
                crashes_in_window: 2,
            }
        );
        assert_eq!(
            sidecar.check_restart_budget_at(t0 + Duration::from_secs(13)),
            RestartDecision::Refuse {
                reason: RefuseReason::OpenCooldown {
                    remaining: Duration::from_secs(20),
                },
            }
        );

        // Cooldown expires -> HalfOpen probe allowed -> confirm_healthy closes & clears.
        assert_eq!(
            sidecar.check_restart_budget_at(t0 + Duration::from_secs(33)),
            RestartDecision::AllowRestart {
                delay: Duration::ZERO,
                attempt: 1,
            }
        );
        assert_eq!(sidecar.circuit_state(), CircuitState::HalfOpen);
        sidecar.confirm_healthy();
        let h_ok = sidecar.health_at(t0 + Duration::from_secs(34));
        assert_eq!(h_ok.state, CircuitState::Closed);
        assert_eq!(h_ok.crashes_in_window, 0);
        assert_eq!(h_ok.last_error, None);

        // Intentional stop never trips breaker and resets crash history.
        let _ = sidecar.record_unexpected_exit_at(t0 + Duration::from_secs(35), "blip");
        sidecar.stop("server stopping");
        let h_stop = sidecar.health_at(t0 + Duration::from_secs(36));
        assert!(h_stop.intentionally_stopped);
        assert_eq!(h_stop.state, CircuitState::Closed);
        assert_eq!(h_stop.crashes_in_window, 0);
    }
}
