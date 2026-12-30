//! Pure-Rust Fabric runtime manifest, verified artifact cache, line-delimited JSON IPC
//! client, and sidecar JVM process host.
//!
//! Designed for the `platform` layer (`docs/layers.md`) with `#![forbid(unsafe_code)]` and
//! no built-in external download addresses.

#![forbid(unsafe_code)]

pub mod batch_ring;
pub mod cache;
pub mod circuit_breaker;
pub mod handshake;
pub mod host;
pub mod ipc;
pub mod manifest;
pub mod proto_ipc;
pub mod registry_store;
pub mod ring_file;
pub mod sidecar;
pub mod supervised;
pub mod wire;

pub use cache::{
    CacheConfig, CacheError, RUNTIME_CACHE_REL, ensure_runtime, runtime_cache_dir, sha256_file,
};
pub use host::{
    FabricHost, HostConfig, HostError, IpcTransport, LaunchCommand, build_launch_args,
    handshake_config_from_registry_responses,
};
pub use ipc::{
    BootParams, BootResult, BridgeEvent, CallTestHookParams, CallTestHookResult,
    DEFAULT_LOG_RING_CAPACITY, ERR_BOOT_FAILED, ERR_HOOK_FAILED, ERR_INVALID_REQUEST,
    ERR_PROTOCOL_MISMATCH, ERR_UNKNOWN_METHOD, EntrypointEvent, EventCallback, FatalEvent,
    IpcClient, IpcError, LoadedModInfo, LogEntry, LogEvent, PROTOCOL_VERSION, PingParams,
    PingResult, ReadyEvent, RpcError, RpcRequest, RpcResponse, ShutdownParams, ShutdownResult,
};
pub use manifest::{
    DEFAULT_MANIFEST, FABRIC_LOADER_VERSION, LOADER_JVM_FLAGS, MAIN_CLASS, MINECRAFT_VERSION,
    ManifestError, REQUIRED_JAVA_VERSION, RUNTIME_JARS, RuntimeJar, RuntimeManifest,
};
pub use registry_store::{
    ApplyReport, DEFAULT_NAMESPACE, Identifier, IdentifierError, RegisterOutcome, Registry,
    RegistryAttributes, RegistryConflict, RegistryEntrySnapshot, RegistryError, RegistrySnapshot,
    RegistryStore, STORE_SNAPSHOT_VERSION, StoreSnapshot,
};
