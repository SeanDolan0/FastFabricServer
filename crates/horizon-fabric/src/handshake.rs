//! Sans-IO Fabric `26.4.1` configuration-phase handshake state machine and bidirectional
//! plugin-channel payload router.
//!
//! Built strictly on [`crate::wire`] and [`crate::registry_store`] with zero network I/O
//! and `#![forbid(unsafe_code)]`, so the dedicated server loop can drive it deterministically.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::Arc;

use crate::registry_store::{DEFAULT_NAMESPACE, RegistryStore};
use crate::wire::{
    CHANNEL_COMMON_REGISTER, CHANNEL_COMMON_VERSION, CHANNEL_FABRIC_SPLIT, CHANNEL_REGISTER,
    CHANNEL_REGISTRY_SYNC, CHANNEL_REGISTRY_SYNC_COMPLETE, CHANNEL_UNREGISTER,
    COMMON_VERSION_SUPPORTED, CommonRegisterPayload, CommonVersionPayload,
    DEFAULT_MAX_REASSEMBLED_BYTES, FABRIC_PING_ID, MAX_CHANNELS, PayloadReassembler,
    REGISTRY_ATTR_OPTIONAL, RegistrationPayload, RegistrySyncPayload, RegistrySyncSection,
    SAFE_S2C_SPLIT_SIZE, SyncCompletePayload, WireError, split_payload, validate_channel_id,
};

/// Direction of a registered plugin payload channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PayloadDirection {
    /// Client-to-server.
    C2S,
    /// Server-to-client.
    S2C,
    /// Registered for both directions.
    Both,
}

impl PayloadDirection {
    pub fn allows_c2s(self) -> bool {
        matches!(self, Self::C2S | Self::Both)
    }

    pub fn allows_s2c(self) -> bool {
        matches!(self, Self::S2C | Self::Both)
    }

    fn overlaps(self, other: Self) -> bool {
        (self.allows_c2s() && other.allows_c2s()) || (self.allows_s2c() && other.allows_s2c())
    }
}

/// Network protocol phase in which a plugin payload channel is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PayloadPhase {
    Configuration,
    Play,
}

/// Thread-safe payload handler returning an optional response payload body.
pub type PayloadHandler =
    Arc<dyn Fn(&[u8]) -> Result<Option<Vec<u8>>, HandshakeError> + Send + Sync>;

/// Default maximum number of completed `fabric:split` payloads buffered before consumption.
pub const DEFAULT_MAX_REASSEMBLED_QUEUE_LEN: usize = 16;

/// Errors returned by [`PayloadRegistrar`] or [`FabricHandshakeState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeError {
    Wire(WireError),
    DuplicateChannel {
        phase: PayloadPhase,
        channel: String,
    },
    UnknownChannel {
        phase: PayloadPhase,
        channel: String,
    },
    WrongDirection {
        phase: PayloadPhase,
        channel: String,
        expected: PayloadDirection,
    },
    PayloadTooLarge {
        channel: String,
        size: usize,
        max: usize,
    },
    ReassembledQueueFull {
        queued_count: usize,
        queued_bytes: usize,
    },
    InvalidState {
        action: &'static str,
        phase: HandshakePhase,
    },
    HandlerFailed {
        channel: String,
        message: String,
    },
}

impl fmt::Display for HandshakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(e) => write!(f, "wire error: {e}"),
            Self::DuplicateChannel { phase, channel } => {
                write!(f, "duplicate channel `{channel}` registered in {phase:?}")
            }
            Self::UnknownChannel { phase, channel } => {
                write!(f, "unknown channel `{channel}` in {phase:?}")
            }
            Self::WrongDirection {
                phase,
                channel,
                expected,
            } => write!(
                f,
                "channel `{channel}` in {phase:?} only allows {expected:?}"
            ),
            Self::PayloadTooLarge { channel, size, max } => {
                write!(
                    f,
                    "payload on `{channel}` has size {size} exceeding limit {max}"
                )
            }
            Self::ReassembledQueueFull {
                queued_count,
                queued_bytes,
            } => write!(
                f,
                "reassembled split-payload queue full ({queued_count} items, {queued_bytes} bytes)"
            ),
            Self::InvalidState { action, phase } => {
                write!(f, "invalid action `{action}` in handshake phase {phase:?}")
            }
            Self::HandlerFailed { channel, message } => {
                write!(f, "payload handler for `{channel}` failed: {message}")
            }
        }
    }
}

impl std::error::Error for HandshakeError {}

impl From<WireError> for HandshakeError {
    fn from(value: WireError) -> Self {
        Self::Wire(value)
    }
}

#[derive(Clone)]
struct RegisteredChannel {
    direction: PayloadDirection,
    max_bytes: usize,
    handler: Option<PayloadHandler>,
}

/// Bidirectional registry mapping Fabric `PayloadTypeRegistry` channels to Rust handlers.
#[derive(Default)]
pub struct PayloadRegistrar {
    entries: BTreeMap<(PayloadPhase, String), Vec<RegisteredChannel>>,
}

impl PayloadRegistrar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Total distinct `(phase, channel)` registrations currently tracked.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Register a channel with direction, phase, maximum body size, and optional handler.
    pub fn register(
        &mut self,
        phase: PayloadPhase,
        channel: impl Into<String>,
        direction: PayloadDirection,
        max_bytes: usize,
        handler: Option<PayloadHandler>,
    ) -> Result<(), HandshakeError> {
        let channel = channel.into();
        validate_channel_id(&channel)?;

        if !self.entries.contains_key(&(phase, channel.clone())) {
            let phase_count = self.entries.keys().filter(|(p, _)| *p == phase).count();
            if phase_count >= MAX_CHANNELS {
                return Err(WireError::CountExceeded {
                    kind: "channel",
                    count: phase_count + 1,
                    max: MAX_CHANNELS,
                }
                .into());
            }
        }

        let list = self.entries.entry((phase, channel.clone())).or_default();
        if list.iter().any(|r| r.direction.overlaps(direction)) {
            return Err(HandshakeError::DuplicateChannel { phase, channel });
        }
        list.push(RegisteredChannel {
            direction,
            max_bytes,
            handler,
        });
        Ok(())
    }

    /// Sorted channel names registered for `phase`.
    pub fn announced_channels(&self, phase: PayloadPhase) -> BTreeSet<String> {
        self.entries
            .keys()
            .filter(|(p, _)| *p == phase)
            .map(|(_, ch)| ch.clone())
            .collect()
    }

    /// Validate and route an incoming C2S payload to its registered handler.
    pub fn route_c2s(
        &self,
        phase: PayloadPhase,
        channel: &str,
        data: &[u8],
    ) -> Result<Option<Vec<u8>>, HandshakeError> {
        let list = self
            .entries
            .get(&(phase, channel.to_owned()))
            .ok_or_else(|| HandshakeError::UnknownChannel {
                phase,
                channel: channel.to_owned(),
            })?;
        let Some(entry) = list.iter().find(|r| r.direction.allows_c2s()) else {
            return Err(HandshakeError::WrongDirection {
                phase,
                channel: channel.to_owned(),
                expected: PayloadDirection::S2C,
            });
        };
        if data.len() > entry.max_bytes {
            return Err(HandshakeError::PayloadTooLarge {
                channel: channel.to_owned(),
                size: data.len(),
                max: entry.max_bytes,
            });
        }
        match &entry.handler {
            Some(handler) => handler(data),
            None => Ok(None),
        }
    }

    /// Check whether an outgoing S2C payload is allowed under registration limits.
    pub fn validate_s2c(
        &self,
        phase: PayloadPhase,
        channel: &str,
        size: usize,
    ) -> Result<(), HandshakeError> {
        let list = self
            .entries
            .get(&(phase, channel.to_owned()))
            .ok_or_else(|| HandshakeError::UnknownChannel {
                phase,
                channel: channel.to_owned(),
            })?;
        let Some(entry) = list.iter().find(|r| r.direction.allows_s2c()) else {
            return Err(HandshakeError::WrongDirection {
                phase,
                channel: channel.to_owned(),
                expected: PayloadDirection::C2S,
            });
        };
        if size > entry.max_bytes {
            return Err(HandshakeError::PayloadTooLarge {
                channel: channel.to_owned(),
                size,
                max: entry.max_bytes,
            });
        }
        Ok(())
    }
}

/// Server-side configuration for a [`FabricHandshakeState`] instance.
#[derive(Debug, Clone)]
pub struct FabricHandshakeConfig {
    pub supported_common_versions: Vec<i32>,
    pub server_channels: BTreeSet<String>,
    pub registry_sync: RegistrySyncPayload,
    /// Non-`OPTIONAL` registries containing modded entries that vanilla clients cannot join with.
    pub required_modded_registries: Vec<String>,
    pub max_split_chunk: usize,
    pub max_reassembled_bytes: usize,
}

impl Default for FabricHandshakeConfig {
    fn default() -> Self {
        Self {
            supported_common_versions: COMMON_VERSION_SUPPORTED.to_vec(),
            server_channels: core_config_channels(),
            registry_sync: RegistrySyncPayload::default(),
            required_modded_registries: Vec::new(),
            max_split_chunk: SAFE_S2C_SPLIT_SIZE,
            max_reassembled_bytes: DEFAULT_MAX_REASSEMBLED_BYTES,
        }
    }
}

impl FabricHandshakeConfig {
    /// Build handshake configuration directly from a [`RegistryStore`].
    ///
    /// Only `SYNCED` registries are included on the wire, preserving `OPTIONAL` (bit `0`).
    /// Any non-`OPTIONAL` synced registry flagged `MODDED` or containing non-`minecraft`
    /// entries is recorded in `required_modded_registries`, causing vanilla clients to be
    /// rejected with an explicit missing-mods reason.
    pub fn from_registry_store(
        store: &RegistryStore,
        supported_common_versions: Vec<i32>,
        extra_channels: BTreeSet<String>,
    ) -> Self {
        let mut server_channels = core_config_channels();
        server_channels.extend(extra_channels);

        let mut registries = BTreeMap::new();
        let mut required_modded_registries = Vec::new();

        for (reg_key, reg) in store.registries() {
            let attrs = reg.attributes();
            if !attrs.is_synced() {
                continue;
            }
            let mut entries = BTreeMap::new();
            let mut has_non_vanilla_entry = false;
            for (raw_id, id) in reg.iter() {
                if id.namespace() != DEFAULT_NAMESPACE {
                    has_non_vanilla_entry = true;
                }
                entries.insert(id.as_str().to_owned(), raw_id);
            }
            let is_modded = attrs.is_modded()
                || reg_key.namespace() != DEFAULT_NAMESPACE
                || has_non_vanilla_entry;
            if is_modded && !attrs.is_optional() {
                required_modded_registries.push(reg_key.as_str().to_owned());
            }
            registries.insert(
                reg_key.as_str().to_owned(),
                RegistrySyncSection {
                    attributes: attrs.to_wire_byte(),
                    entries,
                },
            );
        }

        Self {
            supported_common_versions,
            server_channels,
            registry_sync: RegistrySyncPayload { registries },
            required_modded_registries,
            max_split_chunk: SAFE_S2C_SPLIT_SIZE,
            max_reassembled_bytes: DEFAULT_MAX_REASSEMBLED_BYTES,
        }
    }

    /// Returns `true` if any required (non-`OPTIONAL`) modded registry exists.
    pub fn has_required_modded_registries(&self) -> bool {
        !self.required_modded_registries.is_empty()
    }
}

fn core_config_channels() -> BTreeSet<String> {
    [
        CHANNEL_COMMON_VERSION,
        CHANNEL_COMMON_REGISTER,
        CHANNEL_REGISTRY_SYNC,
        CHANNEL_REGISTRY_SYNC_COMPLETE,
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

/// Current phase of [`FabricHandshakeState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakePhase {
    NotStarted,
    Probing,
    SyncSent,
    ReadyToFinish,
    FinishedVanilla,
    Rejected(String),
}

/// Side-effect action emitted by [`FabricHandshakeState`] for the network layer to execute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeAction {
    SendPayload { channel: String, data: Vec<u8> },
    SendPing { id: i32 },
    FinishVanilla,
    ReadyToFinish,
    Reject { reason: String },
}

/// Sans-IO Fabric configuration-phase handshake state machine.
pub struct FabricHandshakeState {
    config: FabricHandshakeConfig,
    phase: HandshakePhase,
    client_announced_channels: BTreeSet<String>,
    client_common_version: Option<i32>,
    client_common_channels: BTreeSet<String>,
    is_fabric_client: bool,
    sync_complete: bool,
    reassembler: PayloadReassembler,
    reassembled_queue: VecDeque<Vec<u8>>,
    reassembled_queue_bytes: usize,
}

impl FabricHandshakeState {
    pub fn new(config: FabricHandshakeConfig) -> Self {
        let max_reassembled = config.max_reassembled_bytes;
        Self {
            config,
            phase: HandshakePhase::NotStarted,
            client_announced_channels: BTreeSet::new(),
            client_common_version: None,
            client_common_channels: BTreeSet::new(),
            is_fabric_client: false,
            sync_complete: false,
            reassembler: PayloadReassembler::new(max_reassembled),
            reassembled_queue: VecDeque::new(),
            reassembled_queue_bytes: 0,
        }
    }

    pub fn phase(&self) -> &HandshakePhase {
        &self.phase
    }

    pub fn is_fabric_client(&self) -> bool {
        self.is_fabric_client
    }

    pub fn negotiated_common_version(&self) -> Option<i32> {
        self.client_common_version
    }

    pub fn client_announced_channels(&self) -> &BTreeSet<String> {
        &self.client_announced_channels
    }

    pub fn client_common_channels(&self) -> &BTreeSet<String> {
        &self.client_common_channels
    }

    pub fn sync_complete(&self) -> bool {
        self.sync_complete
    }

    /// Pop the next completed `fabric:split` reassembled payload in FIFO order, if any.
    pub fn take_reassembled(&mut self) -> Option<Vec<u8>> {
        let payload = self.reassembled_queue.pop_front()?;
        self.reassembled_queue_bytes = self.reassembled_queue_bytes.saturating_sub(payload.len());
        Some(payload)
    }

    /// Returns `true` when `FinishConfiguration` may be sent to the client.
    pub fn ready_to_finish(&self) -> bool {
        matches!(
            self.phase,
            HandshakePhase::ReadyToFinish | HandshakePhase::FinishedVanilla
        )
    }

    /// Begin the Fabric configuration probe (`minecraft:register`, `c:version`, ping `0xFAB71C`).
    pub fn start(&mut self) -> Result<Vec<HandshakeAction>, HandshakeError> {
        if self.phase != HandshakePhase::NotStarted {
            return Err(HandshakeError::InvalidState {
                action: "start",
                phase: self.phase.clone(),
            });
        }
        let mut all_channels = core_config_channels();
        all_channels.extend(self.config.server_channels.iter().cloned());

        let reg_bytes = RegistrationPayload {
            channels: all_channels.into_iter().collect(),
        }
        .encode()?;
        let ver_bytes = CommonVersionPayload {
            versions: self.config.supported_common_versions.clone(),
        }
        .encode()?;

        self.phase = HandshakePhase::Probing;
        Ok(vec![
            HandshakeAction::SendPayload {
                channel: CHANNEL_REGISTER.to_owned(),
                data: reg_bytes,
            },
            HandshakeAction::SendPayload {
                channel: CHANNEL_COMMON_VERSION.to_owned(),
                data: ver_bytes,
            },
            HandshakeAction::SendPing { id: FABRIC_PING_ID },
        ])
    }

    /// Process an incoming configuration-phase custom payload from the client.
    pub fn on_payload(
        &mut self,
        channel: &str,
        data: &[u8],
    ) -> Result<Vec<HandshakeAction>, HandshakeError> {
        if matches!(self.phase, HandshakePhase::Rejected(_)) {
            return Ok(Vec::new());
        }

        match channel {
            CHANNEL_REGISTER => {
                let reg = RegistrationPayload::decode(data)?;
                for ch in reg.channels {
                    if ch == CHANNEL_COMMON_VERSION
                        || ch == CHANNEL_COMMON_REGISTER
                        || ch == CHANNEL_REGISTRY_SYNC
                    {
                        self.is_fabric_client = true;
                    }
                    self.client_announced_channels.insert(ch);
                }
                Ok(Vec::new())
            }
            CHANNEL_UNREGISTER => {
                let reg = RegistrationPayload::decode(data)?;
                for ch in reg.channels {
                    self.client_announced_channels.remove(&ch);
                }
                Ok(Vec::new())
            }
            CHANNEL_COMMON_VERSION => {
                self.is_fabric_client = true;
                let client_ver = CommonVersionPayload::decode(data)?;
                let Some(negotiated) =
                    client_ver.highest_common(&self.config.supported_common_versions)
                else {
                    let reason = format!(
                        "incompatible Fabric common packet version (client: {:?}, server: {:?})",
                        client_ver.versions, self.config.supported_common_versions
                    );
                    self.phase = HandshakePhase::Rejected(reason.clone());
                    return Ok(vec![HandshakeAction::Reject { reason }]);
                };
                self.client_common_version = Some(negotiated);

                let mut channels = core_config_channels();
                channels.extend(self.config.server_channels.iter().cloned());
                let reply = CommonRegisterPayload {
                    version: negotiated,
                    protocol: CommonRegisterPayload::PROTOCOL_CONFIGURATION.to_owned(),
                    channels,
                }
                .encode()?;
                Ok(vec![HandshakeAction::SendPayload {
                    channel: CHANNEL_COMMON_REGISTER.to_owned(),
                    data: reply,
                }])
            }
            CHANNEL_COMMON_REGISTER => {
                self.is_fabric_client = true;
                let reg = CommonRegisterPayload::decode(data)?;
                if reg.protocol != CommonRegisterPayload::PROTOCOL_CONFIGURATION {
                    return Err(WireError::InvalidProtocol(reg.protocol).into());
                }
                self.client_common_channels.extend(reg.channels);
                Ok(Vec::new())
            }
            CHANNEL_FABRIC_SPLIT => {
                if let Some(full) = self.reassembler.push_chunk(data)? {
                    let next_bytes = self.reassembled_queue_bytes.saturating_add(full.len());
                    if self.reassembled_queue.len() >= DEFAULT_MAX_REASSEMBLED_QUEUE_LEN
                        || next_bytes > self.config.max_reassembled_bytes
                    {
                        return Err(HandshakeError::ReassembledQueueFull {
                            queued_count: self.reassembled_queue.len(),
                            queued_bytes: self.reassembled_queue_bytes,
                        });
                    }
                    self.reassembled_queue_bytes = next_bytes;
                    self.reassembled_queue.push_back(full);
                }
                Ok(Vec::new())
            }
            CHANNEL_REGISTRY_SYNC_COMPLETE => {
                SyncCompletePayload::decode(data)?;
                if self.phase != HandshakePhase::SyncSent {
                    return Err(HandshakeError::InvalidState {
                        action: "registry_sync_complete",
                        phase: self.phase.clone(),
                    });
                }
                self.sync_complete = true;
                self.phase = HandshakePhase::ReadyToFinish;
                Ok(vec![HandshakeAction::ReadyToFinish])
            }
            _ => Ok(Vec::new()),
        }
    }

    /// Process an incoming configuration pong (`ServerboundPongPacket`).
    pub fn on_pong(&mut self, id: i32) -> Result<Vec<HandshakeAction>, HandshakeError> {
        if id != FABRIC_PING_ID {
            return Ok(Vec::new());
        }
        if self.phase != HandshakePhase::Probing {
            return Err(HandshakeError::InvalidState {
                action: "pong",
                phase: self.phase.clone(),
            });
        }

        if !self.is_fabric_client {
            if self.config.has_required_modded_registries() {
                let reason = format!(
                    "this server requires Fabric mods for registries: {}",
                    self.config.required_modded_registries.join(", ")
                );
                self.phase = HandshakePhase::Rejected(reason.clone());
                return Ok(vec![HandshakeAction::Reject { reason }]);
            }
            self.phase = HandshakePhase::FinishedVanilla;
            return Ok(vec![HandshakeAction::FinishVanilla]);
        }

        if self.client_common_version.is_none() {
            let reason =
                "Fabric client did not complete c:version negotiation before probe pong".to_owned();
            self.phase = HandshakePhase::Rejected(reason.clone());
            return Ok(vec![HandshakeAction::Reject { reason }]);
        }

        if self.config.registry_sync.registries.is_empty() {
            self.sync_complete = true;
            self.phase = HandshakePhase::ReadyToFinish;
            return Ok(vec![HandshakeAction::ReadyToFinish]);
        }

        let encoded = self.config.registry_sync.encode()?;
        self.phase = HandshakePhase::SyncSent;

        if encoded.len() > self.config.max_split_chunk {
            let chunks = split_payload(&encoded, self.config.max_split_chunk)?;
            Ok(chunks
                .into_iter()
                .map(|data| HandshakeAction::SendPayload {
                    channel: CHANNEL_FABRIC_SPLIT.to_owned(),
                    data,
                })
                .collect())
        } else {
            Ok(vec![HandshakeAction::SendPayload {
                channel: CHANNEL_REGISTRY_SYNC.to_owned(),
                data: encoded,
            }])
        }
    }
}

/// Convenience helper: check if a `RegistrySyncSection` is marked `OPTIONAL`.
pub fn section_is_optional(section: &RegistrySyncSection) -> bool {
    (section.attributes & REGISTRY_ATTR_OPTIONAL) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry_store::{Identifier, RegistryAttributes};

    fn store_with_registry(
        reg_id: &str,
        attrs: RegistryAttributes,
        entry_id: &str,
    ) -> RegistryStore {
        let mut store = RegistryStore::new();
        let key = Identifier::parse(reg_id).unwrap();
        let reg = store.get_or_create(key, attrs);
        reg.register(Identifier::parse(entry_id).unwrap()).unwrap();
        store
    }

    #[test]
    fn vanilla_client_allowed_when_only_optional_or_no_modded_registries() {
        // Case 1: empty store.
        let mut hs = FabricHandshakeState::new(FabricHandshakeConfig::default());
        let start = hs.start().unwrap();
        assert_eq!(start.len(), 3);
        assert!(matches!(start[2], HandshakeAction::SendPing { id } if id == FABRIC_PING_ID));
        let pong = hs.on_pong(FABRIC_PING_ID).unwrap();
        assert_eq!(pong, vec![HandshakeAction::FinishVanilla]);
        assert!(hs.ready_to_finish());

        // Case 2: modded registry flagged OPTIONAL.
        let store = store_with_registry(
            "mymod:cosmetics",
            RegistryAttributes::SYNCED
                .union(RegistryAttributes::MODDED)
                .union(RegistryAttributes::OPTIONAL),
            "mymod:hat",
        );
        let cfg = FabricHandshakeConfig::from_registry_store(&store, vec![1], BTreeSet::new());
        assert!(!cfg.has_required_modded_registries());
        let mut hs2 = FabricHandshakeState::new(cfg);
        hs2.start().unwrap();
        assert_eq!(
            hs2.on_pong(FABRIC_PING_ID).unwrap(),
            vec![HandshakeAction::FinishVanilla]
        );
        assert!(hs2.ready_to_finish());
    }

    #[test]
    fn vanilla_client_rejected_when_required_modded_registry_exists() {
        let store = store_with_registry(
            "minecraft:block",
            RegistryAttributes::SYNCED.union(RegistryAttributes::MODDED),
            "mymod:ruby_block",
        );
        let cfg = FabricHandshakeConfig::from_registry_store(&store, vec![1], BTreeSet::new());
        assert_eq!(cfg.required_modded_registries, vec!["minecraft:block"]);

        let mut hs = FabricHandshakeState::new(cfg);
        hs.start().unwrap();
        let actions = hs.on_pong(FABRIC_PING_ID).unwrap();
        assert!(matches!(
            actions.as_slice(),
            [HandshakeAction::Reject { reason }] if reason.contains("minecraft:block")
        ));
        assert!(!hs.ready_to_finish());
    }

    #[test]
    fn fabric_client_full_happy_path_handshake() {
        let store = store_with_registry(
            "minecraft:block",
            RegistryAttributes::SYNCED.union(RegistryAttributes::MODDED),
            "mymod:ruby_block",
        );
        let cfg = FabricHandshakeConfig::from_registry_store(&store, vec![1], BTreeSet::new());
        let mut hs = FabricHandshakeState::new(cfg);
        hs.start().unwrap();

        // Client announces channels + c:version + c:register.
        let reg = RegistrationPayload {
            channels: vec![CHANNEL_REGISTRY_SYNC.into(), "mymod:custom".into()],
        }
        .encode()
        .unwrap();
        assert!(hs.on_payload(CHANNEL_REGISTER, &reg).unwrap().is_empty());
        assert!(hs.is_fabric_client());

        let ver = CommonVersionPayload { versions: vec![1] }.encode().unwrap();
        let reply = hs.on_payload(CHANNEL_COMMON_VERSION, &ver).unwrap();
        assert_eq!(hs.negotiated_common_version(), Some(1));
        assert!(matches!(
            reply.as_slice(),
            [HandshakeAction::SendPayload { channel, .. }] if channel == CHANNEL_COMMON_REGISTER
        ));

        let creg = CommonRegisterPayload {
            version: 1,
            protocol: CommonRegisterPayload::PROTOCOL_CONFIGURATION.into(),
            channels: [CHANNEL_REGISTRY_SYNC.to_owned()].into_iter().collect(),
        }
        .encode()
        .unwrap();
        hs.on_payload(CHANNEL_COMMON_REGISTER, &creg).unwrap();

        // Probe pong emits fabric:registry/sync; FinishConfiguration waits for complete ack.
        let sync_actions = hs.on_pong(FABRIC_PING_ID).unwrap();
        assert!(!hs.ready_to_finish());
        assert!(matches!(
            sync_actions.as_slice(),
            [HandshakeAction::SendPayload { channel, .. }] if channel == CHANNEL_REGISTRY_SYNC
        ));
        if let HandshakeAction::SendPayload { data, .. } = &sync_actions[0] {
            let decoded = RegistrySyncPayload::decode(data).unwrap();
            assert_eq!(
                decoded.registries["minecraft:block"].entries["mymod:ruby_block"],
                0
            );
        }

        // Complete ack unlocks FinishConfiguration.
        let ack = hs
            .on_payload(
                CHANNEL_REGISTRY_SYNC_COMPLETE,
                &SyncCompletePayload.encode(),
            )
            .unwrap();
        assert_eq!(ack, vec![HandshakeAction::ReadyToFinish]);
        assert!(hs.ready_to_finish());
        assert!(hs.sync_complete());
    }

    #[test]
    fn large_registry_sync_splits_and_reassembles_byte_for_byte() {
        let mut entries = BTreeMap::new();
        for i in 0..70_000i32 {
            entries.insert(format!("mod_{}:block_with_long_name_{i:06}", i % 16), i);
        }
        let mut registries = BTreeMap::new();
        registries.insert(
            "minecraft:block".into(),
            RegistrySyncSection {
                attributes: 0,
                entries,
            },
        );
        let payload = RegistrySyncPayload { registries };
        let expected_raw = payload.encode().unwrap();
        assert!(expected_raw.len() > 2_097_151);

        let cfg = FabricHandshakeConfig {
            registry_sync: payload.clone(),
            required_modded_registries: vec!["minecraft:block".into()],
            ..FabricHandshakeConfig::default()
        };
        let mut hs = FabricHandshakeState::new(cfg);
        hs.start().unwrap();
        let ver = CommonVersionPayload { versions: vec![1] }.encode().unwrap();
        hs.on_payload(CHANNEL_COMMON_VERSION, &ver).unwrap();

        let actions = hs.on_pong(FABRIC_PING_ID).unwrap();
        assert!(actions.len() >= 3);

        let mut client_reassembler = PayloadReassembler::default();
        let mut finished = None;
        for action in actions {
            match action {
                HandshakeAction::SendPayload { channel, data } => {
                    assert_eq!(channel, CHANNEL_FABRIC_SPLIT);
                    assert!(data.len() <= SAFE_S2C_SPLIT_SIZE);
                    finished = client_reassembler.push_chunk(&data).unwrap();
                }
                other => panic!("unexpected action: {other:?}"),
            }
        }
        let full = finished.expect("client should reassemble full RegistrySyncPayload");
        assert_eq!(full, expected_raw);
        assert_eq!(RegistrySyncPayload::decode(&full).unwrap(), payload);
    }

    #[test]
    fn incompatible_common_version_rejected_and_payload_registrar_routes() {
        let mut hs = FabricHandshakeState::new(FabricHandshakeConfig::default());
        hs.start().unwrap();
        let bad = CommonVersionPayload { versions: vec![99] }
            .encode()
            .unwrap();
        let actions = hs.on_payload(CHANNEL_COMMON_VERSION, &bad).unwrap();
        assert!(matches!(
            actions.as_slice(),
            [HandshakeAction::Reject { reason }] if reason.contains("99")
        ));
        assert!(!hs.ready_to_finish());

        // PayloadRegistrar routing, direction, and max-bytes guards.
        let mut registrar = PayloadRegistrar::new();
        registrar
            .register(
                PayloadPhase::Play,
                "mymod:echo",
                PayloadDirection::Both,
                16,
                Some(Arc::new(|bytes| Ok(Some(bytes.to_vec())))),
            )
            .unwrap();
        assert!(matches!(
            registrar.register(
                PayloadPhase::Play,
                "mymod:echo",
                PayloadDirection::C2S,
                16,
                None,
            ),
            Err(HandshakeError::DuplicateChannel { .. })
        ));
        assert_eq!(
            registrar.announced_channels(PayloadPhase::Play),
            ["mymod:echo".to_owned()].into_iter().collect()
        );
        assert_eq!(
            registrar
                .route_c2s(PayloadPhase::Play, "mymod:echo", b"ping")
                .unwrap(),
            Some(b"ping".to_vec())
        );
        assert!(matches!(
            registrar.route_c2s(PayloadPhase::Play, "mymod:echo", &[0u8; 17]),
            Err(HandshakeError::PayloadTooLarge { .. })
        ));
        registrar
            .validate_s2c(PayloadPhase::Play, "mymod:echo", 16)
            .unwrap();
        assert!(matches!(
            registrar.validate_s2c(PayloadPhase::Play, "mymod:echo", 17),
            Err(HandshakeError::PayloadTooLarge { .. })
        ));
    }

    #[test]
    fn split_reassembled_queue_preserves_back_to_back_payloads_fifo() {
        let mut hs = FabricHandshakeState::new(FabricHandshakeConfig::default());
        hs.start().unwrap();
        let first = b"first-split-body".to_vec();
        let second = b"second-split-body".to_vec();
        for chunk in split_payload(&first, 8).unwrap() {
            hs.on_payload(CHANNEL_FABRIC_SPLIT, &chunk).unwrap();
        }
        for chunk in split_payload(&second, 8).unwrap() {
            hs.on_payload(CHANNEL_FABRIC_SPLIT, &chunk).unwrap();
        }
        assert_eq!(hs.take_reassembled(), Some(first));
        assert_eq!(hs.take_reassembled(), Some(second));
        assert_eq!(hs.take_reassembled(), None);

        // Enforce queue byte cap when peer sends completed split payloads faster than drained.
        let cfg = FabricHandshakeConfig {
            max_reassembled_bytes: 16,
            ..FabricHandshakeConfig::default()
        };
        let mut bounded = FabricHandshakeState::new(cfg);
        bounded.start().unwrap();
        for chunk in split_payload(b"0123456789", 8).unwrap() {
            bounded.on_payload(CHANNEL_FABRIC_SPLIT, &chunk).unwrap();
        }
        let err = split_payload(b"abcdefghij", 8)
            .unwrap()
            .into_iter()
            .find_map(|chunk| bounded.on_payload(CHANNEL_FABRIC_SPLIT, &chunk).err())
            .expect("second payload exceeding queue byte cap should fail");
        assert!(matches!(err, HandshakeError::ReassembledQueueFull { .. }));
    }
}
