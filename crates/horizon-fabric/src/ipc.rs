//! Line-delimited UTF-8 JSON IPC protocol types and background-threaded client.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::process::{ChildStderr, ChildStdin, ChildStdout};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// M0 JSON IPC protocol version.
pub const PROTOCOL_VERSION: u32 = 1;

/// Default bounded capacity for the captured log ring tail.
pub const DEFAULT_LOG_RING_CAPACITY: usize = 200;

/// Maximum number of non-log events retained in memory for diagnostics/waiting.
const DEFAULT_EVENT_HISTORY_CAPACITY: usize = 256;

/// Error code returned for unrecognized RPC method names.
pub const ERR_UNKNOWN_METHOD: &str = "unknown_method";
/// Error code returned when the Fabric bridge fails to boot or is not booted.
pub const ERR_BOOT_FAILED: &str = "boot_failed";
/// Error code returned when mapping namespace or protocol version disagrees.
pub const ERR_PROTOCOL_MISMATCH: &str = "protocol_mismatch";
/// Error code returned when a request JSON envelope is malformed.
pub const ERR_INVALID_REQUEST: &str = "invalid_request";
/// Error code returned when a test hook invocation fails inside Knot.
pub const ERR_HOOK_FAILED: &str = "hook_failed";

/// Host -> Bridge JSON-RPC-like request envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcRequest {
    pub id: u64,
    pub method: String,
    pub params: Value,
}

/// Bridge -> Host JSON-RPC-like response envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcResponse {
    pub id: u64,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

/// Structured error payload carried in failed responses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcError {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub detail: Option<Value>,
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

/// Parameters for the `boot` RPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootParams {
    pub mc_version: String,
    pub java_version: u32,
    pub mods_dir: String,
    pub bridge_jar: String,
    pub game_dir: String,
    pub side: String,
    pub runtime_mapping_namespace: String,
}

/// Summary of a loaded mod reported by `boot` and `mod_loaded`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadedModInfo {
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub nested_count: u32,
}

/// Result returned by the `boot` RPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootResult {
    pub loader_version: String,
    pub mc_version: String,
    pub mods: Vec<LoadedModInfo>,
    pub entrypoints_invoked: Vec<String>,
}

/// Parameters for the `ping` RPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingParams {
    pub seq: u64,
}

/// Result returned by the `ping` RPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingResult {
    pub seq: u64,
    pub uptime_ms: u64,
}

/// Parameters for the `call_test_hook` RPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallTestHookParams {
    pub input: String,
}

/// Result returned by the `call_test_hook` RPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallTestHookResult {
    pub output: String,
    pub mutated: bool,
}

/// Parameters for the `shutdown` RPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShutdownParams {
    pub reason: String,
    pub timeout_ms: u64,
}

/// Result returned by the `shutdown` RPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShutdownResult {
    pub clean: bool,
}

/// Startup event emitted by the bridge before waiting for `boot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadyEvent {
    pub protocol: u32,
    pub java_version: String,
    pub loader_version: String,
}

/// Structured log event emitted over the JSON IPC channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEvent {
    pub level: String,
    pub logger: String,
    pub message: String,
    pub stream: String,
}

/// Entrypoint invocation notification emitted by the bridge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntrypointEvent {
    pub stage: String,
    pub mod_id: String,
    pub class: String,
}

/// Fatal bridge error notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FatalEvent {
    pub message: String,
    pub stack: String,
}

/// Parsed Bridge -> Host event envelope.
#[derive(Debug, Clone, PartialEq)]
pub enum BridgeEvent {
    Ready(ReadyEvent),
    Log(LogEvent),
    ModLoaded(LoadedModInfo),
    Entrypoint(EntrypointEvent),
    Fatal(FatalEvent),
    Unknown { event: String, params: Value },
}

impl BridgeEvent {
    /// Event name matching the wire envelope `"event"` field.
    pub fn name(&self) -> &str {
        match self {
            Self::Ready(_) => "ready",
            Self::Log(_) => "log",
            Self::ModLoaded(_) => "mod_loaded",
            Self::Entrypoint(_) => "entrypoint",
            Self::Fatal(_) => "fatal",
            Self::Unknown { event, .. } => event.as_str(),
        }
    }

    fn from_wire(event: String, params: Value) -> Result<Self, serde_json::Error> {
        Ok(match event.as_str() {
            "ready" => Self::Ready(serde_json::from_value(params)?),
            "log" => Self::Log(serde_json::from_value(params)?),
            "mod_loaded" => Self::ModLoaded(serde_json::from_value(params)?),
            "entrypoint" => Self::Entrypoint(serde_json::from_value(params)?),
            "fatal" => Self::Fatal(serde_json::from_value(params)?),
            _ => Self::Unknown { event, params },
        })
    }
}

/// A line stored in the bounded log ring tail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogEntry {
    /// Structured `log` event emitted on the IPC stdout stream.
    Structured(LogEvent),
    /// Raw diagnostic line captured from the child's stderr pipe.
    Stderr(String),
    /// Unexpected non-JSON or malformed line seen on stdout.
    MalformedStdout(String),
}

/// Optional callback invoked outside internal IPC locks whenever an event arrives.
pub type EventCallback = Arc<dyn Fn(&BridgeEvent) + Send + Sync>;

/// Errors returned by IPC calls or event waits.
#[derive(Debug)]
pub enum IpcError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Remote(RpcError),
    Timeout { method: String, timeout: Duration },
    EventTimeout { event: String, timeout: Duration },
    Disconnected { reason: String },
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "IPC I/O error: {e}"),
            Self::Json(e) => write!(f, "IPC JSON error: {e}"),
            Self::Remote(e) => write!(f, "bridge RPC error ({e})"),
            Self::Timeout { method, timeout } => {
                write!(f, "IPC call `{method}` timed out after {timeout:?}")
            }
            Self::EventTimeout { event, timeout } => {
                write!(f, "timed out waiting for event `{event}` after {timeout:?}")
            }
            Self::Disconnected { reason } => write!(f, "IPC channel disconnected: {reason}"),
        }
    }
}

impl std::error::Error for IpcError {}

impl From<std::io::Error> for IpcError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for IpcError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

type PendingSender = mpsc::Sender<Result<Value, IpcError>>;

struct IpcState {
    pending: HashMap<u64, PendingSender>,
    ready: Option<ReadyEvent>,
    events: VecDeque<BridgeEvent>,
    logs: VecDeque<LogEntry>,
    log_capacity: usize,
    disconnected: Option<String>,
}

impl IpcState {
    fn push_log(&mut self, entry: LogEntry) {
        if self.log_capacity == 0 {
            return;
        }
        if self.logs.len() == self.log_capacity {
            self.logs.pop_front();
        }
        self.logs.push_back(entry);
    }

    fn push_event(&mut self, event: BridgeEvent) {
        if self.events.len() == DEFAULT_EVENT_HISTORY_CAPACITY {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    fn mark_disconnected(&mut self, reason: String) {
        if self.disconnected.is_none() {
            self.disconnected = Some(reason.clone());
        }
        for (_, tx) in self.pending.drain() {
            let _ = tx.send(Err(IpcError::Disconnected {
                reason: reason.clone(),
            }));
        }
    }
}

struct Shared {
    state: Mutex<IpcState>,
    notify: Condvar,
}

/// Line-delimited JSON IPC client attached to a running child process.
pub struct IpcClient {
    stdin: Mutex<ChildStdin>,
    next_id: AtomicU64,
    shared: Arc<Shared>,
    stdout_thread: Mutex<Option<JoinHandle<()>>>,
    stderr_thread: Mutex<Option<JoinHandle<()>>>,
}

impl IpcClient {
    /// Wrap child stdio pipes and spawn background reader threads for stdout and stderr.
    pub fn new(
        stdin: ChildStdin,
        stdout: ChildStdout,
        stderr: ChildStderr,
        log_capacity: usize,
        on_event: Option<EventCallback>,
    ) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(IpcState {
                pending: HashMap::new(),
                ready: None,
                events: VecDeque::new(),
                logs: VecDeque::with_capacity(log_capacity.min(256)),
                log_capacity,
                disconnected: None,
            }),
            notify: Condvar::new(),
        });

        let stdout_shared = Arc::clone(&shared);
        let stdout_cb = on_event.clone();
        let stdout_thread = thread::Builder::new()
            .name("fabric-ipc-stdout".into())
            .spawn(move || read_stdout_loop(stdout, stdout_shared, stdout_cb))
            .expect("spawn fabric stdout reader thread");

        let stderr_shared = Arc::clone(&shared);
        let stderr_thread = thread::Builder::new()
            .name("fabric-ipc-stderr".into())
            .spawn(move || read_stderr_loop(stderr, stderr_shared))
            .expect("spawn fabric stderr reader thread");

        Self {
            stdin: Mutex::new(stdin),
            next_id: AtomicU64::new(1),
            shared,
            stdout_thread: Mutex::new(Some(stdout_thread)),
            stderr_thread: Mutex::new(Some(stderr_thread)),
        }
    }

    /// Send a typed request and wait up to `timeout` for its matching response.
    pub fn call<P: Serialize, R: DeserializeOwned>(
        &self,
        method: &str,
        params: &P,
        timeout: Duration,
    ) -> Result<R, IpcError> {
        let value = serde_json::to_value(params)?;
        let result = self.call_raw(method, value, timeout)?;
        Ok(serde_json::from_value(result)?)
    }

    /// Send a raw JSON request and wait up to `timeout` for its matching response.
    pub fn call_raw(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, IpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();

        {
            let mut state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(reason) = &state.disconnected {
                return Err(IpcError::Disconnected {
                    reason: reason.clone(),
                });
            }
            state.pending.insert(id, tx);
        }

        let req = RpcRequest {
            id,
            method: method.to_owned(),
            params,
        };
        let mut line = match serde_json::to_vec(&req) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.remove_pending(id);
                return Err(IpcError::Json(err));
            }
        };
        line.push(b'\n');

        let write_result = {
            let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
            stdin.write_all(&line).and_then(|()| stdin.flush())
        };
        if let Err(err) = write_result {
            self.remove_pending(id);
            return Err(IpcError::Io(err));
        }

        match rx.recv_timeout(timeout) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.remove_pending(id);
                Err(IpcError::Timeout {
                    method: method.to_owned(),
                    timeout,
                })
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                self.remove_pending(id);
                let reason = self.disconnect_reason().unwrap_or_else(|| "eof".to_owned());
                Err(IpcError::Disconnected { reason })
            }
        }
    }

    /// Wait for the initial `ready` event from the bridge (reads the dedicated `ready` slot so
    /// high event volume cannot evict it).
    pub fn wait_ready(&self, timeout: Duration) -> Result<ReadyEvent, IpcError> {
        let deadline = Instant::now() + timeout;
        let mut state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(ready) = &state.ready {
                return Ok(ready.clone());
            }
            if let Some(reason) = &state.disconnected {
                return Err(IpcError::Disconnected {
                    reason: reason.clone(),
                });
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(IpcError::EventTimeout {
                    event: "ready".to_owned(),
                    timeout,
                });
            }
            let (guard, wait_res) = self
                .shared
                .notify
                .wait_timeout(state, remaining)
                .unwrap_or_else(|e| e.into_inner());
            state = guard;
            if wait_res.timed_out() {
                if let Some(ready) = &state.ready {
                    return Ok(ready.clone());
                }
                if let Some(reason) = &state.disconnected {
                    return Err(IpcError::Disconnected {
                        reason: reason.clone(),
                    });
                }
                return Err(IpcError::EventTimeout {
                    event: "ready".to_owned(),
                    timeout,
                });
            }
        }
    }

    /// Wait until an event with the given name has been received (checks already-buffered events
    /// first so fast startup events like `ready` are never missed).
    pub fn wait_event(&self, event_name: &str, timeout: Duration) -> Result<BridgeEvent, IpcError> {
        if event_name == "ready" {
            return self.wait_ready(timeout).map(BridgeEvent::Ready);
        }
        let deadline = Instant::now() + timeout;
        let mut state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(ev) = state.events.iter().find(|e| e.name() == event_name) {
                return Ok(ev.clone());
            }
            if let Some(reason) = &state.disconnected {
                return Err(IpcError::Disconnected {
                    reason: reason.clone(),
                });
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(IpcError::EventTimeout {
                    event: event_name.to_owned(),
                    timeout,
                });
            }
            let (guard, wait_res) = self
                .shared
                .notify
                .wait_timeout(state, remaining)
                .unwrap_or_else(|e| e.into_inner());
            state = guard;
            if wait_res.timed_out() {
                if let Some(ev) = state.events.iter().find(|e| e.name() == event_name) {
                    return Ok(ev.clone());
                }
                if let Some(reason) = &state.disconnected {
                    return Err(IpcError::Disconnected {
                        reason: reason.clone(),
                    });
                }
                return Err(IpcError::EventTimeout {
                    event: event_name.to_owned(),
                    timeout,
                });
            }
        }
    }

    /// Snapshot the bounded log ring tail.
    pub fn recent_logs(&self) -> Vec<LogEntry> {
        let state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        state.logs.iter().cloned().collect()
    }

    /// Snapshot retained non-log bridge events.
    pub fn recent_events(&self) -> Vec<BridgeEvent> {
        let state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        state.events.iter().cloned().collect()
    }

    /// Return `true` if stdout closed or encountered a fatal read error.
    pub fn is_disconnected(&self) -> bool {
        let state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        state.disconnected.is_some()
    }

    /// Join background reader threads after the child process has exited.
    pub fn join_readers(&self) {
        if let Some(handle) = self
            .stdout_thread
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let _ = handle.join();
        }
        if let Some(handle) = self
            .stderr_thread
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let _ = handle.join();
        }
    }

    fn remove_pending(&self, id: u64) {
        let mut state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        state.pending.remove(&id);
    }

    fn disconnect_reason(&self) -> Option<String> {
        let state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        state.disconnected.clone()
    }
}

fn read_stdout_loop(stdout: ChildStdout, shared: Arc<Shared>, on_event: Option<EventCallback>) {
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let disconnect_reason = loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break "stdout closed (eof)".to_owned(),
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                handle_stdout_line(trimmed, &shared, on_event.as_ref());
            }
            Err(err) => break format!("stdout read error: {err}"),
        }
    };

    let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
    state.mark_disconnected(disconnect_reason);
    shared.notify.notify_all();
}

fn handle_stdout_line(line: &str, shared: &Arc<Shared>, on_event: Option<&EventCallback>) {
    let value: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            state.push_log(LogEntry::MalformedStdout(line.to_owned()));
            return;
        }
    };

    let Some(obj) = value.as_object() else {
        let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
        state.push_log(LogEntry::MalformedStdout(line.to_owned()));
        return;
    };

    if obj.contains_key("id") {
        let resp: RpcResponse = match serde_json::from_value(value) {
            Ok(r) => r,
            Err(_) => {
                let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                state.push_log(LogEntry::MalformedStdout(line.to_owned()));
                return;
            }
        };
        let sender = {
            let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            state.pending.remove(&resp.id)
        };
        if let Some(tx) = sender {
            let outcome = if resp.ok {
                Ok(resp.result.unwrap_or(Value::Null))
            } else {
                Err(IpcError::Remote(resp.error.unwrap_or(RpcError {
                    code: "unknown_error".to_owned(),
                    message: "bridge returned ok=false without error object".to_owned(),
                    detail: None,
                })))
            };
            let _ = tx.send(outcome);
        }
        return;
    }

    if let Some(event_name) = obj.get("event").and_then(Value::as_str) {
        let params = obj
            .get("params")
            .cloned()
            .unwrap_or(Value::Object(serde_json::Map::new()));
        let event = match BridgeEvent::from_wire(event_name.to_owned(), params) {
            Ok(ev) => ev,
            Err(_) => {
                let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                state.push_log(LogEntry::MalformedStdout(line.to_owned()));
                return;
            }
        };

        {
            let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            match &event {
                BridgeEvent::Log(log) => state.push_log(LogEntry::Structured(log.clone())),
                BridgeEvent::Ready(ready) => {
                    state.ready = Some(ready.clone());
                    state.push_event(event.clone());
                    shared.notify.notify_all();
                }
                _ => {
                    state.push_event(event.clone());
                    shared.notify.notify_all();
                }
            }
        }
        if let Some(cb) = on_event {
            cb(&event);
        }
        return;
    }

    let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
    state.push_log(LogEntry::MalformedStdout(line.to_owned()));
}

fn read_stderr_loop(stderr: ChildStderr, shared: Arc<Shared>) {
    let mut reader = BufReader::new(stderr);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let trimmed = line.trim_end_matches(['\r', '\n']);
                let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                state.push_log(LogEntry::Stderr(trimmed.to_owned()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_and_response_envelope_round_trip() {
        let req = RpcRequest {
            id: 7,
            method: "ping".to_owned(),
            params: serde_json::to_value(PingParams { seq: 42 }).unwrap(),
        };
        let encoded = serde_json::to_string(&req).unwrap();
        let decoded: RpcRequest = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, req);

        let ok_resp = RpcResponse {
            id: 7,
            ok: true,
            result: Some(
                serde_json::to_value(PingResult {
                    seq: 42,
                    uptime_ms: 9,
                })
                .unwrap(),
            ),
            error: None,
        };
        let decoded_ok: RpcResponse =
            serde_json::from_str(&serde_json::to_string(&ok_resp).unwrap()).unwrap();
        assert_eq!(decoded_ok, ok_resp);

        let err_resp = RpcResponse {
            id: 8,
            ok: false,
            result: None,
            error: Some(RpcError {
                code: ERR_UNKNOWN_METHOD.to_owned(),
                message: "nope".to_owned(),
                detail: None,
            }),
        };
        let decoded_err: RpcResponse =
            serde_json::from_str(&serde_json::to_string(&err_resp).unwrap()).unwrap();
        assert_eq!(decoded_err, err_resp);
    }

    #[test]
    fn bridge_event_wire_parsing() {
        let ready = BridgeEvent::from_wire(
            "ready".to_owned(),
            serde_json::json!({
                "protocol": 1,
                "java_version": "25.0.5",
                "loader_version": "0.20.1"
            }),
        )
        .unwrap();
        assert!(matches!(
            ready,
            BridgeEvent::Ready(ReadyEvent { protocol: 1, .. })
        ));

        let log = BridgeEvent::from_wire(
            "log".to_owned(),
            serde_json::json!({
                "level": "INFO",
                "logger": "FabricLoader",
                "message": "Loading Minecraft 26.4.1 with Fabric Loader 0.20.1",
                "stream": "jul"
            }),
        )
        .unwrap();
        assert!(matches!(log, BridgeEvent::Log(LogEvent { .. })));

        let mod_ev = BridgeEvent::from_wire(
            "mod_loaded".to_owned(),
            serde_json::json!({"id": "example_mod", "version": "1.0.0", "nested_count": 2}),
        )
        .unwrap();
        assert!(matches!(
            mod_ev,
            BridgeEvent::ModLoaded(LoadedModInfo {
                nested_count: 2,
                ..
            })
        ));

        let ep = BridgeEvent::from_wire(
            "entrypoint".to_owned(),
            serde_json::json!({"stage": "server", "mod_id": "example_mod", "class": "pkg.Main"}),
        )
        .unwrap();
        assert!(matches!(ep, BridgeEvent::Entrypoint(_)));

        let fatal = BridgeEvent::from_wire(
            "fatal".to_owned(),
            serde_json::json!({"message": "boom", "stack": "trace"}),
        )
        .unwrap();
        assert!(matches!(fatal, BridgeEvent::Fatal(_)));
    }

    #[test]
    fn ready_event_survives_event_ring_eviction() {
        let shared = Arc::new(Shared {
            state: Mutex::new(IpcState {
                pending: HashMap::new(),
                ready: None,
                events: VecDeque::new(),
                logs: VecDeque::new(),
                log_capacity: 10,
                disconnected: None,
            }),
            notify: Condvar::new(),
        });

        handle_stdout_line(
            r#"{"event":"ready","params":{"protocol":1,"java_version":"25.0.5","loader_version":"0.20.1"}}"#,
            &shared,
            None,
        );
        for i in 0..(DEFAULT_EVENT_HISTORY_CAPACITY + 50) {
            let line = format!(
                r#"{{"event":"mod_loaded","params":{{"id":"mod_{i}","version":"1.0.0","nested_count":0}}}}"#
            );
            handle_stdout_line(&line, &shared, None);
        }

        let state = shared.state.lock().unwrap();
        assert!(
            !state
                .events
                .iter()
                .any(|e| matches!(e, BridgeEvent::Ready(_))),
            "ready should have rolled off the bounded event ring"
        );
        assert_eq!(
            state.ready,
            Some(ReadyEvent {
                protocol: 1,
                java_version: "25.0.5".to_owned(),
                loader_version: "0.20.1".to_owned(),
            })
        );
    }
}
