//! Bijective Fabric registry store (`raw_id <-> Identifier`) with deterministic raw-ID
//! allocation, freeze enforcement, Fabric 26.4.1 attribute flags, and JSON snapshot persistence.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Default namespace applied when parsing an unqualified identifier (e.g. `"stone"`).
pub const DEFAULT_NAMESPACE: &str = "minecraft";

/// Current JSON format version emitted by [`StoreSnapshot`].
pub const STORE_SNAPSHOT_VERSION: u32 = 1;

/// Validated `namespace:path` resource identifier.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Identifier {
    full: String,
    colon: usize,
}

impl Identifier {
    /// Construct a validated identifier from explicit `namespace` and `path` segments.
    pub fn new(namespace: &str, path: &str) -> Result<Self, IdentifierError> {
        if namespace.is_empty() || !namespace.bytes().all(is_valid_namespace_byte) {
            return Err(IdentifierError::InvalidNamespace(namespace.to_owned()));
        }
        if path.is_empty() || !path.bytes().all(is_valid_path_byte) {
            return Err(IdentifierError::InvalidPath(path.to_owned()));
        }
        let mut full = String::with_capacity(namespace.len() + 1 + path.len());
        full.push_str(namespace);
        let colon = full.len();
        full.push(':');
        full.push_str(path);
        Ok(Self { full, colon })
    }

    /// Construct a `minecraft:<path>` identifier.
    pub fn minecraft(path: &str) -> Result<Self, IdentifierError> {
        Self::new(DEFAULT_NAMESPACE, path)
    }

    /// Parse `"namespace:path"`, defaulting to `minecraft` when `:` is absent.
    pub fn parse(input: &str) -> Result<Self, IdentifierError> {
        if input.is_empty() {
            return Err(IdentifierError::Empty);
        }
        match input.split_once(':') {
            Some((ns, path)) => {
                if path.contains(':') {
                    return Err(IdentifierError::MultipleColons(input.to_owned()));
                }
                Self::new(ns, path)
            }
            None => Self::minecraft(input),
        }
    }

    /// Namespace component before `:`.
    pub fn namespace(&self) -> &str {
        &self.full[..self.colon]
    }

    /// Path component after `:`.
    pub fn path(&self) -> &str {
        &self.full[self.colon + 1..]
    }

    /// Full canonical `"namespace:path"` string.
    pub fn as_str(&self) -> &str {
        &self.full
    }
}

impl fmt::Debug for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.full)
    }
}

impl FromStr for Identifier {
    type Err = IdentifierError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Serialize for Identifier {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.full)
    }
}

impl<'de> Deserialize<'de> for Identifier {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Identifier::parse(&s).map_err(serde::de::Error::custom)
    }
}

fn is_valid_namespace_byte(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
}

fn is_valid_path_byte(b: u8) -> bool {
    is_valid_namespace_byte(b) || b == b'/'
}

/// Errors produced when validating an [`Identifier`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentifierError {
    Empty,
    MultipleColons(String),
    InvalidNamespace(String),
    InvalidPath(String),
}

impl fmt::Display for IdentifierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("identifier must not be empty"),
            Self::MultipleColons(s) => write!(f, "identifier contains multiple colons: `{s}`"),
            Self::InvalidNamespace(ns) => write!(f, "invalid identifier namespace: `{ns}`"),
            Self::InvalidPath(p) => write!(f, "invalid identifier path: `{p}`"),
        }
    }
}

impl std::error::Error for IdentifierError {}

/// Bitflags describing a registry's sync, modding, and persistence properties.
///
/// Bit `0` (`OPTIONAL`) intentionally matches the `fabric-registry-sync-v0` `8.1.17` wire
/// attribute byte on MC `26.4.1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RegistryAttributes(u8);

impl RegistryAttributes {
    /// No flags set.
    pub const NONE: Self = Self(0);
    /// Registry is optional for clients (`fabric:registry/sync` wire byte bit `0`).
    pub const OPTIONAL: Self = Self(1 << 0);
    /// Registry participates in network synchronization.
    pub const SYNCED: Self = Self(1 << 1);
    /// Registry contains mod-added entries.
    pub const MODDED: Self = Self(1 << 2);
    /// Registry IDs have been validated against save data.
    pub const SAVE_DATA_VALIDATED: Self = Self(1 << 3);

    /// Raw bit representation.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Construct flags from raw bits, discarding unknown high bits.
    pub const fn from_bits_truncate(bits: u8) -> Self {
        Self(
            bits & (Self::OPTIONAL.0
                | Self::SYNCED.0
                | Self::MODDED.0
                | Self::SAVE_DATA_VALIDATED.0),
        )
    }

    /// Combine two flag sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns `true` if all flags in `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Set the flags in `other`.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Clear the flags in `other`.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    /// Returns `true` if [`Self::OPTIONAL`] is set.
    pub const fn is_optional(self) -> bool {
        self.contains(Self::OPTIONAL)
    }

    /// Returns `true` if [`Self::SYNCED`] is set.
    pub const fn is_synced(self) -> bool {
        self.contains(Self::SYNCED)
    }

    /// Returns `true` if [`Self::MODDED`] is set.
    pub const fn is_modded(self) -> bool {
        self.contains(Self::MODDED)
    }

    /// Returns `true` if [`Self::SAVE_DATA_VALIDATED`] is set.
    pub const fn is_save_data_validated(self) -> bool {
        self.contains(Self::SAVE_DATA_VALIDATED)
    }

    /// Encode the `fabric:registry/sync` wire attributes byte (bit `0` = `OPTIONAL`).
    pub const fn to_wire_byte(self) -> u8 {
        self.0 & Self::OPTIONAL.0
    }

    /// Decode attributes from a `fabric:registry/sync` wire byte (sets `SYNCED` and `OPTIONAL`
    /// when bit `0` is present).
    pub const fn from_wire_byte(byte: u8) -> Self {
        let mut bits = Self::SYNCED.0;
        if (byte & Self::OPTIONAL.0) != 0 {
            bits |= Self::OPTIONAL.0;
        }
        Self(bits)
    }
}

/// Outcome of calling [`Registry::register`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterOutcome {
    /// Entry was newly inserted with the given raw ID.
    Assigned(i32),
    /// Entry was already registered and kept its existing raw ID.
    Existing(i32),
}

impl RegisterOutcome {
    /// The entry's raw integer ID regardless of whether it was new or preserved.
    pub const fn raw_id(self) -> i32 {
        match self {
            Self::Assigned(id) | Self::Existing(id) => id,
        }
    }
}

/// Non-fatal conflict encountered when reconciling mod entries against a registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryConflict {
    /// The same identifier appeared more than once in the input slice.
    DuplicateEntry { id: Identifier },
    /// Requested raw ID is already bound to a different identifier.
    RawIdInUse {
        raw_id: i32,
        existing: Identifier,
        requested: Identifier,
    },
    /// Identifier is already bound to a different raw ID.
    IdentifierAlreadyBound {
        id: Identifier,
        existing_raw_id: i32,
        requested_raw_id: i32,
    },
}

/// Summary returned by [`RegistryStore::apply_mod_entries`] or [`RegistryStore::apply_pinned_entries`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApplyReport {
    /// Entries already in the registry that kept their existing raw IDs.
    pub preserved: Vec<(i32, Identifier)>,
    /// Newly added entries with their newly assigned raw IDs.
    pub assigned: Vec<(i32, Identifier)>,
    /// Previously saved entries present in the registry before reconciliation that were absent
    /// from the incoming entry list.
    pub missing_saved: Vec<(i32, Identifier)>,
    /// Duplicates or raw-ID binding conflicts detected during reconciliation.
    pub conflicts: Vec<RegistryConflict>,
}

/// Errors returned by [`Registry`] and [`RegistryStore`] operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    Frozen {
        registry: Identifier,
    },
    NegativeRawId {
        registry: Identifier,
        raw_id: i32,
    },
    RawIdOverflow {
        registry: Identifier,
    },
    RawIdConflict {
        registry: Identifier,
        raw_id: i32,
        existing: Identifier,
        requested: Identifier,
    },
    IdentifierConflict {
        registry: Identifier,
        id: Identifier,
        existing_raw_id: i32,
        requested_raw_id: i32,
    },
    UnsupportedSnapshotVersion {
        found: u32,
        expected: u32,
    },
    DuplicateRegistry {
        registry: Identifier,
    },
    Json(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Frozen { registry } => write!(f, "registry `{registry}` is frozen"),
            Self::NegativeRawId { registry, raw_id } => {
                write!(f, "registry `{registry}` rejected negative raw ID {raw_id}")
            }
            Self::RawIdOverflow { registry } => {
                write!(
                    f,
                    "registry `{registry}` exhausted positive i32 raw ID space"
                )
            }
            Self::RawIdConflict {
                registry,
                raw_id,
                existing,
                requested,
            } => write!(
                f,
                "registry `{registry}` raw ID {raw_id} already bound to `{existing}`, cannot bind `{requested}`"
            ),
            Self::IdentifierConflict {
                registry,
                id,
                existing_raw_id,
                requested_raw_id,
            } => write!(
                f,
                "registry `{registry}` identifier `{id}` already bound to {existing_raw_id}, cannot bind {requested_raw_id}"
            ),
            Self::UnsupportedSnapshotVersion { found, expected } => write!(
                f,
                "unsupported registry snapshot version {found} (expected {expected})"
            ),
            Self::DuplicateRegistry { registry } => {
                write!(f, "duplicate registry `{registry}` in snapshot")
            }
            Self::Json(msg) => write!(f, "registry snapshot JSON error: {msg}"),
        }
    }
}

impl std::error::Error for RegistryError {}

/// Single serialized registry entry `(raw_id, id)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryEntrySnapshot {
    pub raw_id: i32,
    pub id: Identifier,
}

/// Serializable snapshot of a single [`Registry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistrySnapshot {
    pub key: Identifier,
    pub attributes: RegistryAttributes,
    pub entries: Vec<RegistryEntrySnapshot>,
}

/// Serializable snapshot of an entire [`RegistryStore`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreSnapshot {
    pub format_version: u32,
    pub registries: Vec<RegistrySnapshot>,
}

/// Bijective `raw_id: i32 <-> Identifier` registry with deterministic ID allocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    key: Identifier,
    attributes: RegistryAttributes,
    frozen: bool,
    next_raw_id: i32,
    id_to_raw: BTreeMap<Identifier, i32>,
    raw_to_id: BTreeMap<i32, Identifier>,
}

impl Registry {
    /// Create an empty, unfrozen registry with the given key and attributes.
    pub fn new(key: Identifier, attributes: RegistryAttributes) -> Self {
        Self {
            key,
            attributes,
            frozen: false,
            next_raw_id: 0,
            id_to_raw: BTreeMap::new(),
            raw_to_id: BTreeMap::new(),
        }
    }

    /// Registry key (e.g. `minecraft:item`).
    pub fn key(&self) -> &Identifier {
        &self.key
    }

    /// Current attribute flags.
    pub fn attributes(&self) -> RegistryAttributes {
        self.attributes
    }

    /// Replace attribute flags.
    pub fn set_attributes(&mut self, attributes: RegistryAttributes) {
        self.attributes = attributes;
    }

    /// Mutable access to attribute flags.
    pub fn attributes_mut(&mut self) -> &mut RegistryAttributes {
        &mut self.attributes
    }

    /// Returns `true` if the registry has been frozen against mutations.
    pub fn is_frozen(&self) -> bool {
        self.frozen
    }

    /// Freeze this registry so further registrations fail with [`RegistryError::Frozen`].
    pub fn freeze(&mut self) {
        self.frozen = true;
    }

    /// Number of registered entries.
    pub fn len(&self) -> usize {
        self.raw_to_id.len()
    }

    /// Returns `true` if the registry has no entries.
    pub fn is_empty(&self) -> bool {
        self.raw_to_id.is_empty()
    }

    /// Look up the raw ID assigned to `id`.
    pub fn raw_id_of(&self, id: &Identifier) -> Option<i32> {
        self.id_to_raw.get(id).copied()
    }

    /// Look up the identifier assigned to `raw_id`.
    pub fn get_by_raw_id(&self, raw_id: i32) -> Option<&Identifier> {
        self.raw_to_id.get(&raw_id)
    }

    /// Returns `true` if `id` is registered.
    pub fn contains(&self, id: &Identifier) -> bool {
        self.id_to_raw.contains_key(id)
    }

    /// Iterate over `(raw_id, &Identifier)` pairs in ascending raw ID order.
    pub fn iter(&self) -> impl Iterator<Item = (i32, &Identifier)> {
        self.raw_to_id.iter().map(|(&raw, id)| (raw, id))
    }

    /// Register `id` with an explicit non-negative `raw_id`.
    ///
    /// Re-registering the exact same `(raw_id, id)` pair is idempotent.
    pub fn register_with_raw_id(
        &mut self,
        raw_id: i32,
        id: Identifier,
    ) -> Result<(), RegistryError> {
        if self.frozen {
            return Err(RegistryError::Frozen {
                registry: self.key.clone(),
            });
        }
        if raw_id < 0 {
            return Err(RegistryError::NegativeRawId {
                registry: self.key.clone(),
                raw_id,
            });
        }
        if let Some(&existing_raw) = self.id_to_raw.get(&id) {
            if existing_raw == raw_id {
                return Ok(());
            }
            return Err(RegistryError::IdentifierConflict {
                registry: self.key.clone(),
                id,
                existing_raw_id: existing_raw,
                requested_raw_id: raw_id,
            });
        }
        if let Some(existing_id) = self.raw_to_id.get(&raw_id) {
            return Err(RegistryError::RawIdConflict {
                registry: self.key.clone(),
                raw_id,
                existing: existing_id.clone(),
                requested: id,
            });
        }

        self.id_to_raw.insert(id.clone(), raw_id);
        self.raw_to_id.insert(raw_id, id);
        if raw_id >= self.next_raw_id {
            self.next_raw_id = raw_id.saturating_add(1);
        }
        Ok(())
    }

    /// Register `id`, preserving its raw ID if already present or assigning the next available
    /// non-negative raw ID otherwise.
    pub fn register(&mut self, id: Identifier) -> Result<RegisterOutcome, RegistryError> {
        if let Some(&existing) = self.id_to_raw.get(&id) {
            return Ok(RegisterOutcome::Existing(existing));
        }
        if self.frozen {
            return Err(RegistryError::Frozen {
                registry: self.key.clone(),
            });
        }
        let mut candidate = self.next_raw_id;
        while self.raw_to_id.contains_key(&candidate) {
            candidate = candidate
                .checked_add(1)
                .ok_or_else(|| RegistryError::RawIdOverflow {
                    registry: self.key.clone(),
                })?;
        }
        self.id_to_raw.insert(id.clone(), candidate);
        self.raw_to_id.insert(candidate, id);
        self.next_raw_id = candidate.saturating_add(1);
        Ok(RegisterOutcome::Assigned(candidate))
    }

    /// Serialize this registry's current entries into a deterministic snapshot ordered by `raw_id`.
    pub fn snapshot(&self) -> RegistrySnapshot {
        let entries = self
            .raw_to_id
            .iter()
            .map(|(&raw_id, id)| RegistryEntrySnapshot {
                raw_id,
                id: id.clone(),
            })
            .collect();
        RegistrySnapshot {
            key: self.key.clone(),
            attributes: self.attributes,
            entries,
        }
    }

    /// Reconstruct a registry from a snapshot, validating bijection and non-negative raw IDs.
    pub fn from_snapshot(snapshot: RegistrySnapshot) -> Result<Self, RegistryError> {
        let mut registry = Self::new(snapshot.key, snapshot.attributes);
        for entry in snapshot.entries {
            registry.register_with_raw_id(entry.raw_id, entry.id)?;
        }
        Ok(registry)
    }
}

/// Collection of named [`Registry`] instances keyed by [`Identifier`] in sorted order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistryStore {
    registries: BTreeMap<Identifier, Registry>,
}

impl RegistryStore {
    /// Create an empty registry store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of registries held by this store.
    pub fn len(&self) -> usize {
        self.registries.len()
    }

    /// Returns `true` if no registries are stored.
    pub fn is_empty(&self) -> bool {
        self.registries.is_empty()
    }

    /// Look up a registry by key.
    pub fn get(&self, key: &Identifier) -> Option<&Registry> {
        self.registries.get(key)
    }

    /// Mutable lookup for a registry by key.
    pub fn get_mut(&mut self, key: &Identifier) -> Option<&mut Registry> {
        self.registries.get_mut(key)
    }

    /// Look up a registry by key or create it with `attributes`.
    pub fn get_or_create(
        &mut self,
        key: Identifier,
        attributes: RegistryAttributes,
    ) -> &mut Registry {
        self.registries
            .entry(key.clone())
            .or_insert_with(|| Registry::new(key, attributes))
    }

    /// Insert or replace a registry.
    pub fn insert(&mut self, registry: Registry) -> Option<Registry> {
        self.registries.insert(registry.key.clone(), registry)
    }

    /// Iterate over all registries in canonical sorted key order.
    pub fn registries(&self) -> impl Iterator<Item = (&Identifier, &Registry)> {
        self.registries.iter()
    }

    /// Freeze every registry in this store.
    pub fn freeze_all(&mut self) {
        for reg in self.registries.values_mut() {
            reg.freeze();
        }
    }

    /// Reconcile a set of mod entries into `registry_key`:
    /// - Existing entries keep their exact saved raw IDs (`preserved`).
    /// - New entries are deduplicated, sorted deterministically, and appended after existing IDs
    ///   (`assigned`), marking the registry `MODDED`.
    /// - Entries present in the registry before this call that are absent from `entries` are
    ///   reported in `missing_saved`.
    /// - Duplicate identifiers in `entries` are reported in `conflicts`.
    pub fn apply_mod_entries(
        &mut self,
        registry_key: &Identifier,
        entries: &[Identifier],
        mark_optional: bool,
    ) -> Result<ApplyReport, RegistryError> {
        let mut initial_attrs = RegistryAttributes::SYNCED.union(RegistryAttributes::MODDED);
        if mark_optional {
            initial_attrs.insert(RegistryAttributes::OPTIONAL);
        }

        let reg = self.get_or_create(registry_key.clone(), initial_attrs);
        if reg.is_frozen() {
            return Err(RegistryError::Frozen {
                registry: registry_key.clone(),
            });
        }

        let mut report = ApplyReport::default();
        let mut seen = BTreeSet::new();
        let mut to_assign = BTreeSet::new();

        for id in entries {
            if !seen.insert(id.clone()) {
                report
                    .conflicts
                    .push(RegistryConflict::DuplicateEntry { id: id.clone() });
                continue;
            }
            if let Some(raw_id) = reg.raw_id_of(id) {
                report.preserved.push((raw_id, id.clone()));
            } else {
                to_assign.insert(id.clone());
            }
        }

        for (raw_id, existing_id) in reg.iter() {
            if !seen.contains(existing_id) {
                report.missing_saved.push((raw_id, existing_id.clone()));
            }
        }

        if !to_assign.is_empty() {
            reg.attributes_mut().insert(RegistryAttributes::MODDED);
        }
        if mark_optional {
            reg.attributes_mut().insert(RegistryAttributes::OPTIONAL);
        }
        reg.attributes_mut()
            .insert(RegistryAttributes::SAVE_DATA_VALIDATED);

        for id in to_assign {
            let outcome = reg.register(id.clone())?;
            report.assigned.push((outcome.raw_id(), id));
        }

        report.preserved.sort_by_key(|(raw_id, _)| *raw_id);
        Ok(report)
    }

    /// Reconcile explicit `(raw_id, Identifier)` bindings into `registry_key`, collecting any
    /// duplicate or conflicting bindings in [`ApplyReport::conflicts`] instead of aborting.
    pub fn apply_pinned_entries(
        &mut self,
        registry_key: &Identifier,
        entries: &[(i32, Identifier)],
    ) -> Result<ApplyReport, RegistryError> {
        let reg = self.get_or_create(registry_key.clone(), RegistryAttributes::SYNCED);
        if reg.is_frozen() {
            return Err(RegistryError::Frozen {
                registry: registry_key.clone(),
            });
        }

        let mut report = ApplyReport::default();
        let mut seen = BTreeSet::new();

        for (raw_id, id) in entries {
            if !seen.insert(id.clone()) {
                report
                    .conflicts
                    .push(RegistryConflict::DuplicateEntry { id: id.clone() });
                continue;
            }
            let already_same = reg.raw_id_of(id) == Some(*raw_id);
            match reg.register_with_raw_id(*raw_id, id.clone()) {
                Ok(()) => {
                    if already_same {
                        report.preserved.push((*raw_id, id.clone()));
                    } else {
                        report.assigned.push((*raw_id, id.clone()));
                    }
                }
                Err(RegistryError::RawIdConflict {
                    raw_id,
                    existing,
                    requested,
                    ..
                }) => report.conflicts.push(RegistryConflict::RawIdInUse {
                    raw_id,
                    existing,
                    requested,
                }),
                Err(RegistryError::IdentifierConflict {
                    id,
                    existing_raw_id,
                    requested_raw_id,
                    ..
                }) => {
                    report
                        .conflicts
                        .push(RegistryConflict::IdentifierAlreadyBound {
                            id,
                            existing_raw_id,
                            requested_raw_id,
                        });
                }
                Err(other) => return Err(other),
            }
        }

        for (raw_id, existing_id) in reg.iter() {
            if !seen.contains(existing_id) {
                report.missing_saved.push((raw_id, existing_id.clone()));
            }
        }

        Ok(report)
    }

    /// Capture a deterministic, JSON-serializable snapshot of every registry.
    pub fn snapshot(&self) -> StoreSnapshot {
        let registries = self.registries.values().map(Registry::snapshot).collect();
        StoreSnapshot {
            format_version: STORE_SNAPSHOT_VERSION,
            registries,
        }
    }

    /// Restore a store from a validated [`StoreSnapshot`].
    pub fn from_snapshot(snapshot: StoreSnapshot) -> Result<Self, RegistryError> {
        if snapshot.format_version != STORE_SNAPSHOT_VERSION {
            return Err(RegistryError::UnsupportedSnapshotVersion {
                found: snapshot.format_version,
                expected: STORE_SNAPSHOT_VERSION,
            });
        }
        let mut store = Self::new();
        for reg_snap in snapshot.registries {
            let key = reg_snap.key.clone();
            let reg = Registry::from_snapshot(reg_snap)?;
            if store.registries.insert(key.clone(), reg).is_some() {
                return Err(RegistryError::DuplicateRegistry { registry: key });
            }
        }
        Ok(store)
    }

    /// Serialize this store snapshot to JSON.
    pub fn to_json_string(&self) -> Result<String, RegistryError> {
        serde_json::to_string(&self.snapshot()).map_err(|e| RegistryError::Json(e.to_string()))
    }

    /// Restore a store from a JSON snapshot string.
    pub fn from_json_str(json: &str) -> Result<Self, RegistryError> {
        let snap: StoreSnapshot =
            serde_json::from_str(json).map_err(|e| RegistryError::Json(e.to_string()))?;
        Self::from_snapshot(snap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> Identifier {
        Identifier::parse(s).expect("valid identifier")
    }

    #[test]
    fn identifier_validation_and_default_namespace() {
        let stone = id("stone");
        assert_eq!(stone.namespace(), "minecraft");
        assert_eq!(stone.path(), "stone");
        assert_eq!(stone.as_str(), "minecraft:stone");

        let custom = id("example_mod:blocks/copper_pipe-2.0");
        assert_eq!(custom.namespace(), "example_mod");
        assert_eq!(custom.path(), "blocks/copper_pipe-2.0");

        assert!(Identifier::parse("").is_err());
        assert!(Identifier::parse("ns:").is_err());
        assert!(Identifier::parse(":path").is_err());
        assert!(Identifier::parse("a:b:c").is_err());
        assert!(Identifier::parse("BadNS:path").is_err());
        assert!(Identifier::parse("ns/sub:path").is_err());
        assert!(Identifier::parse("ns:Upper").is_err());
        assert!(Identifier::parse("ns:has space").is_err());
    }

    #[test]
    fn attributes_wire_optional_bit_matches_fabric_spec() {
        let attrs = RegistryAttributes::SYNCED
            .union(RegistryAttributes::MODDED)
            .union(RegistryAttributes::OPTIONAL)
            .union(RegistryAttributes::SAVE_DATA_VALIDATED);
        assert!(attrs.is_optional());
        assert!(attrs.is_synced());
        assert!(attrs.is_modded());
        assert!(attrs.is_save_data_validated());
        assert_eq!(attrs.to_wire_byte(), 0x01);

        let decoded_opt = RegistryAttributes::from_wire_byte(0x01);
        assert!(decoded_opt.is_optional());
        assert!(decoded_opt.is_synced());
        assert!(!decoded_opt.is_modded());

        let decoded_req = RegistryAttributes::from_wire_byte(0x00);
        assert!(!decoded_req.is_optional());
        assert!(decoded_req.is_synced());
    }

    #[test]
    fn registry_bijection_and_freeze_guard() {
        let mut reg = Registry::new(id("minecraft:block"), RegistryAttributes::SYNCED);
        assert_eq!(
            reg.register(id("minecraft:air")).unwrap(),
            RegisterOutcome::Assigned(0)
        );
        assert_eq!(
            reg.register(id("minecraft:stone")).unwrap(),
            RegisterOutcome::Assigned(1)
        );
        // Re-registering preserves raw ID.
        assert_eq!(
            reg.register(id("minecraft:stone")).unwrap(),
            RegisterOutcome::Existing(1)
        );

        assert_eq!(reg.raw_id_of(&id("minecraft:stone")), Some(1));
        assert_eq!(reg.get_by_raw_id(0), Some(&id("minecraft:air")));

        // Conflicts rejected without corrupting bijection.
        assert!(matches!(
            reg.register_with_raw_id(1, id("minecraft:dirt")),
            Err(RegistryError::RawIdConflict { .. })
        ));
        assert!(matches!(
            reg.register_with_raw_id(5, id("minecraft:stone")),
            Err(RegistryError::IdentifierConflict { .. })
        ));
        assert!(matches!(
            reg.register_with_raw_id(-1, id("minecraft:bad")),
            Err(RegistryError::NegativeRawId { .. })
        ));
        assert_eq!(reg.len(), 2);

        reg.freeze();
        assert!(reg.is_frozen());
        assert!(matches!(
            reg.register(id("minecraft:cobble")),
            Err(RegistryError::Frozen { .. })
        ));
        // Existing lookup/re-register remains idempotent on frozen registry.
        assert_eq!(
            reg.register(id("minecraft:air")).unwrap(),
            RegisterOutcome::Existing(0)
        );
    }

    #[test]
    fn snapshot_restore_preserves_ids_and_appends_new_mod_entries_deterministically() {
        let items_key = id("minecraft:item");
        let mut store = RegistryStore::new();
        let reg = store.get_or_create(items_key.clone(), RegistryAttributes::SYNCED);
        reg.register_with_raw_id(0, id("minecraft:air")).unwrap();
        reg.register_with_raw_id(1, id("minecraft:stone")).unwrap();
        reg.register_with_raw_id(10, id("old_mod:widget")).unwrap();

        let json = store.to_json_string().expect("serialize snapshot");
        let mut restored = RegistryStore::from_json_str(&json).expect("restore snapshot");

        // Unsorted incoming entries: new mod items appended deterministically after max raw ID 10.
        let report = restored
            .apply_mod_entries(
                &items_key,
                &[
                    id("new_mod:zeta"),
                    id("minecraft:stone"),
                    id("new_mod:alpha"),
                    id("minecraft:air"),
                    id("new_mod:alpha"), // duplicate
                ],
                true,
            )
            .expect("apply mod entries");

        assert_eq!(
            report.preserved,
            vec![(0, id("minecraft:air")), (1, id("minecraft:stone"))]
        );
        assert_eq!(
            report.assigned,
            vec![(11, id("new_mod:alpha")), (12, id("new_mod:zeta"))]
        );
        assert_eq!(report.missing_saved, vec![(10, id("old_mod:widget"))]);
        assert_eq!(
            report.conflicts,
            vec![RegistryConflict::DuplicateEntry {
                id: id("new_mod:alpha")
            }]
        );

        let updated = restored.get(&items_key).unwrap();
        assert!(updated.attributes().is_modded());
        assert!(updated.attributes().is_optional());
        assert!(updated.attributes().is_save_data_validated());
        assert_eq!(updated.raw_id_of(&id("new_mod:alpha")), Some(11));
        assert_eq!(updated.raw_id_of(&id("new_mod:zeta")), Some(12));
        assert_eq!(updated.get_by_raw_id(10), Some(&id("old_mod:widget")));
    }

    #[test]
    fn pinned_entries_report_conflicts_without_mutating_existing_bindings() {
        let key = id("minecraft:sound_event");
        let mut store = RegistryStore::new();
        let reg = store.get_or_create(key.clone(), RegistryAttributes::SYNCED);
        reg.register_with_raw_id(0, id("minecraft:ambient"))
            .unwrap();
        reg.register_with_raw_id(3, id("minecraft:music")).unwrap();

        let report = store
            .apply_pinned_entries(
                &key,
                &[
                    (0, id("minecraft:ambient")),
                    (0, id("mod_a:override_collision")),
                    (5, id("minecraft:music")),
                    (2, id("mod_a:chime")),
                    (2, id("mod_a:chime")),
                ],
            )
            .expect("apply pinned entries");

        assert_eq!(report.preserved, vec![(0, id("minecraft:ambient"))]);
        assert_eq!(report.assigned, vec![(2, id("mod_a:chime"))]);
        assert_eq!(report.conflicts.len(), 3);
        assert!(matches!(
            report.conflicts[0],
            RegistryConflict::RawIdInUse { raw_id: 0, .. }
        ));
        assert!(matches!(
            report.conflicts[1],
            RegistryConflict::IdentifierAlreadyBound {
                existing_raw_id: 3,
                requested_raw_id: 5,
                ..
            }
        ));
        assert!(matches!(
            report.conflicts[2],
            RegistryConflict::DuplicateEntry { .. }
        ));

        let reg = store.get(&key).unwrap();
        assert_eq!(reg.get_by_raw_id(0), Some(&id("minecraft:ambient")));
        assert_eq!(reg.raw_id_of(&id("mod_a:chime")), Some(2));
    }

    #[test]
    fn snapshot_rejects_bad_version_and_duplicates() {
        let bad_ver = StoreSnapshot {
            format_version: 99,
            registries: Vec::new(),
        };
        assert!(matches!(
            RegistryStore::from_snapshot(bad_ver),
            Err(RegistryError::UnsupportedSnapshotVersion {
                found: 99,
                expected: STORE_SNAPSHOT_VERSION
            })
        ));

        let dup_reg = StoreSnapshot {
            format_version: STORE_SNAPSHOT_VERSION,
            registries: vec![
                RegistrySnapshot {
                    key: id("minecraft:item"),
                    attributes: RegistryAttributes::SYNCED,
                    entries: Vec::new(),
                },
                RegistrySnapshot {
                    key: id("minecraft:item"),
                    attributes: RegistryAttributes::SYNCED,
                    entries: Vec::new(),
                },
            ],
        };
        assert!(matches!(
            RegistryStore::from_snapshot(dup_reg),
            Err(RegistryError::DuplicateRegistry { .. })
        ));
    }
}
