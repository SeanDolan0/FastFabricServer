//! Length-prefixed Protobuf IPC schema types, binary framing, and re-entrancy / deadline guards
//! matching `proto/fabric_bridge.proto` (`package fastfabric.bridge.v1`).
//!
//! Uses the workspace-pinned `prost` crate directly with zero build-time `protoc` dependency;
//! unit tests cross-verify wire compatibility against `protoc --encode` / `--decode` when present.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{ChildStderr, ChildStdin, ChildStdout};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use prost::{Enumeration, Message, Oneof};

use crate::ipc::{
    BridgeEvent, EntrypointEvent as JsonEntrypointEvent, EventCallback,
    FatalEvent as JsonFatalEvent, IpcError, LoadedModInfo, LogEntry, LogEvent as JsonLogEvent,
    ReadyEvent as JsonReadyEvent, RpcError,
};

/// Current M1 Protobuf IPC protocol version.
pub const PROTO_IPC_VERSION: u32 = 1;

/// Maximum permitted length of a single length-prefixed Protobuf IPC frame (16 MiB).
pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

thread_local! {
    static CALLBACK_DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// RAII guard marking execution inside an IPC event/log callback.
///
/// While active on the current thread, [`ensure_not_reentrant`] rejects synchronous nested IPC
/// calls so callbacks cannot deadlock the reader thread.
pub struct CallbackGuard {
    _private: (),
}

impl Drop for CallbackGuard {
    fn drop(&mut self) {
        CALLBACK_DEPTH.with(|depth| {
            let current = depth.get();
            depth.set(current.saturating_sub(1));
        });
    }
}

/// Enter an event/log callback scope on the current thread.
pub fn enter_callback() -> CallbackGuard {
    CALLBACK_DEPTH.with(|depth| depth.set(depth.get().saturating_add(1)));
    CallbackGuard { _private: () }
}

/// Returns `true` if the current thread is executing inside an IPC callback scope.
pub fn in_callback() -> bool {
    CALLBACK_DEPTH.with(Cell::get) > 0
}

/// Reject synchronous IPC calls issued from inside an IPC event/log callback.
pub fn ensure_not_reentrant(method: &str) -> Result<(), ProtoIpcError> {
    if in_callback() {
        return Err(ProtoIpcError::ReentrantCall {
            method: method.to_owned(),
        });
    }
    Ok(())
}

/// Compute remaining time until `deadline`, returning [`ProtoIpcError::Timeout`] if expired.
pub fn check_deadline(deadline: Instant, method: &str) -> Result<Duration, ProtoIpcError> {
    let now = Instant::now();
    if now >= deadline {
        return Err(ProtoIpcError::Timeout {
            method: method.to_owned(),
        });
    }
    Ok(deadline.duration_since(now))
}

/// Errors produced by Protobuf framing, decoding, re-entrancy guards, or deadlines.
#[derive(Debug)]
pub enum ProtoIpcError {
    Io(io::Error),
    Encode(prost::EncodeError),
    Decode(prost::DecodeError),
    FrameTooLarge { len: usize, max: usize },
    TruncatedFrame { expected: usize, got: usize },
    TrailingBytes { remaining: usize },
    ReentrantCall { method: String },
    Timeout { method: String },
}

impl fmt::Display for ProtoIpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "proto IPC I/O error: {e}"),
            Self::Encode(e) => write!(f, "proto encode error: {e}"),
            Self::Decode(e) => write!(f, "proto decode error: {e}"),
            Self::FrameTooLarge { len, max } => {
                write!(f, "proto frame length {len} exceeds maximum {max} bytes")
            }
            Self::TruncatedFrame { expected, got } => {
                write!(
                    f,
                    "truncated proto frame: expected {expected} bytes, got {got}"
                )
            }
            Self::TrailingBytes { remaining } => {
                write!(f, "unexpected {remaining} trailing bytes after proto frame")
            }
            Self::ReentrantCall { method } => write!(
                f,
                "re-entrant synchronous IPC call `{method}` is forbidden inside an event callback"
            ),
            Self::Timeout { method } => write!(f, "proto IPC call `{method}` deadline expired"),
        }
    }
}

impl std::error::Error for ProtoIpcError {}

impl From<io::Error> for ProtoIpcError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<prost::EncodeError> for ProtoIpcError {
    fn from(value: prost::EncodeError) -> Self {
        Self::Encode(value)
    }
}

impl From<prost::DecodeError> for ProtoIpcError {
    fn from(value: prost::DecodeError) -> Self {
        Self::Decode(value)
    }
}

// --- Protobuf message definitions matching `proto/fabric_bridge.proto` tag-for-tag ---

#[derive(Clone, PartialEq, Message)]
pub struct Envelope {
    #[prost(uint64, tag = "1")]
    pub id: u64,
    #[prost(oneof = "EnvelopeBody", tags = "2, 3, 4")]
    pub body: Option<EnvelopeBody>,
}

#[derive(Clone, PartialEq, Oneof)]
pub enum EnvelopeBody {
    #[prost(message, tag = "2")]
    Request(Request),
    #[prost(message, tag = "3")]
    Response(Response),
    #[prost(message, tag = "4")]
    Event(Event),
}

#[derive(Clone, PartialEq, Message)]
pub struct Error {
    #[prost(string, tag = "1")]
    pub code: String,
    #[prost(string, tag = "2")]
    pub message: String,
    #[prost(string, tag = "3")]
    pub detail_json: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct Request {
    #[prost(oneof = "RequestPayload", tags = "1, 2, 3, 4, 5, 6, 7")]
    pub payload: Option<RequestPayload>,
}

#[derive(Clone, PartialEq, Oneof)]
pub enum RequestPayload {
    #[prost(message, tag = "1")]
    Boot(BootRequest),
    #[prost(message, tag = "2")]
    Ping(PingRequest),
    #[prost(message, tag = "3")]
    CallTestHook(CallTestHookRequest),
    #[prost(message, tag = "4")]
    Shutdown(ShutdownRequest),
    #[prost(message, tag = "5")]
    CommandExecute(CommandExecuteRequest),
    #[prost(message, tag = "6")]
    RegistryQuery(RegistryQueryRequest),
    #[prost(message, tag = "7")]
    PayloadFrame(PayloadFrame),
}

#[derive(Clone, PartialEq, Message)]
pub struct Response {
    #[prost(bool, tag = "1")]
    pub ok: bool,
    #[prost(message, optional, tag = "2")]
    pub error: Option<Error>,
    #[prost(oneof = "ResponsePayload", tags = "3, 4, 5, 6, 7, 8, 9")]
    pub payload: Option<ResponsePayload>,
}

#[derive(Clone, PartialEq, Oneof)]
pub enum ResponsePayload {
    #[prost(message, tag = "3")]
    Boot(BootResponse),
    #[prost(message, tag = "4")]
    Ping(PingResponse),
    #[prost(message, tag = "5")]
    CallTestHook(CallTestHookResponse),
    #[prost(message, tag = "6")]
    Shutdown(ShutdownResponse),
    #[prost(message, tag = "7")]
    CommandExecute(CommandExecuteResponse),
    #[prost(message, tag = "8")]
    RegistryQuery(RegistryQueryResponse),
    #[prost(message, tag = "9")]
    PayloadFrame(PayloadFrame),
}

#[derive(Clone, PartialEq, Message)]
pub struct Event {
    #[prost(oneof = "EventPayload", tags = "1, 2, 3, 4, 5, 6, 7")]
    pub payload: Option<EventPayload>,
}

#[derive(Clone, PartialEq, Oneof)]
pub enum EventPayload {
    #[prost(message, tag = "1")]
    Ready(ReadyEvent),
    #[prost(message, tag = "2")]
    Log(LogEvent),
    #[prost(message, tag = "3")]
    ModLoaded(ModLoadedEvent),
    #[prost(message, tag = "4")]
    Entrypoint(EntrypointEvent),
    #[prost(message, tag = "5")]
    Fatal(FatalEvent),
    #[prost(message, tag = "6")]
    Player(PlayerEvent),
    #[prost(message, tag = "7")]
    PayloadFrame(PayloadFrame),
}

#[derive(Clone, PartialEq, Message)]
pub struct ReadyEvent {
    #[prost(uint32, tag = "1")]
    pub protocol: u32,
    #[prost(string, tag = "2")]
    pub java_version: String,
    #[prost(string, tag = "3")]
    pub loader_version: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct BootRequest {
    #[prost(string, tag = "1")]
    pub mc_version: String,
    #[prost(uint32, tag = "2")]
    pub java_version: u32,
    #[prost(string, tag = "3")]
    pub mods_dir: String,
    #[prost(string, tag = "4")]
    pub bridge_jar: String,
    #[prost(string, tag = "5")]
    pub game_dir: String,
    #[prost(string, tag = "6")]
    pub side: String,
    #[prost(string, tag = "7")]
    pub runtime_mapping_namespace: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct LoadedMod {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub version: String,
    #[prost(uint32, tag = "3")]
    pub nested_count: u32,
}

#[derive(Clone, PartialEq, Message)]
pub struct BootResponse {
    #[prost(string, tag = "1")]
    pub loader_version: String,
    #[prost(string, tag = "2")]
    pub mc_version: String,
    #[prost(message, repeated, tag = "3")]
    pub mods: Vec<LoadedMod>,
    #[prost(string, repeated, tag = "4")]
    pub entrypoints_invoked: Vec<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct PingRequest {
    #[prost(uint64, tag = "1")]
    pub seq: u64,
}

#[derive(Clone, PartialEq, Message)]
pub struct PingResponse {
    #[prost(uint64, tag = "1")]
    pub seq: u64,
    #[prost(uint64, tag = "2")]
    pub uptime_ms: u64,
}

#[derive(Clone, PartialEq, Message)]
pub struct CallTestHookRequest {
    #[prost(string, tag = "1")]
    pub input: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct CallTestHookResponse {
    #[prost(string, tag = "1")]
    pub output: String,
    #[prost(bool, tag = "2")]
    pub mutated: bool,
}

#[derive(Clone, PartialEq, Message)]
pub struct ShutdownRequest {
    #[prost(string, tag = "1")]
    pub reason: String,
    #[prost(uint64, tag = "2")]
    pub timeout_ms: u64,
}

#[derive(Clone, PartialEq, Message)]
pub struct ShutdownResponse {
    #[prost(bool, tag = "1")]
    pub clean: bool,
}

#[derive(Clone, PartialEq, Message)]
pub struct LogEvent {
    #[prost(string, tag = "1")]
    pub level: String,
    #[prost(string, tag = "2")]
    pub logger: String,
    #[prost(string, tag = "3")]
    pub message: String,
    #[prost(string, tag = "4")]
    pub stream: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct ModLoadedEvent {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub version: String,
    #[prost(uint32, tag = "3")]
    pub nested_count: u32,
}

#[derive(Clone, PartialEq, Message)]
pub struct EntrypointEvent {
    #[prost(string, tag = "1")]
    pub stage: String,
    #[prost(string, tag = "2")]
    pub mod_id: String,
    #[prost(string, tag = "3")]
    pub class_name: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct FatalEvent {
    #[prost(string, tag = "1")]
    pub message: String,
    #[prost(string, tag = "2")]
    pub stack: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct CommandExecuteRequest {
    #[prost(string, tag = "1")]
    pub command: String,
    #[prost(string, tag = "2")]
    pub sender_uuid: String,
    #[prost(string, tag = "3")]
    pub sender_name: String,
    #[prost(uint32, tag = "4")]
    pub permission_level: u32,
}

#[derive(Clone, PartialEq, Message)]
pub struct CommandExecuteResponse {
    #[prost(bool, tag = "1")]
    pub handled: bool,
    #[prost(int32, tag = "2")]
    pub result_code: i32,
    #[prost(string, repeated, tag = "3")]
    pub feedback: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Enumeration)]
#[repr(i32)]
pub enum PlayerEventKind {
    Unspecified = 0,
    Join = 1,
    Leave = 2,
    Respawn = 3,
    DimensionChange = 4,
}

#[derive(Clone, PartialEq, Message)]
pub struct PlayerEvent {
    #[prost(enumeration = "PlayerEventKind", tag = "1")]
    pub kind: i32,
    #[prost(string, tag = "2")]
    pub uuid: String,
    #[prost(string, tag = "3")]
    pub name: String,
    #[prost(string, tag = "4")]
    pub dimension: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct RegistryQueryRequest {
    #[prost(string, tag = "1")]
    pub registry_key: String,
    #[prost(string, tag = "2")]
    pub entry_id: String,
    #[prost(int32, tag = "3")]
    pub raw_id: i32,
    #[prost(bool, tag = "4")]
    pub list_all: bool,
}

#[derive(Clone, PartialEq, Message)]
pub struct RegistryEntry {
    #[prost(int32, tag = "1")]
    pub raw_id: i32,
    #[prost(string, tag = "2")]
    pub id: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct RegistryQueryResponse {
    #[prost(string, tag = "1")]
    pub registry_key: String,
    #[prost(uint32, tag = "2")]
    pub attributes: u32,
    #[prost(message, repeated, tag = "3")]
    pub entries: Vec<RegistryEntry>,
}

#[derive(Clone, PartialEq, Message)]
pub struct PayloadFrame {
    #[prost(string, tag = "1")]
    pub channel: String,
    #[prost(string, tag = "2")]
    pub phase: String,
    #[prost(string, tag = "3")]
    pub connection_id: String,
    #[prost(bytes = "vec", tag = "4")]
    pub data: Vec<u8>,
    #[prost(bool, tag = "5")]
    pub serverbound: bool,
}

// --- Length-prefixed framing (`u32` big-endian length + protobuf bytes) ---

/// Encode `envelope` into a single length-prefixed frame buffer (`u32` BE + payload).
pub fn encode_frame_bytes(envelope: &Envelope) -> Result<Vec<u8>, ProtoIpcError> {
    let payload_len = envelope.encoded_len();
    if payload_len > MAX_FRAME_BYTES {
        return Err(ProtoIpcError::FrameTooLarge {
            len: payload_len,
            max: MAX_FRAME_BYTES,
        });
    }
    let mut buf = Vec::with_capacity(4 + payload_len);
    buf.extend_from_slice(&(payload_len as u32).to_be_bytes());
    envelope.encode(&mut buf)?;
    Ok(buf)
}

/// Decode exactly one length-prefixed frame from `bytes`, rejecting trailing data.
pub fn decode_frame_bytes(bytes: &[u8]) -> Result<Envelope, ProtoIpcError> {
    if bytes.len() < 4 {
        return Err(ProtoIpcError::TruncatedFrame {
            expected: 4,
            got: bytes.len(),
        });
    }
    let len = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(ProtoIpcError::FrameTooLarge {
            len,
            max: MAX_FRAME_BYTES,
        });
    }
    let body = &bytes[4..];
    if body.len() < len {
        return Err(ProtoIpcError::TruncatedFrame {
            expected: len,
            got: body.len(),
        });
    }
    if body.len() > len {
        return Err(ProtoIpcError::TrailingBytes {
            remaining: body.len() - len,
        });
    }
    Ok(Envelope::decode(body)?)
}

/// Write a single length-prefixed Protobuf envelope and flush the writer.
pub fn write_frame<W: Write>(writer: &mut W, envelope: &Envelope) -> Result<(), ProtoIpcError> {
    let frame = encode_frame_bytes(envelope)?;
    writer.write_all(&frame)?;
    writer.flush()?;
    Ok(())
}

/// Read the next length-prefixed Protobuf envelope from `reader`.
///
/// Returns `Ok(None)` on clean EOF before the 4-byte length prefix.
pub fn read_frame<R: Read>(reader: &mut R) -> Result<Option<Envelope>, ProtoIpcError> {
    let mut header = [0u8; 4];
    let mut header_read = 0usize;
    while header_read < 4 {
        match reader.read(&mut header[header_read..]) {
            Ok(0) => {
                if header_read == 0 {
                    return Ok(None);
                }
                return Err(ProtoIpcError::TruncatedFrame {
                    expected: 4,
                    got: header_read,
                });
            }
            Ok(n) => header_read += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(ProtoIpcError::Io(e)),
        }
    }

    let len = u32::from_be_bytes(header) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(ProtoIpcError::FrameTooLarge {
            len,
            max: MAX_FRAME_BYTES,
        });
    }

    let mut body = vec![0u8; len];
    let mut body_read = 0usize;
    while body_read < len {
        match reader.read(&mut body[body_read..]) {
            Ok(0) => {
                return Err(ProtoIpcError::TruncatedFrame {
                    expected: len,
                    got: body_read,
                });
            }
            Ok(n) => body_read += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(ProtoIpcError::Io(e)),
        }
    }

    Ok(Some(Envelope::decode(body.as_slice())?))
}

// --- Threaded binary Protobuf IPC client ---

const DEFAULT_PROTO_EVENT_HISTORY_CAPACITY: usize = 256;

type PendingProtoSender = mpsc::Sender<Result<Response, IpcError>>;

struct ProtoIpcState {
    pending: HashMap<u64, PendingProtoSender>,
    ready: Option<JsonReadyEvent>,
    events: VecDeque<BridgeEvent>,
    logs: VecDeque<LogEntry>,
    log_capacity: usize,
    disconnected: Option<String>,
}

impl ProtoIpcState {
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
        if self.events.len() == DEFAULT_PROTO_EVENT_HISTORY_CAPACITY {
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

struct ProtoShared {
    state: Mutex<ProtoIpcState>,
    notify: Condvar,
}

/// Binary length-prefixed Protobuf IPC client attached to a running sidecar child process.
pub struct ProtoIpcClient {
    stdin: Mutex<ChildStdin>,
    next_id: AtomicU64,
    shared: Arc<ProtoShared>,
    stdout_thread: Mutex<Option<JoinHandle<()>>>,
    stderr_thread: Mutex<Option<JoinHandle<()>>>,
}

impl ProtoIpcClient {
    /// Wrap child stdio pipes and spawn background reader threads for binary stdout and raw stderr.
    pub fn new(
        stdin: ChildStdin,
        stdout: ChildStdout,
        stderr: ChildStderr,
        log_capacity: usize,
        on_event: Option<EventCallback>,
    ) -> Self {
        let shared = Arc::new(ProtoShared {
            state: Mutex::new(ProtoIpcState {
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
        let stdout_cb = on_event;
        let stdout_thread = thread::Builder::new()
            .name("fabric-proto-ipc-stdout".into())
            .spawn(move || read_proto_stdout_loop(stdout, stdout_shared, stdout_cb))
            .expect("spawn fabric proto stdout reader thread");

        let stderr_shared = Arc::clone(&shared);
        let stderr_thread = thread::Builder::new()
            .name("fabric-proto-ipc-stderr".into())
            .spawn(move || read_proto_stderr_loop(stderr, stderr_shared))
            .expect("spawn fabric proto stderr reader thread");

        Self {
            stdin: Mutex::new(stdin),
            next_id: AtomicU64::new(1),
            shared,
            stdout_thread: Mutex::new(Some(stdout_thread)),
            stderr_thread: Mutex::new(Some(stderr_thread)),
        }
    }

    /// Send a Protobuf request and wait up to `timeout` for its matching [`Response`].
    ///
    /// Rejects synchronous re-entrant calls made from inside an event callback.
    pub fn call(
        &self,
        method: &str,
        payload: RequestPayload,
        timeout: Duration,
    ) -> Result<Response, IpcError> {
        ensure_not_reentrant(method).map_err(|e| IpcError::Disconnected {
            reason: e.to_string(),
        })?;
        let deadline = Instant::now() + timeout;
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

        let envelope = Envelope {
            id,
            body: Some(EnvelopeBody::Request(Request {
                payload: Some(payload),
            })),
        };
        let frame = match encode_frame_bytes(&envelope) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.remove_pending(id);
                return Err(IpcError::Disconnected {
                    reason: err.to_string(),
                });
            }
        };

        let write_result = {
            let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
            stdin.write_all(&frame).and_then(|()| stdin.flush())
        };
        if let Err(err) = write_result {
            self.remove_pending(id);
            return Err(IpcError::Io(err));
        }

        let remaining = match check_deadline(deadline, method) {
            Ok(d) => d,
            Err(_) => {
                self.remove_pending(id);
                return Err(IpcError::Timeout {
                    method: method.to_owned(),
                    timeout,
                });
            }
        };

        match rx.recv_timeout(remaining) {
            Ok(result) => {
                let resp = result?;
                if resp.ok {
                    Ok(resp)
                } else {
                    Err(IpcError::Remote(match resp.error {
                        Some(err) => RpcError {
                            code: err.code,
                            message: err.message,
                            detail: if err.detail_json.is_empty() {
                                None
                            } else {
                                serde_json::from_str(&err.detail_json).ok()
                            },
                        },
                        None => RpcError {
                            code: "unknown_error".to_owned(),
                            message: "bridge returned ok=false without error message".to_owned(),
                            detail: None,
                        },
                    }))
                }
            }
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

    /// Wait for the initial `ReadyEvent` from the dedicated slot.
    pub fn wait_ready(&self, timeout: Duration) -> Result<JsonReadyEvent, IpcError> {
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

    /// Join background reader threads after the child process exits.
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

fn read_proto_stdout_loop(
    mut stdout: ChildStdout,
    shared: Arc<ProtoShared>,
    on_event: Option<EventCallback>,
) {
    let disconnect_reason = loop {
        match read_frame(&mut stdout) {
            Ok(None) => break "stdout closed (eof)".to_owned(),
            Ok(Some(envelope)) => handle_proto_envelope(envelope, &shared, on_event.as_ref()),
            Err(err) => break format!("proto stdout error: {err}"),
        }
    };

    let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
    state.mark_disconnected(disconnect_reason);
    shared.notify.notify_all();
}

fn handle_proto_envelope(
    envelope: Envelope,
    shared: &Arc<ProtoShared>,
    on_event: Option<&EventCallback>,
) {
    match envelope.body {
        Some(EnvelopeBody::Response(resp)) => {
            let sender = {
                let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                state.pending.remove(&envelope.id)
            };
            if let Some(tx) = sender {
                let _ = tx.send(Ok(resp));
            }
        }
        Some(EnvelopeBody::Event(ev)) => {
            let Some(bridge_event) = event_to_bridge_event(ev) else {
                return;
            };
            {
                let mut state = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                match &bridge_event {
                    BridgeEvent::Log(log) => state.push_log(LogEntry::Structured(log.clone())),
                    BridgeEvent::Ready(ready) => {
                        state.ready = Some(ready.clone());
                        state.push_event(bridge_event.clone());
                        shared.notify.notify_all();
                    }
                    _ => {
                        state.push_event(bridge_event.clone());
                        shared.notify.notify_all();
                    }
                }
            }
            if let Some(cb) = on_event {
                let _guard = enter_callback();
                cb(&bridge_event);
            }
        }
        Some(EnvelopeBody::Request(_)) | None => {}
    }
}

fn event_to_bridge_event(event: Event) -> Option<BridgeEvent> {
    Some(match event.payload? {
        EventPayload::Ready(r) => BridgeEvent::Ready(JsonReadyEvent {
            protocol: r.protocol,
            java_version: r.java_version,
            loader_version: r.loader_version,
        }),
        EventPayload::Log(l) => BridgeEvent::Log(JsonLogEvent {
            level: l.level,
            logger: l.logger,
            message: l.message,
            stream: l.stream,
        }),
        EventPayload::ModLoaded(m) => BridgeEvent::ModLoaded(LoadedModInfo {
            id: m.id,
            version: m.version,
            nested_count: m.nested_count,
        }),
        EventPayload::Entrypoint(e) => BridgeEvent::Entrypoint(JsonEntrypointEvent {
            stage: e.stage,
            mod_id: e.mod_id,
            class: e.class_name,
        }),
        EventPayload::Fatal(f) => BridgeEvent::Fatal(JsonFatalEvent {
            message: f.message,
            stack: f.stack,
        }),
        EventPayload::Player(p) => BridgeEvent::Unknown {
            event: "player".to_owned(),
            params: serde_json::json!({
                "kind": p.kind,
                "uuid": p.uuid,
                "name": p.name,
                "dimension": p.dimension,
            }),
        },
        EventPayload::PayloadFrame(pf) => BridgeEvent::Unknown {
            event: "payload_frame".to_owned(),
            params: serde_json::json!({
                "channel": pf.channel,
                "phase": pf.phase,
                "connection_id": pf.connection_id,
                "serverbound": pf.serverbound,
                "len": pf.data.len(),
            }),
        },
    })
}

fn read_proto_stderr_loop(stderr: ChildStderr, shared: Arc<ProtoShared>) {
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
    use std::io::Cursor;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    #[test]
    fn framing_round_trips_m0_and_m1_envelopes() {
        let envelopes = vec![
            Envelope {
                id: 0,
                body: Some(EnvelopeBody::Event(Event {
                    payload: Some(EventPayload::Ready(ReadyEvent {
                        protocol: PROTO_IPC_VERSION,
                        java_version: "25.0.5".to_owned(),
                        loader_version: "0.20.1".to_owned(),
                    })),
                })),
            },
            Envelope {
                id: 1,
                body: Some(EnvelopeBody::Request(Request {
                    payload: Some(RequestPayload::Boot(BootRequest {
                        mc_version: "26.4.1".to_owned(),
                        java_version: 25,
                        mods_dir: "/tmp/mods".to_owned(),
                        bridge_jar: "/tmp/bridge.jar".to_owned(),
                        game_dir: "/tmp/game".to_owned(),
                        side: "server".to_owned(),
                        runtime_mapping_namespace: "official".to_owned(),
                    })),
                })),
            },
            Envelope {
                id: 1,
                body: Some(EnvelopeBody::Response(Response {
                    ok: true,
                    error: None,
                    payload: Some(ResponsePayload::Boot(BootResponse {
                        loader_version: "0.20.1".to_owned(),
                        mc_version: "26.4.1".to_owned(),
                        mods: vec![LoadedMod {
                            id: "demo".to_owned(),
                            version: "1.0.0".to_owned(),
                            nested_count: 2,
                        }],
                        entrypoints_invoked: vec![
                            "preLaunch".to_owned(),
                            "main".to_owned(),
                            "server".to_owned(),
                        ],
                    })),
                })),
            },
            Envelope {
                id: 2,
                body: Some(EnvelopeBody::Request(Request {
                    payload: Some(RequestPayload::CommandExecute(CommandExecuteRequest {
                        command: "say hi".to_owned(),
                        sender_uuid: "00000000-0000-0000-0000-000000000000".to_owned(),
                        sender_name: "Server".to_owned(),
                        permission_level: 4,
                    })),
                })),
            },
            Envelope {
                id: 2,
                body: Some(EnvelopeBody::Response(Response {
                    ok: true,
                    error: None,
                    payload: Some(ResponsePayload::CommandExecute(CommandExecuteResponse {
                        handled: true,
                        result_code: 1,
                        feedback: vec!["ok".to_owned()],
                    })),
                })),
            },
            Envelope {
                id: 3,
                body: Some(EnvelopeBody::Request(Request {
                    payload: Some(RequestPayload::RegistryQuery(RegistryQueryRequest {
                        registry_key: "minecraft:item".to_owned(),
                        entry_id: "minecraft:stone".to_owned(),
                        raw_id: 1,
                        list_all: false,
                    })),
                })),
            },
            Envelope {
                id: 3,
                body: Some(EnvelopeBody::Response(Response {
                    ok: true,
                    error: None,
                    payload: Some(ResponsePayload::RegistryQuery(RegistryQueryResponse {
                        registry_key: "minecraft:item".to_owned(),
                        attributes: 1,
                        entries: vec![RegistryEntry {
                            raw_id: 1,
                            id: "minecraft:stone".to_owned(),
                        }],
                    })),
                })),
            },
            Envelope {
                id: 4,
                body: Some(EnvelopeBody::Event(Event {
                    payload: Some(EventPayload::Player(PlayerEvent {
                        kind: PlayerEventKind::Join as i32,
                        uuid: "11111111-1111-1111-1111-111111111111".to_owned(),
                        name: "Steve".to_owned(),
                        dimension: "minecraft:overworld".to_owned(),
                    })),
                })),
            },
            Envelope {
                id: 5,
                body: Some(EnvelopeBody::Event(Event {
                    payload: Some(EventPayload::PayloadFrame(PayloadFrame {
                        channel: "fabric:registry/sync".to_owned(),
                        phase: "configuration".to_owned(),
                        connection_id: "conn-1".to_owned(),
                        data: vec![0xde, 0xad, 0xbe, 0xef],
                        serverbound: false,
                    })),
                })),
            },
            Envelope {
                id: 6,
                body: Some(EnvelopeBody::Response(Response {
                    ok: false,
                    error: Some(Error {
                        code: "unknown_method".to_owned(),
                        message: "nope".to_owned(),
                        detail_json: "{}".to_owned(),
                    }),
                    payload: None,
                })),
            },
            Envelope {
                id: 7,
                body: Some(EnvelopeBody::Response(Response {
                    ok: true,
                    error: None,
                    payload: Some(ResponsePayload::Ping(PingResponse {
                        seq: 42,
                        uptime_ms: 1234,
                    })),
                })),
            },
        ];

        let mut stream = Vec::new();
        for env in &envelopes {
            write_frame(&mut stream, env).expect("write frame");
        }

        let mut reader = Cursor::new(stream);
        for expected in &envelopes {
            let actual = read_frame(&mut reader)
                .expect("read frame")
                .expect("frame present");
            assert_eq!(&actual, expected);
        }
        assert_eq!(read_frame(&mut reader).expect("eof"), None);
    }

    #[test]
    fn framing_rejects_oversized_truncated_and_trailing_frames() {
        let oversized_len = ((MAX_FRAME_BYTES as u32) + 1).to_be_bytes();
        assert!(matches!(
            read_frame(&mut Cursor::new(oversized_len)),
            Err(ProtoIpcError::FrameTooLarge { .. })
        ));
        assert!(matches!(
            decode_frame_bytes(&oversized_len),
            Err(ProtoIpcError::FrameTooLarge { .. })
        ));

        // Truncated 2-byte header.
        assert!(matches!(
            read_frame(&mut Cursor::new([0u8, 1])),
            Err(ProtoIpcError::TruncatedFrame {
                expected: 4,
                got: 2
            })
        ));

        // Header promises 5 bytes, only 3 arrive.
        assert!(matches!(
            read_frame(&mut Cursor::new([0u8, 0, 0, 5, 1, 2, 3])),
            Err(ProtoIpcError::TruncatedFrame {
                expected: 5,
                got: 3
            })
        ));

        // Trailing bytes rejected by single-frame decoder.
        let mut frame = encode_frame_bytes(&Envelope { id: 9, body: None }).unwrap();
        frame.push(0xff);
        assert!(matches!(
            decode_frame_bytes(&frame),
            Err(ProtoIpcError::TrailingBytes { remaining: 1 })
        ));
    }

    #[test]
    fn unknown_fields_are_skipped_cleanly() {
        let base = Envelope {
            id: 77,
            body: Some(EnvelopeBody::Request(Request {
                payload: Some(RequestPayload::Ping(PingRequest { seq: 5 })),
            })),
        };
        let mut bytes = base.encode_to_vec();
        // Append unknown field tag 99 (wire type 0 = varint, key = (99 << 3) | 0 = 792).
        prost::encoding::uint64::encode(99, &12345u64, &mut bytes);
        let decoded = Envelope::decode(bytes.as_slice()).expect("skip unknown field");
        assert_eq!(decoded, base);
    }

    #[test]
    fn reentrant_guard_blocks_nested_calls_and_resets_on_panic() {
        assert!(!in_callback());
        ensure_not_reentrant("ping").expect("allowed outside callback");

        let _ = std::panic::catch_unwind(|| {
            let _guard = enter_callback();
            assert!(in_callback());
            assert!(matches!(
                ensure_not_reentrant("ping"),
                Err(ProtoIpcError::ReentrantCall { .. })
            ));
            panic!("simulated callback panic");
        });

        assert!(!in_callback());
        ensure_not_reentrant("ping").expect("guard must reset after unwind");
    }

    #[test]
    fn deadline_helper_reports_remaining_and_timeout() {
        let future = Instant::now() + Duration::from_secs(5);
        assert!(check_deadline(future, "boot").unwrap() > Duration::ZERO);

        let past = Instant::now() - Duration::from_millis(1);
        assert!(matches!(
            check_deadline(past, "boot"),
            Err(ProtoIpcError::Timeout { .. })
        ));
    }

    #[test]
    fn protoc_wire_interop_matches_fabric_bridge_proto() {
        if Command::new("protoc")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_err()
        {
            return;
        }

        let proto_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("proto");
        let textproto = r#"
id: 17
response {
  ok: true
  ping {
    seq: 99
    uptime_ms: 456
  }
}
"#;

        // protoc --encode -> Rust decode
        let mut enc = Command::new("protoc")
            .arg(format!("--proto_path={}", proto_dir.display()))
            .arg("--encode=fastfabric.bridge.v1.Envelope")
            .arg("fabric_bridge.proto")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn protoc --encode");
        enc.stdin
            .as_mut()
            .unwrap()
            .write_all(textproto.as_bytes())
            .unwrap();
        let enc_out = enc.wait_with_output().expect("protoc encode output");
        assert!(enc_out.status.success(), "protoc encode failed");

        let decoded = Envelope::decode(enc_out.stdout.as_slice()).expect("prost decode");
        assert_eq!(decoded.id, 17);
        assert_eq!(
            decoded.body,
            Some(EnvelopeBody::Response(Response {
                ok: true,
                error: None,
                payload: Some(ResponsePayload::Ping(PingResponse {
                    seq: 99,
                    uptime_ms: 456,
                })),
            }))
        );

        // Rust encode -> protoc --decode
        let reencoded = decoded.encode_to_vec();
        let mut dec = Command::new("protoc")
            .arg(format!("--proto_path={}", proto_dir.display()))
            .arg("--decode=fastfabric.bridge.v1.Envelope")
            .arg("fabric_bridge.proto")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn protoc --decode");
        dec.stdin.as_mut().unwrap().write_all(&reencoded).unwrap();
        let dec_out = dec.wait_with_output().expect("protoc decode output");
        assert!(dec_out.status.success(), "protoc decode failed");
        let text = String::from_utf8(dec_out.stdout).unwrap();
        assert!(text.contains("id: 17"), "unexpected decode: {text}");
        assert!(text.contains("seq: 99"), "unexpected decode: {text}");
        assert!(text.contains("uptime_ms: 456"), "unexpected decode: {text}");
    }
}
