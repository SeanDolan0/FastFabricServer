//! `fabric.mod.json` schema-1 parser and validation.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::version::VersionRange;

/// Errors returned while parsing or validating a `fabric.mod.json` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataError {
    /// Invalid UTF-8 or malformed JSON syntax/types.
    InvalidJson(String),
    /// Missing or unsupported `schemaVersion` (only `1` is supported).
    UnsupportedSchemaVersion(Option<i64>),
    /// Mod `id` violates Fabric mod ID rules.
    InvalidModId { field: String, id: String },
    /// Required `version` field is empty or whitespace-only.
    EmptyVersion,
    /// A dependency / break / conflict entry had an invalid version predicate.
    InvalidVersionRange {
        field: String,
        target: String,
        reason: String,
    },
}

impl fmt::Display for MetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson(msg) => write!(f, "invalid fabric.mod.json: {msg}"),
            Self::UnsupportedSchemaVersion(Some(v)) => {
                write!(
                    f,
                    "unsupported fabric.mod.json schemaVersion {v} (expected 1)"
                )
            }
            Self::UnsupportedSchemaVersion(None) => {
                f.write_str("missing fabric.mod.json schemaVersion (expected 1)")
            }
            Self::InvalidModId { field, id } => {
                write!(f, "invalid mod id `{id}` in `{field}`")
            }
            Self::EmptyVersion => f.write_str("fabric.mod.json `version` must not be empty"),
            Self::InvalidVersionRange {
                field,
                target,
                reason,
            } => write!(
                f,
                "invalid version range for `{target}` in `{field}`: {reason}"
            ),
        }
    }
}

impl std::error::Error for MetadataError {}

/// Check whether `id` satisfies the Fabric mod ID specification:
/// length 2..=64, starts with ASCII lowercase `a-z`, followed by `a-z`, `0-9`, `-`, or `_`.
pub fn is_valid_mod_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if !(2..=64).contains(&bytes.len()) {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

/// Runtime side used for environment filtering and mixin selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Client,
    Server,
}

/// Declared environment compatibility of a mod or mixin config.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Environment {
    #[default]
    #[serde(rename = "*")]
    Universal,
    #[serde(rename = "client")]
    Client,
    #[serde(rename = "server")]
    Server,
}

impl Environment {
    /// Returns `true` when this environment permits execution on `side`.
    pub fn supports(self, side: Side) -> bool {
        matches!(
            (self, side),
            (Self::Universal, _) | (Self::Client, Side::Client) | (Self::Server, Side::Server)
        )
    }
}

/// Entrypoint declaration (`"pkg.Class"` or `{"value": "pkg.Class", "adapter": "..."}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entrypoint {
    pub adapter: String,
    pub value: String,
}

impl Entrypoint {
    pub const DEFAULT_ADAPTER: &'static str = "default";
}

impl<'de> Deserialize<'de> for Entrypoint {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum RawEntrypoint {
            Shorthand(String),
            Full {
                value: String,
                #[serde(default)]
                adapter: Option<String>,
            },
        }
        match RawEntrypoint::deserialize(deserializer)? {
            RawEntrypoint::Shorthand(value) => Ok(Self {
                adapter: Self::DEFAULT_ADAPTER.to_owned(),
                value,
            }),
            RawEntrypoint::Full { value, adapter } => Ok(Self {
                adapter: adapter.unwrap_or_else(|| Self::DEFAULT_ADAPTER.to_owned()),
                value,
            }),
        }
    }
}

/// Mixin config entry (`"mod.mixins.json"` or `{"config": "...", "environment": "..."}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MixinConfig {
    pub config: String,
    pub environment: Environment,
}

impl<'de> Deserialize<'de> for MixinConfig {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum RawMixin {
            Shorthand(String),
            Full {
                config: String,
                #[serde(default)]
                environment: Environment,
            },
        }
        match RawMixin::deserialize(deserializer)? {
            RawMixin::Shorthand(config) => Ok(Self {
                config,
                environment: Environment::Universal,
            }),
            RawMixin::Full {
                config,
                environment,
            } => Ok(Self {
                config,
                environment,
            }),
        }
    }
}

/// Nested Jar-in-Jar entry inside `jars`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NestedJarRef {
    pub file: String,
}

/// Author or contributor entry (`"Name"` or `{"name": "...", "contact": {...}}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Person {
    pub name: String,
    pub contact: BTreeMap<String, String>,
}

impl<'de> Deserialize<'de> for Person {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum RawPerson {
            Name(String),
            Full {
                name: String,
                #[serde(default)]
                contact: BTreeMap<String, String>,
            },
        }
        match RawPerson::deserialize(deserializer)? {
            RawPerson::Name(name) => Ok(Self {
                name,
                contact: BTreeMap::new(),
            }),
            RawPerson::Full { name, contact } => Ok(Self { name, contact }),
        }
    }
}

/// Mod icon declaration (single path or size -> path map).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ModIcon {
    Single(String),
    Sized(BTreeMap<String, String>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StringOrVec {
    One(String),
    Many(Vec<String>),
}

impl StringOrVec {
    fn into_vec(self) -> Vec<String> {
        match self {
            Self::One(s) => vec![s],
            Self::Many(v) => v,
        }
    }
}

fn deserialize_license<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<String>, D::Error> {
    Option::<StringOrVec>::deserialize(deserializer)
        .map(|opt| opt.map_or_else(Vec::new, |v| v.into_vec()))
}

/// Parsed `fabric.mod.json` schema-1 descriptor.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FabricModMetadata {
    pub schema_version: i64,
    pub id: String,
    pub version: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub authors: Vec<Person>,
    pub contributors: Vec<Person>,
    pub contact: BTreeMap<String, String>,
    pub license: Vec<String>,
    pub icon: Option<ModIcon>,
    pub environment: Environment,
    pub entrypoints: BTreeMap<String, Vec<Entrypoint>>,
    pub language_adapters: BTreeMap<String, String>,
    pub mixins: Vec<MixinConfig>,
    pub access_widener: Option<String>,
    pub jars: Vec<NestedJarRef>,
    pub depends: BTreeMap<String, VersionRange>,
    pub recommends: BTreeMap<String, VersionRange>,
    pub suggests: BTreeMap<String, VersionRange>,
    pub breaks: BTreeMap<String, VersionRange>,
    pub conflicts: BTreeMap<String, VersionRange>,
    pub provides: Vec<String>,
    pub custom: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawFabricMod {
    schema_version: Option<i64>,
    id: String,
    version: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    authors: Vec<Person>,
    #[serde(default)]
    contributors: Vec<Person>,
    #[serde(default)]
    contact: BTreeMap<String, String>,
    #[serde(default, deserialize_with = "deserialize_license")]
    license: Vec<String>,
    #[serde(default)]
    icon: Option<ModIcon>,
    #[serde(default)]
    environment: Environment,
    #[serde(default)]
    entrypoints: BTreeMap<String, Vec<Entrypoint>>,
    #[serde(default)]
    language_adapters: BTreeMap<String, String>,
    #[serde(default)]
    mixins: Vec<MixinConfig>,
    #[serde(default)]
    access_widener: Option<String>,
    #[serde(default)]
    jars: Vec<NestedJarRef>,
    #[serde(default)]
    depends: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    recommends: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    suggests: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    breaks: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    conflicts: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    provides: Vec<String>,
    #[serde(default)]
    custom: BTreeMap<String, serde_json::Value>,
}

fn parse_range_map(
    field: &str,
    raw: BTreeMap<String, serde_json::Value>,
) -> Result<BTreeMap<String, VersionRange>, MetadataError> {
    let mut out = BTreeMap::new();
    for (target, value) in raw {
        let range = match value {
            serde_json::Value::String(s) => VersionRange::parse_one(&s),
            serde_json::Value::Array(arr) => {
                let mut preds = Vec::with_capacity(arr.len());
                for item in arr {
                    let s = item
                        .as_str()
                        .ok_or_else(|| MetadataError::InvalidVersionRange {
                            field: field.to_owned(),
                            target: target.clone(),
                            reason: "array elements must be strings".to_owned(),
                        })?;
                    preds.push(s.to_owned());
                }
                VersionRange::parse_any(preds)
            }
            _ => {
                return Err(MetadataError::InvalidVersionRange {
                    field: field.to_owned(),
                    target,
                    reason: "expected string or array of strings".to_owned(),
                });
            }
        }
        .map_err(|e| MetadataError::InvalidVersionRange {
            field: field.to_owned(),
            target: target.clone(),
            reason: e.to_string(),
        })?;
        out.insert(target, range);
    }
    Ok(out)
}

impl FabricModMetadata {
    /// Parse a `fabric.mod.json` document from UTF-8 text.
    pub fn parse_json(input: &str) -> Result<Self, MetadataError> {
        let raw: RawFabricMod =
            serde_json::from_str(input).map_err(|e| MetadataError::InvalidJson(e.to_string()))?;

        match raw.schema_version {
            Some(1) => {}
            other => return Err(MetadataError::UnsupportedSchemaVersion(other)),
        }

        if !is_valid_mod_id(&raw.id) {
            return Err(MetadataError::InvalidModId {
                field: "id".to_owned(),
                id: raw.id,
            });
        }

        if raw.version.trim().is_empty() {
            return Err(MetadataError::EmptyVersion);
        }

        for alias in &raw.provides {
            if !is_valid_mod_id(alias) {
                return Err(MetadataError::InvalidModId {
                    field: "provides".to_owned(),
                    id: alias.clone(),
                });
            }
        }

        Ok(Self {
            schema_version: 1,
            id: raw.id,
            version: raw.version,
            name: raw.name,
            description: raw.description,
            authors: raw.authors,
            contributors: raw.contributors,
            contact: raw.contact,
            license: raw.license,
            icon: raw.icon,
            environment: raw.environment,
            entrypoints: raw.entrypoints,
            language_adapters: raw.language_adapters,
            mixins: raw.mixins,
            access_widener: raw.access_widener,
            jars: raw.jars,
            depends: parse_range_map("depends", raw.depends)?,
            recommends: parse_range_map("recommends", raw.recommends)?,
            suggests: parse_range_map("suggests", raw.suggests)?,
            breaks: parse_range_map("breaks", raw.breaks)?,
            conflicts: parse_range_map("conflicts", raw.conflicts)?,
            provides: raw.provides,
            custom: raw.custom,
        })
    }

    /// Parse a `fabric.mod.json` document from raw bytes.
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, MetadataError> {
        let text =
            std::str::from_utf8(bytes).map_err(|e| MetadataError::InvalidJson(e.to_string()))?;
        Self::parse_json(text)
    }

    /// Returns all entrypoints registered under `key` (e.g. `"main"`, `"server"`).
    pub fn entrypoints_for(&self, key: &str) -> &[Entrypoint] {
        self.entrypoints.get(key).map_or(&[], Vec::as_slice)
    }

    /// Returns mixins active on `side`.
    pub fn active_mixins(&self, side: Side) -> impl Iterator<Item = &MixinConfig> {
        self.mixins
            .iter()
            .filter(move |m| m.environment.supports(side))
    }

    /// Returns `true` if this mod supports running on `side`.
    pub fn runs_on(&self, side: Side) -> bool {
        self.environment.supports(side)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_schema_v1_with_mixed_forms_and_unknown_fields() {
        let json = r#"{
            "schemaVersion": 1,
            "id": "example_mod-1",
            "version": "1.2.3+26.4.1",
            "name": "Example Mod",
            "description": "Demo",
            "authors": ["Alice", {"name": "Bob", "contact": {"homepage": "https://example.invalid"}}],
            "contact": {"sources": "https://example.invalid/src"},
            "license": "Apache-2.0",
            "icon": {"64": "assets/icon.png"},
            "environment": "server",
            "entrypoints": {
                "main": [
                    "com.example.Main",
                    {"value": "com.example.KotlinMain", "adapter": "kotlin"}
                ]
            },
            "mixins": [
                "example.mixins.json",
                {"config": "example.client.mixins.json", "environment": "client"}
            ],
            "accessWidener": "example.accesswidener",
            "jars": [{"file": "META-INF/jars/lib.jar"}],
            "depends": {
                "fabricloader": ">=0.20.0",
                "minecraft": ["~26.4-", ">=26.5-alpha.1 <26.6-"]
            },
            "provides": ["example-alias"],
            "custom": {"modmenu": {"badges": ["library"]}},
            "unknownFutureField": {"nested": [1, 2, 3]}
        }"#;

        let meta = FabricModMetadata::parse_json(json).unwrap();
        assert_eq!(meta.id, "example_mod-1");
        assert_eq!(meta.environment, Environment::Server);
        assert!(meta.runs_on(Side::Server));
        assert!(!meta.runs_on(Side::Client));
        assert_eq!(meta.authors.len(), 2);
        assert_eq!(
            meta.authors[1].contact["homepage"],
            "https://example.invalid"
        );
        assert_eq!(meta.license, vec!["Apache-2.0"]);
        assert_eq!(meta.entrypoints_for("main").len(), 2);
        assert_eq!(meta.entrypoints_for("main")[0].adapter, "default");
        assert_eq!(meta.entrypoints_for("main")[1].adapter, "kotlin");
        assert_eq!(meta.active_mixins(Side::Server).count(), 1);
        assert_eq!(meta.active_mixins(Side::Client).count(), 2);
        assert_eq!(
            meta.access_widener.as_deref(),
            Some("example.accesswidener")
        );
        assert_eq!(meta.jars.len(), 1);
        assert_eq!(meta.provides, vec!["example-alias"]);
        assert!(meta.depends["minecraft"].matches_str("26.4.1").unwrap());
        assert!(meta.custom.contains_key("modmenu"));
    }

    #[test]
    fn rejects_bad_schema_version_and_invalid_ids() {
        let bad_schema = r#"{"schemaVersion": 2, "id": "ok_mod", "version": "1.0.0"}"#;
        assert_eq!(
            FabricModMetadata::parse_json(bad_schema),
            Err(MetadataError::UnsupportedSchemaVersion(Some(2)))
        );

        let missing_schema = r#"{"id": "ok_mod", "version": "1.0.0"}"#;
        assert_eq!(
            FabricModMetadata::parse_json(missing_schema),
            Err(MetadataError::UnsupportedSchemaVersion(None))
        );

        for bad_id in ["a", "BadCase", "1start", "has space", "has.dot"] {
            let json = format!(r#"{{"schemaVersion": 1, "id": "{bad_id}", "version": "1.0.0"}}"#);
            assert!(
                matches!(
                    FabricModMetadata::parse_json(&json),
                    Err(MetadataError::InvalidModId { .. })
                ),
                "expected invalid id error for `{bad_id}`"
            );
        }

        let bad_provide =
            r#"{"schemaVersion": 1, "id": "ok_mod", "version": "1.0.0", "provides": ["Bad"]}"#;
        assert!(matches!(
            FabricModMetadata::parse_json(bad_provide),
            Err(MetadataError::InvalidModId { field, .. }) if field == "provides"
        ));

        let empty_ver = r#"{"schemaVersion": 1, "id": "ok_mod", "version": "   "}"#;
        assert_eq!(
            FabricModMetadata::parse_json(empty_ver),
            Err(MetadataError::EmptyVersion)
        );
    }
}
