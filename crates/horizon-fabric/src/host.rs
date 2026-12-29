//! Fabric sidecar JVM process manager.
//!
//! Spawns a Java 25 sidecar process only when `mods/` actually contains at least one Fabric mod
//! JAR (checked via `horizon-fabric-mods`). Enforces that `bridge.jar` is **never** placed on
//! the application classpath (`-cp`).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use horizon_fabric_mods::scan_dir;
use serde_json::Value;

use crate::cache::{CacheConfig, CacheError, ensure_runtime};
use crate::ipc::{
    BootParams, BootResult, BridgeEvent, CallTestHookParams, CallTestHookResult,
    DEFAULT_LOG_RING_CAPACITY, EventCallback, IpcClient, IpcError, LogEntry, PROTOCOL_VERSION,
    PingParams, PingResult, ReadyEvent, ShutdownParams, ShutdownResult,
};
use crate::manifest::{DEFAULT_MANIFEST, MAIN_CLASS, RuntimeManifest};

const DEFAULT_READY_TIMEOUT: Duration = Duration::from_secs(15);
const DEFAULT_BOOT_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(20);
const DEFAULT_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Configuration used to launch a `FabricHost` sidecar process.
#[derive(Clone)]
pub struct HostConfig {
    /// Path or command name for Java 25 (e.g. `"java"` or `$JAVA_HOME/bin/java`).
    pub java_bin: PathBuf,
    /// Directory containing Fabric mod JARs.
    pub mods_dir: PathBuf,
    /// Working / game directory passed to the sidecar.
    pub game_dir: PathBuf,
    /// Path to `launcher.jar` (placed on `-cp`).
    pub launcher_jar: PathBuf,
    /// Path to `bridge.jar` (MUST stay off `-cp`; unlocked into Knot by the bridge).
    pub bridge_jar: PathBuf,
    /// Cache settings for the 7 pinned runtime JARs.
    pub runtime_cache: CacheConfig,
    /// Pinned runtime manifest.
    pub manifest: &'static RuntimeManifest,
    /// Additional JVM arguments appended after manifest defaults.
    pub extra_jvm_args: Vec<String>,
    /// Maximum time to wait for the initial `ready` event.
    pub ready_timeout: Duration,
    /// Maximum time to wait for the `boot` RPC response.
    pub boot_timeout: Duration,
    /// Default timeout for runtime RPC calls (`ping`, `call_test_hook`, etc.).
    pub call_timeout: Duration,
    /// Grace period for `shutdown` RPC and clean exit before killing the child process.
    pub shutdown_timeout: Duration,
    /// Maximum number of log entries retained in the ring tail.
    pub log_ring_capacity: usize,
    /// Optional callback invoked for every bridge event (including `log`).
    pub on_event: Option<EventCallback>,
}

impl fmt::Debug for HostConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostConfig")
            .field("java_bin", &self.java_bin)
            .field("mods_dir", &self.mods_dir)
            .field("game_dir", &self.game_dir)
            .field("launcher_jar", &self.launcher_jar)
            .field("bridge_jar", &self.bridge_jar)
            .field("runtime_cache", &self.runtime_cache)
            .field("extra_jvm_args", &self.extra_jvm_args)
            .field("ready_timeout", &self.ready_timeout)
            .field("boot_timeout", &self.boot_timeout)
            .field("call_timeout", &self.call_timeout)
            .field("shutdown_timeout", &self.shutdown_timeout)
            .field("log_ring_capacity", &self.log_ring_capacity)
            .field("has_on_event", &self.on_event.is_some())
            .finish()
    }
}

impl HostConfig {
    /// Construct a config with standard timeouts and `mods_dir/.cache/fabric/runtime` caching.
    pub fn new(
        mods_dir: PathBuf,
        game_dir: PathBuf,
        launcher_jar: PathBuf,
        bridge_jar: PathBuf,
    ) -> Self {
        let runtime_cache = CacheConfig::for_mods_dir(&mods_dir);
        Self {
            java_bin: PathBuf::from("java"),
            mods_dir,
            game_dir,
            launcher_jar,
            bridge_jar,
            runtime_cache,
            manifest: &DEFAULT_MANIFEST,
            extra_jvm_args: Vec::new(),
            ready_timeout: DEFAULT_READY_TIMEOUT,
            boot_timeout: DEFAULT_BOOT_TIMEOUT,
            call_timeout: DEFAULT_CALL_TIMEOUT,
            shutdown_timeout: DEFAULT_SHUTDOWN_TIMEOUT,
            log_ring_capacity: DEFAULT_LOG_RING_CAPACITY,
            on_event: None,
        }
    }
}

/// Resolved JVM launch command built from `HostConfig` and verified runtime JARs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub classpath: Vec<PathBuf>,
}

/// Errors returned while validating, launching, calling, or stopping a `FabricHost`.
#[derive(Debug)]
pub enum HostError {
    Cache(CacheError),
    MissingJar { label: &'static str, path: PathBuf },
    BridgeOnClasspath { bridge_jar: PathBuf, entry: PathBuf },
    InvalidClasspath { message: String },
    Io(io::Error),
    MissingStdio,
    Ipc(IpcError),
    ProtocolMismatch { expected: u32, actual: u32 },
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cache(e) => write!(f, "runtime cache error: {e}"),
            Self::MissingJar { label, path } => {
                write!(f, "missing {label}: `{}`", path.display())
            }
            Self::BridgeOnClasspath { bridge_jar, entry } => write!(
                f,
                "bridge.jar (`{}`) MUST NOT be on the application classpath (-cp matched `{}`)",
                bridge_jar.display(),
                entry.display()
            ),
            Self::InvalidClasspath { message } => write!(f, "invalid classpath: {message}"),
            Self::Io(e) => write!(f, "process I/O error: {e}"),
            Self::MissingStdio => f.write_str("child process missing stdin/stdout/stderr pipes"),
            Self::Ipc(e) => write!(f, "{e}"),
            Self::ProtocolMismatch { expected, actual } => write!(
                f,
                "IPC protocol version mismatch: expected {expected}, got {actual}"
            ),
        }
    }
}

impl std::error::Error for HostError {}

impl From<CacheError> for HostError {
    fn from(value: CacheError) -> Self {
        Self::Cache(value)
    }
}

impl From<io::Error> for HostError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<IpcError> for HostError {
    fn from(value: IpcError) -> Self {
        Self::Ipc(value)
    }
}

/// Build the Java 25 command line for the Fabric sidecar, enforcing that `bridge.jar` is never
/// included on `-cp`.
pub fn build_launch_args(
    config: &HostConfig,
    runtime_jars: &[PathBuf],
) -> Result<LaunchCommand, HostError> {
    let mut classpath = Vec::with_capacity(runtime_jars.len() + 1);
    classpath.extend(runtime_jars.iter().cloned());
    classpath.push(config.launcher_jar.clone());

    assert_bridge_off_classpath(&config.bridge_jar, &classpath)?;

    let cp_joined = std::env::join_paths(&classpath).map_err(|e| HostError::InvalidClasspath {
        message: e.to_string(),
    })?;
    let cp_string = cp_joined
        .into_string()
        .map_err(|_| HostError::InvalidClasspath {
            message: "classpath contains non-UTF-8 characters".to_owned(),
        })?;

    let mut args = Vec::with_capacity(config.manifest.jvm_flags.len() + 16);
    for flag in config.manifest.jvm_flags {
        args.push((*flag).to_owned());
    }
    args.push("-Dfabric.skipMcProvider=true".to_owned());
    args.push("-Dfabric.runtimeMappingNamespace=official".to_owned());
    args.push("-Dfabric.defaultModDistributionNamespace=official".to_owned());
    args.push(format!("-Dfabric.modsFolder={}", config.mods_dir.display()));
    args.push("-Dhorizon.fabric.host=true".to_owned());
    args.push(format!(
        "-Dhorizon.fabric.bridgeDir={}",
        config.bridge_jar.display()
    ));
    args.push(format!(
        "-Dhorizon.minecraft.version={}",
        config.manifest.mc_version
    ));
    args.push(format!(
        "-Dhorizon.java.version={}",
        config.manifest.java_version
    ));
    args.push(format!("-Dhorizon.game.dir={}", config.game_dir.display()));
    args.extend(config.extra_jvm_args.iter().cloned());
    args.push("-cp".to_owned());
    args.push(cp_string);
    args.push(MAIN_CLASS.to_owned());

    Ok(LaunchCommand {
        program: config.java_bin.clone(),
        args,
        classpath,
    })
}

fn assert_bridge_off_classpath(bridge_jar: &Path, classpath: &[PathBuf]) -> Result<(), HostError> {
    let bridge_canon = fs::canonicalize(bridge_jar).ok();
    for entry in classpath {
        let same_raw = entry == bridge_jar;
        let same_canon = match (&bridge_canon, fs::canonicalize(entry).ok()) {
            (Some(b), Some(e)) => b == &e,
            _ => false,
        };
        if same_raw || same_canon {
            return Err(HostError::BridgeOnClasspath {
                bridge_jar: bridge_jar.to_path_buf(),
                entry: entry.clone(),
            });
        }
    }
    Ok(())
}

/// Active Fabric sidecar JVM process with line-delimited JSON IPC.
pub struct FabricHost {
    child: Child,
    ipc: IpcClient,
    ready: ReadyEvent,
    boot_result: BootResult,
    call_timeout: Duration,
    shutdown_timeout: Duration,
    stopped: bool,
}

impl FabricHost {
    /// Returns `true` only if `mods_dir` exists and contains at least one Fabric mod JAR.
    ///
    /// Empty, missing, or non-Fabric-only directories return `false` so zero JVMs are spawned.
    pub fn should_spawn(mods_dir: &Path) -> bool {
        if !mods_dir.is_dir() {
            return false;
        }
        matches!(scan_dir(mods_dir), Ok(report) if !report.mods.is_empty())
    }

    /// Spawn the sidecar JVM only if `mods_dir` contains at least one Fabric mod.
    pub fn start_if_needed(config: HostConfig) -> Result<Option<Self>, HostError> {
        if !Self::should_spawn(&config.mods_dir) {
            return Ok(None);
        }
        Self::start(config).map(Some)
    }

    /// Verify/populate the runtime cache, launch Java 25, wait for `ready`, and execute `boot`.
    pub fn start(config: HostConfig) -> Result<Self, HostError> {
        if !config.launcher_jar.is_file() {
            return Err(HostError::MissingJar {
                label: "launcher.jar",
                path: config.launcher_jar,
            });
        }
        if !config.bridge_jar.is_file() {
            return Err(HostError::MissingJar {
                label: "bridge.jar",
                path: config.bridge_jar,
            });
        }

        let runtime_jars = ensure_runtime(config.manifest, &config.runtime_cache)?;
        let launch = build_launch_args(&config, &runtime_jars)?;
        fs::create_dir_all(&config.game_dir)?;

        let child = Command::new(&launch.program)
            .args(&launch.args)
            .current_dir(&config.game_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let boot_params = BootParams {
            mc_version: config.manifest.mc_version.to_owned(),
            java_version: config.manifest.java_version,
            mods_dir: abs_string(&config.mods_dir),
            bridge_jar: abs_string(&config.bridge_jar),
            game_dir: abs_string(&config.game_dir),
            side: "server".to_owned(),
            runtime_mapping_namespace: "official".to_owned(),
        };

        Self::from_child(
            child,
            config.ready_timeout,
            &boot_params,
            config.boot_timeout,
            config.call_timeout,
            config.shutdown_timeout,
            config.log_ring_capacity,
            config.on_event,
        )
    }

    /// Attach to an already-spawned sidecar child process, wait for `ready`, and invoke `boot`.
    ///
    /// On handshake or boot failure, the child process is killed and reaped before returning.
    pub fn from_child(
        mut child: Child,
        ready_timeout: Duration,
        boot_params: &BootParams,
        boot_timeout: Duration,
        call_timeout: Duration,
        shutdown_timeout: Duration,
        log_ring_capacity: usize,
        on_event: Option<EventCallback>,
    ) -> Result<Self, HostError> {
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            kill_and_wait(&mut child);
            return Err(HostError::MissingStdio);
        };

        let ipc = IpcClient::new(stdin, stdout, stderr, log_ring_capacity, on_event);

        let ready = match ipc.wait_ready(ready_timeout) {
            Ok(r) => r,
            Err(err) => {
                kill_and_wait(&mut child);
                ipc.join_readers();
                return Err(HostError::Ipc(err));
            }
        };
        if ready.protocol != PROTOCOL_VERSION {
            kill_and_wait(&mut child);
            ipc.join_readers();
            return Err(HostError::ProtocolMismatch {
                expected: PROTOCOL_VERSION,
                actual: ready.protocol,
            });
        }

        let boot_result: BootResult = match ipc.call("boot", boot_params, boot_timeout) {
            Ok(r) => r,
            Err(err) => {
                kill_and_wait(&mut child);
                ipc.join_readers();
                return Err(HostError::Ipc(err));
            }
        };

        Ok(Self {
            child,
            ipc,
            ready,
            boot_result,
            call_timeout,
            shutdown_timeout,
            stopped: false,
        })
    }

    /// Startup `ready` metadata reported by the bridge.
    pub fn ready(&self) -> &ReadyEvent {
        &self.ready
    }

    /// Metadata returned by the `boot` RPC.
    pub fn boot_result(&self) -> &BootResult {
        &self.boot_result
    }

    /// Send a `ping` RPC and verify the response.
    pub fn ping(&self, seq: u64) -> Result<PingResult, HostError> {
        Ok(self
            .ipc
            .call("ping", &PingParams { seq }, self.call_timeout)?)
    }

    /// Invoke the M0 Mixin verification hook inside the Knot-loaded bridge JAR.
    pub fn call_test_hook(
        &self,
        input: impl Into<String>,
    ) -> Result<CallTestHookResult, HostError> {
        Ok(self.ipc.call(
            "call_test_hook",
            &CallTestHookParams {
                input: input.into(),
            },
            self.call_timeout,
        )?)
    }

    /// Issue a raw RPC call against the bridge.
    pub fn call_raw(&self, method: &str, params: Value) -> Result<Value, HostError> {
        Ok(self.ipc.call_raw(method, params, self.call_timeout)?)
    }

    /// Snapshot the bounded log ring tail.
    pub fn recent_logs(&self) -> Vec<LogEntry> {
        self.ipc.recent_logs()
    }

    /// Snapshot retained non-log bridge events.
    pub fn recent_events(&self) -> Vec<BridgeEvent> {
        self.ipc.recent_events()
    }

    /// Gracefully shut down the sidecar via the `shutdown` RPC, waiting up to `shutdown_timeout`
    /// before forcibly killing and reaping the child process.
    pub fn shutdown(&mut self, reason: &str) -> Result<ShutdownResult, HostError> {
        if self.stopped {
            return Ok(ShutdownResult { clean: true });
        }
        self.stopped = true;

        let rpc_res: Result<ShutdownResult, IpcError> = self.ipc.call(
            "shutdown",
            &ShutdownParams {
                reason: reason.to_owned(),
                timeout_ms: self.shutdown_timeout.as_millis() as u64,
            },
            self.shutdown_timeout,
        );

        let exited_cleanly = wait_for_exit(&mut self.child, self.shutdown_timeout);
        if !exited_cleanly {
            kill_and_wait(&mut self.child);
        }
        self.ipc.join_readers();

        let res = rpc_res?;
        Ok(ShutdownResult {
            clean: res.clean && exited_cleanly,
        })
    }
}

impl Drop for FabricHost {
    fn drop(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        let _ = self.ipc.call::<ShutdownParams, ShutdownResult>(
            "shutdown",
            &ShutdownParams {
                reason: "drop".to_owned(),
                timeout_ms: self.shutdown_timeout.as_millis() as u64,
            },
            self.shutdown_timeout.min(Duration::from_secs(2)),
        );
        if !wait_for_exit(
            &mut self.child,
            self.shutdown_timeout.min(Duration::from_secs(2)),
        ) {
            kill_and_wait(&mut self.child);
        }
        self.ipc.join_readers();
    }
}

fn wait_for_exit(child: &mut Child, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) => {
                if Instant::now() >= deadline {
                    return false;
                }
                thread::sleep(EXIT_POLL_INTERVAL);
            }
            Err(_) => return false,
        }
    }
}

fn kill_and_wait(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn abs_string(path: &Path) -> String {
    fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ffs-fabric-host-{label}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Write a minimal valid ZIP archive containing the given entries (stored, uncompressed).
    fn write_stored_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for &(name, data) in entries {
            let offset = out.len() as u32;
            let name_bytes = name.as_bytes();
            let crc = crc32_simple(data);
            let len = data.len() as u32;

            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(data);

            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&len.to_le_bytes());
            central.extend_from_slice(&len.to_le_bytes());
            central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name_bytes);
        }

        let cd_offset = out.len() as u32;
        let cd_size = central.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());

        let mut f = fs::File::create(path).unwrap();
        f.write_all(&out).unwrap();
    }

    fn crc32_simple(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                if crc & 1 != 0 {
                    crc = (crc >> 1) ^ 0xedb8_8320;
                } else {
                    crc >>= 1;
                }
            }
        }
        !crc
    }

    #[test]
    fn should_spawn_skips_missing_empty_and_non_fabric_dirs() {
        let root = temp_dir("should-spawn");
        let missing = root.join("does-not-exist");
        assert!(!FabricHost::should_spawn(&missing));

        let empty = root.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(!FabricHost::should_spawn(&empty));

        let non_fabric = root.join("non-fabric");
        fs::create_dir_all(&non_fabric).unwrap();
        write_stored_zip(
            &non_fabric.join("paper-plugin.jar"),
            &[("plugin.yml", b"name: Demo\nversion: 1.0\nmain: demo.Main\n")],
        );
        assert!(!FabricHost::should_spawn(&non_fabric));

        let with_fabric = root.join("with-fabric");
        fs::create_dir_all(&with_fabric).unwrap();
        write_stored_zip(
            &with_fabric.join("demo-fabric.jar"),
            &[(
                "fabric.mod.json",
                br#"{"schemaVersion":1,"id":"demo_mod","version":"1.0.0"}"#,
            )],
        );
        assert!(FabricHost::should_spawn(&with_fabric));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn launch_args_reject_bridge_jar_on_classpath() {
        let root = temp_dir("cp-guard");
        let launcher = root.join("launcher.jar");
        let bridge = root.join("bridge.jar");
        let runtime = root.join("fabric-loader-0.20.1.jar");
        fs::write(&launcher, b"l").unwrap();
        fs::write(&bridge, b"b").unwrap();
        fs::write(&runtime, b"r").unwrap();

        let cfg = HostConfig::new(
            root.join("mods"),
            root.join("game"),
            launcher.clone(),
            bridge.clone(),
        );

        let ok = build_launch_args(&cfg, std::slice::from_ref(&runtime)).expect("valid cp");
        assert!(
            ok.args
                .contains(&"-XX:+UnlockDiagnosticVMOptions".to_owned())
        );
        assert!(ok.args.contains(&"-XX:-UseBASE64Intrinsics".to_owned()));
        assert!(ok.args.contains(&"-Dfabric.skipMcProvider=true".to_owned()));
        assert!(
            ok.args
                .contains(&"-Dfabric.runtimeMappingNamespace=official".to_owned())
        );
        assert!(
            ok.args
                .contains(&format!("-Dhorizon.fabric.bridgeDir={}", bridge.display()))
        );
        assert_eq!(ok.args.last().map(String::as_str), Some(MAIN_CLASS));

        let bad_err = build_launch_args(&cfg, &[runtime, bridge.clone()])
            .expect_err("bridge.jar on -cp must be rejected");
        assert!(matches!(bad_err, HostError::BridgeOnClasspath { .. }));

        let bad_launcher_cfg =
            HostConfig::new(root.join("mods"), root.join("game"), bridge.clone(), bridge);
        let bad_err2 = build_launch_args(&bad_launcher_cfg, &[])
            .expect_err("launcher == bridge must be rejected");
        assert!(matches!(bad_err2, HostError::BridgeOnClasspath { .. }));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mock_sidecar_full_lifecycle_and_crash_propagation() {
        let root = temp_dir("mock-ipc");
        let script = root.join("mock_bridge.py");
        fs::write(
            &script,
            r#"
import json, sys

def emit(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()

mode = sys.argv[1]
emit({"event": "ready", "params": {"protocol": 1, "java_version": "25.0.0", "loader_version": "0.20.1"}})

for raw in sys.stdin:
    req = json.loads(raw)
    rid = req["id"]
    method = req["method"]
    params = req.get("params", {})
    if method == "boot":
        emit({"event": "log", "params": {"level": "INFO", "logger": "mock", "message": "booting mock", "stream": "stdout"}})
        emit({"event": "mod_loaded", "params": {"id": "demo", "version": "1.0.0", "nested_count": 1}})
        emit({"event": "entrypoint", "params": {"stage": "server", "mod_id": "demo", "class": "demo.Main"}})
        emit({"id": rid, "ok": True, "result": {
            "loader_version": "0.20.1",
            "mc_version": "26.4.1",
            "mods": [{"id": "demo", "version": "1.0.0", "nested_count": 1}],
            "entrypoints_invoked": ["preLaunch", "main", "server"],
        }})
    elif method == "ping":
        if mode == "crash_on_ping":
            sys.stderr.write("fatal mock crash\n")
            sys.stderr.flush()
            sys.exit(42)
        emit({"id": rid, "ok": True, "result": {"seq": params["seq"], "uptime_ms": 12}})
    elif method == "call_test_hook":
        emit({"id": rid, "ok": True, "result": {"output": "mixin:" + params["input"], "mutated": True}})
    elif method == "shutdown":
        emit({"id": rid, "ok": True, "result": {"clean": True}})
        sys.exit(0)
    else:
        emit({"id": rid, "ok": False, "error": {"code": "unknown_method", "message": "unknown: " + method, "detail": None}})
"#,
        )
        .unwrap();

        let captured = Arc::new(Mutex::new(Vec::<String>::new()));
        let captured_cb = Arc::clone(&captured);
        let cb: EventCallback = Arc::new(move |ev| {
            if let BridgeEvent::Log(log) = ev {
                captured_cb.lock().unwrap().push(log.message.clone());
            }
        });

        let boot_params = BootParams {
            mc_version: "26.4.1".to_owned(),
            java_version: 25,
            mods_dir: root.display().to_string(),
            bridge_jar: root.join("bridge.jar").display().to_string(),
            game_dir: root.display().to_string(),
            side: "server".to_owned(),
            runtime_mapping_namespace: "official".to_owned(),
        };

        // Normal full lifecycle
        let child = Command::new("python3")
            .arg(&script)
            .arg("normal")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn python3 mock bridge");

        let mut host = FabricHost::from_child(
            child,
            Duration::from_secs(5),
            &boot_params,
            Duration::from_secs(5),
            Duration::from_secs(5),
            Duration::from_secs(5),
            200,
            Some(cb),
        )
        .expect("mock boot succeeds");

        assert_eq!(host.ready().protocol, 1);
        assert_eq!(host.boot_result().loader_version, "0.20.1");
        assert_eq!(host.boot_result().mods.len(), 1);

        let ping = host.ping(99).expect("ping succeeds");
        assert_eq!(ping.seq, 99);
        assert_eq!(ping.uptime_ms, 12);

        let hook = host.call_test_hook("hello").expect("hook succeeds");
        assert!(hook.mutated);
        assert_eq!(hook.output, "mixin:hello");

        let err = host
            .call_raw("does_not_exist", serde_json::json!({}))
            .expect_err("unknown method must error");
        assert!(matches!(
            err,
            HostError::Ipc(IpcError::Remote(ref e)) if e.code == "unknown_method"
        ));

        let logs = host.recent_logs();
        assert!(
            logs.iter()
                .any(|l| matches!(l, LogEntry::Structured(e) if e.message == "booting mock"))
        );
        assert!(
            captured
                .lock()
                .unwrap()
                .contains(&"booting mock".to_owned())
        );

        let shutdown = host.shutdown("test").expect("shutdown succeeds");
        assert!(shutdown.clean);

        // Crashed child fails pending call immediately instead of waiting for 30s timeout.
        let crash_child = Command::new("python3")
            .arg(&script)
            .arg("crash_on_ping")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn crashing mock bridge");

        let crash_host = FabricHost::from_child(
            crash_child,
            Duration::from_secs(5),
            &boot_params,
            Duration::from_secs(5),
            Duration::from_secs(30),
            Duration::from_secs(5),
            200,
            None,
        )
        .expect("crash mock boot succeeds");

        let started = Instant::now();
        let crash_err = crash_host
            .ping(1)
            .expect_err("ping on crashing child must fail");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "crash did not fail fast: {:?}",
            started.elapsed()
        );
        assert!(matches!(
            crash_err,
            HostError::Ipc(IpcError::Disconnected { .. })
        ));

        drop(crash_host);
        let _ = fs::remove_dir_all(&root);
    }

    /// Optional end-to-end test driving the real Java 25 Fabric bridge when both
    /// `FFS_JAVA_BRIDGE_DIR` (containing `launcher.jar`, `bridge.jar`, and optionally
    /// `mods/m0-test-mod.jar`) and `FFS_FABRIC_RUNTIME_DIR` (containing the 7 pinned runtime JARs)
    /// are provided in the environment.
    #[test]
    fn real_jvm_bridge_end_to_end_when_configured() {
        let (Some(bridge_dir), Some(runtime_dir)) = (
            std::env::var_os("FFS_JAVA_BRIDGE_DIR").map(PathBuf::from),
            std::env::var_os("FFS_FABRIC_RUNTIME_DIR").map(PathBuf::from),
        ) else {
            return;
        };

        let root = temp_dir("real-jvm");
        let mods_dir = root.join("mods");
        let game_dir = root.join("game");
        fs::create_dir_all(&mods_dir).unwrap();
        fs::create_dir_all(&game_dir).unwrap();

        let built_mod = bridge_dir.join("mods").join("m0-test-mod.jar");
        let expect_mutated = if built_mod.is_file() {
            fs::copy(&built_mod, mods_dir.join("m0-test-mod.jar")).unwrap();
            true
        } else {
            false
        };

        let java_bin = std::env::var_os("JAVA_HOME")
            .map(|h| PathBuf::from(h).join("bin").join("java"))
            .filter(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from("java"));

        let mut cfg = HostConfig::new(
            mods_dir.clone(),
            game_dir,
            bridge_dir.join("launcher.jar"),
            bridge_dir.join("bridge.jar"),
        );
        cfg.java_bin = java_bin;
        cfg.runtime_cache.runtime_override_dir = Some(runtime_dir);

        if expect_mutated {
            assert!(FabricHost::should_spawn(&mods_dir));
        }

        let mut host = FabricHost::start(cfg).expect("real JVM FabricHost boot succeeds");
        assert_eq!(host.ready().protocol, PROTOCOL_VERSION);
        assert_eq!(host.boot_result().loader_version, "0.20.1");
        assert_eq!(host.boot_result().mc_version, "26.4.1");

        let ping = host.ping(7).expect("ping succeeds");
        assert_eq!(ping.seq, 7);

        let hook = host.call_test_hook("hello-host").expect("hook succeeds");
        assert_eq!(hook.mutated, expect_mutated);
        if expect_mutated {
            assert_eq!(hook.output, "mixin[jij-ok]:bridge:hello-host");
        } else {
            assert_eq!(hook.output, "bridge:hello-host");
        }

        let logs = host.recent_logs();
        assert!(logs.iter().any(|l| matches!(
            l,
            LogEntry::Structured(e)
                if e.message.contains("Loading Minecraft 26.4.1 with Fabric Loader 0.20.1")
        )));

        let shutdown = host.shutdown("test").expect("graceful shutdown succeeds");
        assert!(shutdown.clean);
        let _ = fs::remove_dir_all(&root);
    }
}
