//! Pure-Rust Fabric `26.4.1` protocol wire codecs.
//!
//! Byte layouts and limits are verified directly against `fabric-api-0.170.1+26.4.1`
//! (`fabric-networking-api-v1` `6.4.11`, `fabric-registry-sync-v0` `8.1.17`):
//! - `ClientboundPingPacket(0x00FA_B71C)` (`16_430_876`) configuration-phase probe
//! - `minecraft:register` / `minecraft:unregister` (`RegistrationPayload`)
//! - `c:version` (`CommonVersionPayload`)
//! - `c:register` (`CommonRegisterPayload`)
//! - `fabric:split` (`FabricPacketSplitter` / `FabricSplitPacketPayload`)
//! - `fabric:registry/sync` (`RegistrySyncPayload`, bulk run-length delta encoding)
//! - `fabric:registry/sync/complete` (`SyncCompletePayload`, 0-byte unit payload)

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Magic ping ID sent by `ServerConfigurationNetworkAddon` in Fabric Networking API.
pub const FABRIC_PING_ID: i32 = 0x00FA_B71C;

/// `AbstractChanneledNetworkAddon.MAX_CHANNELS` (`fabric.networking.maxChannels`).
pub const MAX_CHANNELS: usize = 8_192;

/// `AbstractChanneledNetworkAddon.MAX_CHANNEL_NAME_LENGTH` (`fabric.networking.maxChannelNameLength`).
pub const MAX_CHANNEL_NAME_LEN: usize = 128;

/// `CommonVersionPayload.MAX_VERSIONS`.
pub const MAX_COMMON_VERSIONS: usize = 128;

/// `FabricPacketSplitter.SAFE_S2C_SPLIT_SIZE` (1 MiB).
pub const SAFE_S2C_SPLIT_SIZE: usize = 1_048_576;

/// `FabricPacketSplitter.SAFE_C2S_SPLIT_SIZE` (32 KiB - 1).
pub const SAFE_C2S_SPLIT_SIZE: usize = 32_767;

/// `CommonPacketsImpl.SUPPORTED_COMMON_PACKET_VERSIONS`.
pub const COMMON_VERSION_SUPPORTED: &[i32] = &[1];

/// Maximum default reassembled packet size (8 MiB), guarding against unbounded allocations.
pub const DEFAULT_MAX_REASSEMBLED_BYTES: usize = 8 * 1024 * 1024;

/// Maximum UTF-8 string length accepted by default Minecraft `FriendlyByteBuf.readUtf()`.
pub const DEFAULT_MAX_UTF_LEN: usize = 32_767;

/// Maximum registries or entries permitted in a single decoded `RegistrySyncPayload`.
pub const MAX_REGISTRY_COUNT: usize = 4_096;
pub const MAX_REGISTRY_ENTRIES: usize = 1_000_000;

/// Registry attribute bit `0`: `RegistryAttribute.OPTIONAL`.
pub const REGISTRY_ATTR_OPTIONAL: u8 = 0x01;

/// Canonical Fabric / Minecraft plugin-channel identifiers.
pub const CHANNEL_REGISTER: &str = "minecraft:register";
pub const CHANNEL_UNREGISTER: &str = "minecraft:unregister";
pub const CHANNEL_COMMON_VERSION: &str = "c:version";
pub const CHANNEL_COMMON_REGISTER: &str = "c:register";
pub const CHANNEL_FABRIC_SPLIT: &str = "fabric:split";
pub const CHANNEL_REGISTRY_SYNC: &str = "fabric:registry/sync";
pub const CHANNEL_REGISTRY_SYNC_COMPLETE: &str = "fabric:registry/sync/complete";

/// Default namespace compressed to `""` on the `fabric:registry/sync` wire format.
const DEFAULT_NAMESPACE: &str = "minecraft";

/// Errors returned while encoding or decoding Fabric wire payloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    UnexpectedEof,
    VarIntTooLong,
    TrailingBytes(usize),
    InvalidUtf8(String),
    StringTooLong {
        len: usize,
        max: usize,
    },
    InvalidIdentifier(String),
    CountExceeded {
        kind: &'static str,
        count: usize,
        max: usize,
    },
    NegativeLength {
        kind: &'static str,
        value: i32,
    },
    InvalidProtocol(String),
    PayloadTooLarge {
        size: usize,
        max: usize,
    },
    InvalidChunkSize(usize),
    EmptyChunk,
    UnexpectedContinuation,
    MissingHeader,
    Overflow(&'static str),
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof => f.write_str("unexpected end of buffer"),
            Self::VarIntTooLong => f.write_str("VarInt exceeds 5 bytes"),
            Self::TrailingBytes(n) => write!(f, "unexpected {n} trailing byte(s)"),
            Self::InvalidUtf8(msg) => write!(f, "invalid UTF-8: {msg}"),
            Self::StringTooLong { len, max } => {
                write!(f, "string length {len} exceeds maximum {max}")
            }
            Self::InvalidIdentifier(id) => write!(f, "invalid resource identifier `{id}`"),
            Self::CountExceeded { kind, count, max } => {
                write!(f, "{kind} count {count} exceeds maximum {max}")
            }
            Self::NegativeLength { kind, value } => {
                write!(f, "negative {kind} length {value}")
            }
            Self::InvalidProtocol(proto) => {
                write!(
                    f,
                    "invalid c:register protocol `{proto}` (expected `configuration` or `play`)"
                )
            }
            Self::PayloadTooLarge { size, max } => {
                write!(f, "payload size {size} exceeds maximum {max}")
            }
            Self::InvalidChunkSize(size) => {
                write!(
                    f,
                    "split chunk size {size} is too small (must exceed 5 bytes)"
                )
            }
            Self::EmptyChunk => f.write_str("received empty fabric:split chunk"),
            Self::UnexpectedContinuation => {
                f.write_str("received split continuation without active header")
            }
            Self::MissingHeader => f.write_str("first split chunk lacks complete length header"),
            Self::Overflow(ctx) => write!(f, "integer overflow in {ctx}"),
        }
    }
}

impl std::error::Error for WireError {}

/// Write a standard Minecraft 32-bit VarInt (two's-complement, 1..=5 bytes).
pub fn write_varint(out: &mut Vec<u8>, value: i32) {
    let mut v = value as u32;
    loop {
        if (v & !0x7F) == 0 {
            out.push(v as u8);
            return;
        }
        out.push(((v & 0x7F) | 0x80) as u8);
        v >>= 7;
    }
}

/// Encoded byte length of a Minecraft 32-bit VarInt.
pub fn varint_len(value: i32) -> usize {
    let mut v = value as u32;
    let mut n = 1;
    while (v & !0x7F) != 0 {
        v >>= 7;
        n += 1;
    }
    n
}

/// Write a length-prefixed UTF-8 string (Minecraft `FriendlyByteBuf.writeUtf`).
pub fn write_utf(out: &mut Vec<u8>, s: &str, max_bytes: usize) -> Result<(), WireError> {
    if s.len() > max_bytes {
        return Err(WireError::StringTooLong {
            len: s.len(),
            max: max_bytes,
        });
    }
    let len = i32::try_from(s.len()).map_err(|_| WireError::Overflow("string length"))?;
    write_varint(out, len);
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

/// Strict zero-copy Minecraft buffer reader.
pub struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    pub fn finish(&self) -> Result<(), WireError> {
        let rem = self.remaining();
        if rem == 0 {
            Ok(())
        } else {
            Err(WireError::TrailingBytes(rem))
        }
    }

    pub fn read_u8(&mut self) -> Result<u8, WireError> {
        let b = *self.bytes.get(self.pos).ok_or(WireError::UnexpectedEof)?;
        self.pos += 1;
        Ok(b)
    }

    pub fn read_varint(&mut self) -> Result<i32, WireError> {
        let mut value = 0u32;
        let mut shift = 0u32;
        loop {
            let byte = self.read_u8()?;
            if shift == 28 && (byte & 0xF0) != 0 {
                // Reject continuation bit and bits beyond bit 31 in the 5th byte.
                return Err(WireError::VarIntTooLong);
            }
            value |= u32::from(byte & 0x7F) << shift;
            if (byte & 0x80) == 0 {
                return Ok(value as i32);
            }
            shift += 7;
            if shift >= 35 {
                return Err(WireError::VarIntTooLong);
            }
        }
    }

    pub fn read_non_negative_varint(&mut self, kind: &'static str) -> Result<usize, WireError> {
        let v = self.read_varint()?;
        if v < 0 {
            return Err(WireError::NegativeLength { kind, value: v });
        }
        Ok(v as usize)
    }

    pub fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], WireError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or(WireError::Overflow("buffer slice"))?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or(WireError::UnexpectedEof)?;
        self.pos = end;
        Ok(slice)
    }

    pub fn read_utf(&mut self, max_bytes: usize) -> Result<String, WireError> {
        let len = self.read_non_negative_varint("string")?;
        if len > max_bytes {
            return Err(WireError::StringTooLong {
                len,
                max: max_bytes,
            });
        }
        let raw = self.read_bytes(len)?;
        std::str::from_utf8(raw)
            .map(str::to_owned)
            .map_err(|e| WireError::InvalidUtf8(e.to_string()))
    }
}

/// Validate a Minecraft `Identifier` (`namespace:path`) up to `DEFAULT_MAX_UTF_LEN`.
pub fn validate_identifier(id: &str) -> Result<(&str, &str), WireError> {
    validate_identifier_with_max(id, DEFAULT_MAX_UTF_LEN)
}

/// Validate a plugin-channel `Identifier` (`namespace:path`) up to `MAX_CHANNEL_NAME_LEN` (`128`).
pub fn validate_channel_id(id: &str) -> Result<(&str, &str), WireError> {
    validate_identifier_with_max(id, MAX_CHANNEL_NAME_LEN)
}

fn validate_identifier_with_max(id: &str, max_len: usize) -> Result<(&str, &str), WireError> {
    if id.is_empty() || id.len() > max_len {
        return Err(WireError::InvalidIdentifier(id.to_owned()));
    }
    let (ns, path) = match id.split_once(':') {
        Some((n, p)) => (n, p),
        None => (DEFAULT_NAMESPACE, id),
    };
    if ns.is_empty() || path.is_empty() || !is_valid_namespace(ns) || !is_valid_path(path) {
        return Err(WireError::InvalidIdentifier(id.to_owned()));
    }
    Ok((ns, path))
}

fn is_valid_namespace(ns: &str) -> bool {
    !ns.is_empty()
        && ns.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
        })
}

fn is_valid_path(path: &str) -> bool {
    !path.is_empty()
        && path.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.' | b'/')
        })
}

fn optimize_namespace(ns: &str) -> &str {
    if ns == DEFAULT_NAMESPACE { "" } else { ns }
}

fn unoptimize_namespace(ns: &str) -> &str {
    if ns.is_empty() { DEFAULT_NAMESPACE } else { ns }
}

/// `minecraft:register` / `minecraft:unregister` payload: NUL-separated identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationPayload {
    pub channels: Vec<String>,
}

impl RegistrationPayload {
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        if self.channels.len() > MAX_CHANNELS {
            return Err(WireError::CountExceeded {
                kind: "channel",
                count: self.channels.len(),
                max: MAX_CHANNELS,
            });
        }
        let mut out = Vec::new();
        for (i, ch) in self.channels.iter().enumerate() {
            validate_channel_id(ch)?;
            if i > 0 {
                out.push(0);
            }
            out.extend_from_slice(ch.as_bytes());
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        if bytes.is_empty() {
            return Ok(Self {
                channels: Vec::new(),
            });
        }
        let mut channels = Vec::new();
        let mut seen = BTreeSet::new();
        for part in bytes.split(|&b| b == 0) {
            if part.is_empty() {
                continue;
            }
            if part.len() > MAX_CHANNEL_NAME_LEN {
                return Err(WireError::StringTooLong {
                    len: part.len(),
                    max: MAX_CHANNEL_NAME_LEN,
                });
            }
            let s = std::str::from_utf8(part).map_err(|e| WireError::InvalidUtf8(e.to_string()))?;
            validate_channel_id(s)?;
            if seen.insert(s.to_owned()) {
                if channels.len() >= MAX_CHANNELS {
                    return Err(WireError::CountExceeded {
                        kind: "channel",
                        count: channels.len() + 1,
                        max: MAX_CHANNELS,
                    });
                }
                channels.push(s.to_owned());
            }
        }
        Ok(Self { channels })
    }
}

/// `c:version` (`CommonVersionPayload`): `VarIntArray` capped at `128` entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonVersionPayload {
    pub versions: Vec<i32>,
}

impl CommonVersionPayload {
    pub fn supported_default() -> Self {
        Self {
            versions: COMMON_VERSION_SUPPORTED.to_vec(),
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        if self.versions.len() > MAX_COMMON_VERSIONS {
            return Err(WireError::CountExceeded {
                kind: "common version",
                count: self.versions.len(),
                max: MAX_COMMON_VERSIONS,
            });
        }
        let mut out = Vec::with_capacity(self.versions.len() * 2 + 1);
        write_varint(&mut out, self.versions.len() as i32);
        for &v in &self.versions {
            write_varint(&mut out, v);
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        let mut r = Reader::new(bytes);
        let count = r.read_non_negative_varint("common version")?;
        if count > MAX_COMMON_VERSIONS {
            return Err(WireError::CountExceeded {
                kind: "common version",
                count,
                max: MAX_COMMON_VERSIONS,
            });
        }
        let mut versions = Vec::with_capacity(count);
        for _ in 0..count {
            versions.push(r.read_varint()?);
        }
        r.finish()?;
        Ok(Self { versions })
    }

    /// Return the highest version shared with `supported`, if any.
    pub fn highest_common(&self, supported: &[i32]) -> Option<i32> {
        self.versions
            .iter()
            .copied()
            .filter(|v| supported.contains(v))
            .max()
    }
}

/// `c:register` (`CommonRegisterPayload`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonRegisterPayload {
    pub version: i32,
    pub protocol: String,
    pub channels: BTreeSet<String>,
}

impl CommonRegisterPayload {
    pub const PROTOCOL_CONFIGURATION: &'static str = "configuration";
    pub const PROTOCOL_PLAY: &'static str = "play";

    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        if self.protocol != Self::PROTOCOL_CONFIGURATION && self.protocol != Self::PROTOCOL_PLAY {
            return Err(WireError::InvalidProtocol(self.protocol.clone()));
        }
        if self.channels.len() > MAX_CHANNELS {
            return Err(WireError::CountExceeded {
                kind: "channel",
                count: self.channels.len(),
                max: MAX_CHANNELS,
            });
        }
        let mut out = Vec::new();
        write_varint(&mut out, self.version);
        write_utf(&mut out, &self.protocol, DEFAULT_MAX_UTF_LEN)?;
        write_varint(&mut out, self.channels.len() as i32);
        for ch in &self.channels {
            validate_channel_id(ch)?;
            write_utf(&mut out, ch, MAX_CHANNEL_NAME_LEN)?;
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        let mut r = Reader::new(bytes);
        let version = r.read_varint()?;
        let protocol = r.read_utf(DEFAULT_MAX_UTF_LEN)?;
        if protocol != Self::PROTOCOL_CONFIGURATION && protocol != Self::PROTOCOL_PLAY {
            return Err(WireError::InvalidProtocol(protocol));
        }
        let count = r.read_non_negative_varint("channel")?;
        if count > MAX_CHANNELS {
            return Err(WireError::CountExceeded {
                kind: "channel",
                count,
                max: MAX_CHANNELS,
            });
        }
        let mut channels = BTreeSet::new();
        for _ in 0..count {
            let ch = r.read_utf(MAX_CHANNEL_NAME_LEN)?;
            validate_channel_id(&ch)?;
            channels.insert(ch);
        }
        r.finish()?;
        Ok(Self {
            version,
            protocol,
            channels,
        })
    }
}

/// One registry section inside a `RegistrySyncPayload`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySyncSection {
    /// Raw attribute flags byte (bit `0` = `REGISTRY_ATTR_OPTIONAL`).
    pub attributes: u8,
    /// Map of full entry identifier (`namespace:path`) -> raw numeric ID.
    pub entries: BTreeMap<String, i32>,
}

impl RegistrySyncSection {
    /// Returns `true` when `REGISTRY_ATTR_OPTIONAL` is set.
    pub fn is_optional(&self) -> bool {
        (self.attributes & REGISTRY_ATTR_OPTIONAL) != 0
    }
}

/// `fabric:registry/sync` (`RegistrySyncPayload`) using Fabric 26.x bulk run-length delta encoding.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistrySyncPayload {
    /// Map of full registry identifier (`namespace:path`) -> section.
    pub registries: BTreeMap<String, RegistrySyncSection>,
}

impl RegistrySyncPayload {
    /// Encode into the exact Fabric `26.4.1` `RegistrySyncPayload` wire format.
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        if self.registries.len() > MAX_REGISTRY_COUNT {
            return Err(WireError::CountExceeded {
                kind: "registry",
                count: self.registries.len(),
                max: MAX_REGISTRY_COUNT,
            });
        }

        // Group registries by namespace (`""` for `minecraft`).
        let mut by_reg_ns: BTreeMap<&str, Vec<(&str, &RegistrySyncSection)>> = BTreeMap::new();
        for (reg_id, section) in &self.registries {
            let (ns, path) = validate_identifier(reg_id)?;
            by_reg_ns
                .entry(optimize_namespace(ns))
                .or_default()
                .push((path, section));
        }

        let mut out = Vec::new();
        write_varint(&mut out, by_reg_ns.len() as i32);

        let mut total_entries = 0usize;
        for (reg_ns, regs) in by_reg_ns {
            write_utf(&mut out, reg_ns, DEFAULT_MAX_UTF_LEN)?;
            write_varint(&mut out, regs.len() as i32);

            for (reg_path, section) in regs {
                write_utf(&mut out, reg_path, DEFAULT_MAX_UTF_LEN)?;
                out.push(section.attributes);

                total_entries = total_entries
                    .checked_add(section.entries.len())
                    .ok_or(WireError::Overflow("registry entry count"))?;
                if total_entries > MAX_REGISTRY_ENTRIES {
                    return Err(WireError::CountExceeded {
                        kind: "registry entry",
                        count: total_entries,
                        max: MAX_REGISTRY_ENTRIES,
                    });
                }

                // Group entries by namespace (`""` for `minecraft`), sorted by raw ID inside each.
                let mut by_entry_ns: BTreeMap<&str, Vec<(i32, &str)>> = BTreeMap::new();
                for (entry_id, &raw_id) in &section.entries {
                    let (ens, epath) = validate_identifier(entry_id)?;
                    by_entry_ns
                        .entry(optimize_namespace(ens))
                        .or_default()
                        .push((raw_id, epath));
                }

                write_varint(&mut out, by_entry_ns.len() as i32);
                let mut last_id = 0i32;

                for (entry_ns, mut entries) in by_entry_ns {
                    entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));

                    // Split into contiguous raw-ID runs (`id == prev_id + 1`).
                    let mut runs: Vec<Vec<(i32, &str)>> = Vec::new();
                    for item in entries {
                        let continues = runs
                            .last()
                            .and_then(|r| r.last())
                            .is_some_and(|&(prev, _)| prev.checked_add(1) == Some(item.0));
                        if continues {
                            runs.last_mut().expect("non-empty").push(item);
                        } else {
                            runs.push(vec![item]);
                        }
                    }

                    write_utf(&mut out, entry_ns, DEFAULT_MAX_UTF_LEN)?;
                    write_varint(&mut out, runs.len() as i32);

                    for run in runs {
                        let first_id = run[0].0;
                        let delta = first_id.wrapping_sub(last_id);
                        write_varint(&mut out, delta);
                        write_varint(&mut out, run.len() as i32);
                        for (id, path) in run {
                            write_utf(&mut out, path, DEFAULT_MAX_UTF_LEN)?;
                            last_id = id;
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// Decode a Fabric `26.4.1` `RegistrySyncPayload` with strict bounds checks.
    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        let mut r = Reader::new(bytes);
        let reg_ns_count = r.read_non_negative_varint("registry namespace")?;
        if reg_ns_count > MAX_REGISTRY_COUNT {
            return Err(WireError::CountExceeded {
                kind: "registry namespace",
                count: reg_ns_count,
                max: MAX_REGISTRY_COUNT,
            });
        }

        let mut registries = BTreeMap::new();
        let mut total_entries = 0usize;

        for _ in 0..reg_ns_count {
            let raw_reg_ns = r.read_utf(DEFAULT_MAX_UTF_LEN)?;
            let reg_ns = unoptimize_namespace(&raw_reg_ns);
            if !is_valid_namespace(reg_ns) {
                return Err(WireError::InvalidIdentifier(raw_reg_ns));
            }
            let reg_count = r.read_non_negative_varint("registry")?;
            if registries.len().saturating_add(reg_count) > MAX_REGISTRY_COUNT {
                return Err(WireError::CountExceeded {
                    kind: "registry",
                    count: registries.len().saturating_add(reg_count),
                    max: MAX_REGISTRY_COUNT,
                });
            }

            for _ in 0..reg_count {
                let reg_path = r.read_utf(DEFAULT_MAX_UTF_LEN)?;
                if !is_valid_path(&reg_path) {
                    return Err(WireError::InvalidIdentifier(format!("{reg_ns}:{reg_path}")));
                }
                let attributes = r.read_u8()?;
                let entry_ns_count = r.read_non_negative_varint("entry namespace")?;
                if entry_ns_count > MAX_REGISTRY_ENTRIES {
                    return Err(WireError::CountExceeded {
                        kind: "entry namespace",
                        count: entry_ns_count,
                        max: MAX_REGISTRY_ENTRIES,
                    });
                }

                let mut entries = BTreeMap::new();
                let mut last_id = 0i32;

                for _ in 0..entry_ns_count {
                    let raw_entry_ns = r.read_utf(DEFAULT_MAX_UTF_LEN)?;
                    let entry_ns = unoptimize_namespace(&raw_entry_ns);
                    if !is_valid_namespace(entry_ns) {
                        return Err(WireError::InvalidIdentifier(raw_entry_ns));
                    }
                    let group_count = r.read_non_negative_varint("entry run group")?;
                    if group_count > MAX_REGISTRY_ENTRIES {
                        return Err(WireError::CountExceeded {
                            kind: "entry run group",
                            count: group_count,
                            max: MAX_REGISTRY_ENTRIES,
                        });
                    }

                    for _ in 0..group_count {
                        let delta = r.read_varint()?;
                        let run_len = r.read_non_negative_varint("entry run")?;
                        total_entries = total_entries
                            .checked_add(run_len)
                            .ok_or(WireError::Overflow("registry entry count"))?;
                        if total_entries > MAX_REGISTRY_ENTRIES {
                            return Err(WireError::CountExceeded {
                                kind: "registry entry",
                                count: total_entries,
                                max: MAX_REGISTRY_ENTRIES,
                            });
                        }

                        let mut id = last_id.wrapping_add(delta).wrapping_sub(1);
                        for _ in 0..run_len {
                            id = id.wrapping_add(1);
                            let entry_path = r.read_utf(DEFAULT_MAX_UTF_LEN)?;
                            if !is_valid_path(&entry_path) {
                                return Err(WireError::InvalidIdentifier(format!(
                                    "{entry_ns}:{entry_path}"
                                )));
                            }
                            entries.insert(format!("{entry_ns}:{entry_path}"), id);
                        }
                        last_id = id;
                    }
                }

                registries.insert(
                    format!("{reg_ns}:{reg_path}"),
                    RegistrySyncSection {
                        attributes,
                        entries,
                    },
                );
            }
        }

        r.finish()?;
        Ok(Self { registries })
    }
}

/// `fabric:registry/sync/complete` (`SyncCompletePayload`): exact 0-byte unit payload.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SyncCompletePayload;

impl SyncCompletePayload {
    pub fn encode(self) -> Vec<u8> {
        Vec::new()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        if bytes.is_empty() {
            Ok(Self)
        } else {
            Err(WireError::TrailingBytes(bytes.len()))
        }
    }
}

/// Split an encoded payload into `fabric:split` chunks matching `FabricPacketSplitter`.
///
/// The first chunk begins with `VarInt(payload.len())` followed by up to
/// `max_chunk - varint_len` payload bytes; subsequent chunks carry raw bytes up to
/// `max_chunk` bytes each.
pub fn split_payload(payload: &[u8], max_chunk: usize) -> Result<Vec<Vec<u8>>, WireError> {
    if max_chunk <= 5 {
        return Err(WireError::InvalidChunkSize(max_chunk));
    }
    let total_i32 =
        i32::try_from(payload.len()).map_err(|_| WireError::Overflow("split length"))?;
    let header_len = varint_len(total_i32);
    let first_data = (max_chunk - header_len).min(payload.len());

    let mut chunks = Vec::new();
    let mut first = Vec::with_capacity(header_len + first_data);
    write_varint(&mut first, total_i32);
    first.extend_from_slice(&payload[..first_data]);
    chunks.push(first);

    let mut offset = first_data;
    while offset < payload.len() {
        let end = (offset + max_chunk).min(payload.len());
        chunks.push(payload[offset..end].to_vec());
        offset = end;
    }
    Ok(chunks)
}

/// Bounded reassembler for incoming `fabric:split` chunks.
#[derive(Debug, Clone)]
pub struct PayloadReassembler {
    max_total_bytes: usize,
    expected_len: Option<usize>,
    buffer: Vec<u8>,
}

impl Default for PayloadReassembler {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_REASSEMBLED_BYTES)
    }
}

impl PayloadReassembler {
    pub fn new(max_total_bytes: usize) -> Self {
        Self {
            max_total_bytes,
            expected_len: None,
            buffer: Vec::new(),
        }
    }

    /// Clear any in-progress reassembly state.
    pub fn reset(&mut self) {
        self.expected_len = None;
        self.buffer.clear();
    }

    /// Feed one `fabric:split` chunk. Returns `Ok(Some(full_payload))` when complete.
    pub fn push_chunk(&mut self, chunk: &[u8]) -> Result<Option<Vec<u8>>, WireError> {
        if chunk.is_empty() {
            return Err(WireError::EmptyChunk);
        }

        let data = match self.expected_len {
            None => {
                let mut r = Reader::new(chunk);
                let total = match r.read_non_negative_varint("split payload") {
                    Ok(v) => v,
                    Err(WireError::UnexpectedEof) => return Err(WireError::MissingHeader),
                    Err(e) => return Err(e),
                };
                if total > self.max_total_bytes {
                    return Err(WireError::PayloadTooLarge {
                        size: total,
                        max: self.max_total_bytes,
                    });
                }
                self.expected_len = Some(total);
                self.buffer.clear();
                self.buffer.reserve(total.min(chunk.len()));
                &chunk[r.pos..]
            }
            Some(_) => chunk,
        };

        let expected = self.expected_len.expect("expected_len initialized");
        let new_len = self
            .buffer
            .len()
            .checked_add(data.len())
            .ok_or(WireError::Overflow("reassembled size"))?;
        if new_len > expected {
            self.reset();
            return Err(WireError::PayloadTooLarge {
                size: new_len,
                max: expected,
            });
        }
        self.buffer.extend_from_slice(data);
        if self.buffer.len() == expected {
            let complete = std::mem::take(&mut self.buffer);
            self.expected_len = None;
            Ok(Some(complete))
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_fabric_26_4_1_bytecode() {
        assert_eq!(FABRIC_PING_ID, 16_430_876);
        assert_eq!(MAX_CHANNELS, 8_192);
        assert_eq!(MAX_CHANNEL_NAME_LEN, 128);
        assert_eq!(SAFE_S2C_SPLIT_SIZE, 1_048_576);
        assert_eq!(SAFE_C2S_SPLIT_SIZE, 32_767);
        assert_eq!(COMMON_VERSION_SUPPORTED, &[1]);
    }

    #[test]
    fn varint_round_trip_and_rejects_overlong() {
        for v in [0, 1, 127, 128, 300, 16_384, -1, i32::MIN, i32::MAX] {
            let mut buf = Vec::new();
            write_varint(&mut buf, v);
            assert_eq!(buf.len(), varint_len(v));
            let mut r = Reader::new(&buf);
            assert_eq!(r.read_varint().unwrap(), v);
            r.finish().unwrap();
        }
        // 6 continuation bytes must fail as VarIntTooLong.
        let mut r = Reader::new(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01]);
        assert_eq!(r.read_varint(), Err(WireError::VarIntTooLong));
        // 5th byte with bit >= 4 set must also fail.
        let mut r2 = Reader::new(&[0x80, 0x80, 0x80, 0x80, 0x10]);
        assert_eq!(r2.read_varint(), Err(WireError::VarIntTooLong));
    }

    #[test]
    fn registration_payload_round_trip_and_bounds() {
        let reg = RegistrationPayload {
            channels: vec![
                "fabric:registry/sync".into(),
                "mymod:custom_event".into(),
                "c:version".into(),
            ],
        };
        let encoded = reg.encode().unwrap();
        assert_eq!(RegistrationPayload::decode(&encoded).unwrap(), reg);
        assert_eq!(
            RegistrationPayload::decode(&[]).unwrap().channels,
            Vec::<String>::new()
        );

        let too_many = RegistrationPayload {
            channels: (0..=MAX_CHANNELS).map(|i| format!("m:c{i}")).collect(),
        };
        assert!(matches!(
            too_many.encode(),
            Err(WireError::CountExceeded { .. })
        ));
    }

    #[test]
    fn common_version_and_register_round_trip() {
        let ver = CommonVersionPayload::supported_default();
        let bytes = ver.encode().unwrap();
        let decoded = CommonVersionPayload::decode(&bytes).unwrap();
        assert_eq!(decoded, ver);
        assert_eq!(decoded.highest_common(&[1, 2]), Some(1));
        assert_eq!(decoded.highest_common(&[2]), None);

        let mut trailing = bytes;
        trailing.push(0xFF);
        assert_eq!(
            CommonVersionPayload::decode(&trailing),
            Err(WireError::TrailingBytes(1))
        );

        let reg = CommonRegisterPayload {
            version: 1,
            protocol: CommonRegisterPayload::PROTOCOL_CONFIGURATION.into(),
            channels: ["fabric:registry/sync", "c:register"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
        };
        let bytes = reg.encode().unwrap();
        assert_eq!(CommonRegisterPayload::decode(&bytes).unwrap(), reg);

        let bad_proto = CommonRegisterPayload {
            version: 1,
            protocol: "login".into(),
            channels: BTreeSet::new(),
        };
        assert!(matches!(
            bad_proto.encode(),
            Err(WireError::InvalidProtocol(_))
        ));
    }

    #[test]
    fn registry_sync_bulk_delta_round_trip_and_negative_deltas() {
        let mut registries = BTreeMap::new();
        let mut blocks = BTreeMap::new();
        blocks.insert("minecraft:air".into(), 0);
        blocks.insert("minecraft:stone".into(), 1);
        blocks.insert("minecraft:dirt".into(), 2);
        blocks.insert("minecraft:oak_planks".into(), 10);
        blocks.insert("mymod:ruby_block".into(), 3); // forces negative delta from 10 -> 3!
        blocks.insert("mymod:sapphire_block".into(), 4);
        registries.insert(
            "minecraft:block".into(),
            RegistrySyncSection {
                attributes: 0,
                entries: blocks,
            },
        );
        let mut custom = BTreeMap::new();
        custom.insert("mymod:widget".into(), 0);
        registries.insert(
            "mymod:widgets".into(),
            RegistrySyncSection {
                attributes: REGISTRY_ATTR_OPTIONAL,
                entries: custom,
            },
        );

        let payload = RegistrySyncPayload { registries };
        let encoded = payload.encode().unwrap();
        let decoded = RegistrySyncPayload::decode(&encoded).unwrap();
        assert_eq!(decoded, payload);
        assert!(!decoded.registries["minecraft:block"].is_optional());
        assert!(decoded.registries["mymod:widgets"].is_optional());

        // Verify `minecraft` namespace was compressed to `""` on the wire.
        let mut r = Reader::new(&encoded);
        assert_eq!(r.read_varint().unwrap(), 2); // 2 registry namespaces
        assert_eq!(r.read_utf(DEFAULT_MAX_UTF_LEN).unwrap(), "");
    }

    #[test]
    fn long_registry_entry_id_round_trips_while_channel_id_stays_capped() {
        let long_id = format!("mymod:{}", "a".repeat(200));
        assert!(long_id.len() > MAX_CHANNEL_NAME_LEN);

        // Channel payloads must still reject > 128-byte identifiers.
        let reg = RegistrationPayload {
            channels: vec![long_id.clone()],
        };
        assert!(matches!(reg.encode(), Err(WireError::InvalidIdentifier(_))));

        let mut entries = BTreeMap::new();
        entries.insert(long_id, 0);
        let mut registries = BTreeMap::new();
        registries.insert(
            "minecraft:block".into(),
            RegistrySyncSection {
                attributes: 0,
                entries,
            },
        );
        let payload = RegistrySyncPayload { registries };
        let encoded = payload.encode().unwrap();
        assert_eq!(RegistrySyncPayload::decode(&encoded).unwrap(), payload);
    }

    #[test]
    fn sync_complete_is_exact_zero_bytes() {
        assert!(SyncCompletePayload.encode().is_empty());
        assert_eq!(
            SyncCompletePayload::decode(&[]).unwrap(),
            SyncCompletePayload
        );
        assert_eq!(
            SyncCompletePayload::decode(&[0]),
            Err(WireError::TrailingBytes(1))
        );
    }

    #[test]
    fn split_and_reassemble_multi_mib_registry_sync_payload() {
        // Build a synthetic RegistrySyncPayload strictly larger than 2,097,151 bytes.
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
        let raw = payload.encode().unwrap();
        assert!(
            raw.len() > 2_097_151,
            "expected > 2,097,151 bytes, got {}",
            raw.len()
        );

        let chunks = split_payload(&raw, SAFE_S2C_SPLIT_SIZE).unwrap();
        assert!(chunks.len() >= 3);
        assert!(chunks.iter().all(|c| c.len() <= SAFE_S2C_SPLIT_SIZE));

        let mut reassembler = PayloadReassembler::default();
        let mut result = None;
        for chunk in &chunks {
            assert!(result.is_none(), "reassembler completed before last chunk");
            result = reassembler.push_chunk(chunk).unwrap();
        }
        let reassembled = result.expect("reassembly should complete on final chunk");
        assert_eq!(reassembled, raw);
        assert_eq!(RegistrySyncPayload::decode(&reassembled).unwrap(), payload);

        // C2S size bound + DoS total-size guard.
        let mut capped = PayloadReassembler::new(1_024);
        assert!(matches!(
            capped.push_chunk(&chunks[0]),
            Err(WireError::PayloadTooLarge { .. })
        ));
        assert!(matches!(
            split_payload(&raw, 4),
            Err(WireError::InvalidChunkSize(4))
        ));
    }
}
