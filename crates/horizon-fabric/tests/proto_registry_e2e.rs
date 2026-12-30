//! Env-gated cross-language Rust <-> Java 25 binary Protobuf E2E tests.
//!
//! Skips cleanly unless all required env vars are set:
//! - `FFS_TEST_PROTO_LIVE=1`
//! - `FFS_JAVA_BRIDGE_DIR` (dir containing `launcher.jar`, `bridge.jar`, `mods/m0-test-mod.jar`)
//! - `FFS_FABRIC_RUNTIME_DIR` (dir containing the 7 pinned runtime JARs)
//! - `FFS_FABRIC_EXTRA_CP` (path-separated open-source MC libs: DFU, Guava, Fastutil, authlib, Netty, slf4j, jspecify, logging)
//! - `FFS_FABRIC_KNOT_LIBS` (path-separated Knot-unlocked JARs: Brigadier)
//! - `FFS_REQUIRED_MOD_DIR` (optional dir containing the 5 core Fabric API modules + a mod registering a non-OPTIONAL item)

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use horizon_fabric::IpcTransport;
use horizon_fabric::sidecar::{FabricSidecar, FabricSidecarOptions};
use horizon_fabric::wire::{
    CHANNEL_COMMON_VERSION, CHANNEL_REGISTRY_SYNC, CommonVersionPayload, FABRIC_PING_ID,
    RegistrySyncPayload,
};
use horizon_hooks::fabric::{ConfigHandshakeAction, ExternalSidecar};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("ffs-proto-e2e-{label}-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn env_options() -> Option<FabricSidecarOptions> {
    if std::env::var("FFS_TEST_PROTO_LIVE").as_deref() != Ok("1") {
        return None;
    }
    let bridge_dir = PathBuf::from(std::env::var_os("FFS_JAVA_BRIDGE_DIR")?);
    let runtime_dir = PathBuf::from(std::env::var_os("FFS_FABRIC_RUNTIME_DIR")?);
    let extra_classpath = std::env::var_os("FFS_FABRIC_EXTRA_CP")
        .map(|v| std::env::split_paths(&v).collect())
        .unwrap_or_default();
    let knot_libs = std::env::var_os("FFS_FABRIC_KNOT_LIBS")
        .map(|v| std::env::split_paths(&v).collect())
        .unwrap_or_default();
    let java_bin = std::env::var_os("JAVA_HOME")
        .map(|h| PathBuf::from(h).join("bin").join("java"))
        .filter(|p| p.is_file());

    Some(FabricSidecarOptions {
        bridge_dir: Some(bridge_dir),
        runtime_dir: Some(runtime_dir),
        download_base_url: None,
        java_bin,
        ipc_transport: IpcTransport::Proto,
        extra_classpath,
        knot_libs,
    })
}

#[test]
fn sidecar_proto_optional_mod_allows_vanilla() {
    let Some(opts) = env_options() else {
        return;
    };
    let test_mod = opts
        .bridge_dir
        .as_ref()
        .unwrap()
        .join("mods")
        .join("m0-test-mod.jar");
    if !test_mod.is_file() {
        return;
    }

    let root = temp_dir("optional-vanilla");
    let mods_dir = root.join("mods");
    let game_dir = root.join("game");
    fs::create_dir_all(&mods_dir).unwrap();
    fs::create_dir_all(&game_dir).unwrap();
    fs::copy(&test_mod, mods_dir.join("m0-test-mod.jar")).unwrap();

    let sidecar = FabricSidecar::new();
    sidecar.configure(opts);
    sidecar
        .start(&mods_dir, &game_dir, "26.4.1")
        .expect("proto sidecar boot succeeds");

    let mut session = sidecar
        .new_config_handshake()
        .expect("config handshake active");
    let start = session.start().expect("handshake start");
    assert!(
        start
            .iter()
            .any(|a| matches!(a, ConfigHandshakeAction::SendPing(id) if *id == FABRIC_PING_ID))
    );
    let pong = session.on_pong(FABRIC_PING_ID).expect("vanilla pong");
    assert!(
        pong.iter()
            .all(|a| !matches!(a, ConfigHandshakeAction::Reject(_))),
        "vanilla should be allowed when no required modded registries exist: {pong:?}"
    );
    assert!(session.ready_to_finish());

    sidecar.stop("test");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn sidecar_proto_required_modded_registry_rejects_vanilla_and_syncs_fabric() {
    let Some(opts) = env_options() else {
        return;
    };
    let Some(mods_src) = std::env::var_os("FFS_REQUIRED_MOD_DIR").map(PathBuf::from) else {
        return;
    };
    let expected_entry =
        std::env::var("FFS_REQUIRED_ENTRY_ID").unwrap_or_else(|_| "ffs_m1:ruby_req".to_owned());

    let root = temp_dir("required-reg");
    let game_dir = root.join("game");
    fs::create_dir_all(&game_dir).unwrap();

    let sidecar = FabricSidecar::new();
    sidecar.configure(opts);
    sidecar
        .start(&mods_src, &game_dir, "26.4.1")
        .expect("proto sidecar boot with 5 core modules succeeds");

    // 1. Vanilla client must be rejected with a clear missing-mods reason.
    let mut vanilla = sidecar.new_config_handshake().expect("vanilla handshake");
    let _ = vanilla.start().unwrap();
    let vanilla_pong = vanilla.on_pong(FABRIC_PING_ID).unwrap();
    assert!(
        vanilla_pong.iter().any(|a| matches!(
            a,
            ConfigHandshakeAction::Reject(reason) if reason.contains("minecraft:item")
        )),
        "expected vanilla reject naming minecraft:item, got {vanilla_pong:?}"
    );

    // 2. Fabric client negotiates c:version=1 and receives the required item in fabric:registry/sync.
    let mut fabric = sidecar.new_config_handshake().expect("fabric handshake");
    let _ = fabric.start().unwrap();
    let ver = CommonVersionPayload { versions: vec![1] }.encode().unwrap();
    let _ = fabric.on_payload(CHANNEL_COMMON_VERSION, &ver).unwrap();
    let fabric_actions = fabric.on_pong(FABRIC_PING_ID).unwrap();

    let sync_bytes = fabric_actions
        .iter()
        .find_map(|a| match a {
            ConfigHandshakeAction::SendPayload { channel, data }
                if channel == CHANNEL_REGISTRY_SYNC =>
            {
                Some(data.as_slice())
            }
            _ => None,
        })
        .expect("expected fabric:registry/sync payload");
    let decoded = RegistrySyncPayload::decode(sync_bytes).expect("decode registry sync");
    let items = decoded
        .registries
        .get("minecraft:item")
        .expect("minecraft:item section present");
    assert!(
        !items.is_optional(),
        "required registry must not set OPTIONAL bit"
    );
    assert!(
        items.entries.contains_key(&expected_entry),
        "expected `{expected_entry}` in synced items: {:?}",
        items.entries
    );

    sidecar.stop("test");
    let _ = fs::remove_dir_all(&root);
}
