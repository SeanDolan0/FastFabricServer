//! Pure-Rust Fabric mod compatibility report generator.
//!
//! Inspects mod JARs (loader type, `fabric.mod.json`, non-client `*.mixins.json` configs,
//! exact `@Mixin(value=..., targets=...)` targets via a minimal bounds-checked classfile reader,
//! and `classTweaker`/`accessWidener` rules) and cross-references referenced `net/minecraft/*` and
//! `com/mojang/*` classes against a caller-supplied façade class set.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::io::{Cursor, Read, Seek};
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::jar::{LoaderKind, classify_loader_bytes};
use crate::metadata::{FabricModMetadata, Side};

const FABRIC_MOD_JSON: &str = "fabric.mod.json";
const MAX_CONFIG_BYTES: usize = 1024 * 1024;
const MAX_CLASS_BYTES: usize = 4 * 1024 * 1024;
const MIXIN_ANNOTATION_DESC: &str = "Lorg/spongepowered/asm/mixin/Mixin;";

/// Compatibility verdict for a single mod JAR on a target server façade.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompatStatus {
    /// All discovered server-side Mixin and access-widener/classTweaker targets are available.
    Supported,
    /// One or more referenced `net/minecraft/*` or `com/mojang/*` target classes are missing.
    MissingFacadeClasses(Vec<String>),
    /// Mod declares `environment: "client"` and is skipped on a dedicated server.
    ClientOnly,
    /// JAR uses a non-Fabric loader format.
    UnsupportedLoader(LoaderKind),
    /// Metadata or archive could not be parsed cleanly.
    InvalidMetadata(String),
}

/// Structured compatibility report for one mod JAR.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModCompatReport {
    pub source: String,
    pub mod_id: Option<String>,
    pub version: Option<String>,
    pub loader: LoaderKind,
    pub mixin_count: usize,
    pub access_widener_rules: usize,
    pub referenced_targets: Vec<String>,
    pub status: CompatStatus,
}

#[derive(Deserialize)]
struct RawMixinJson {
    #[serde(default)]
    package: String,
    #[serde(default)]
    mixins: Vec<String>,
    #[serde(default)]
    server: Vec<String>,
}

/// Analyze a mod JAR on disk against `available_classes` (internal `/` names such as
/// `"net/minecraft/server/MinecraftServer"`).
pub fn analyze_jar(path: &Path, available_classes: &BTreeSet<String>) -> ModCompatReport {
    let source = path.display().to_string();
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            return invalid_report(source, LoaderKind::Unknown, format!("I/O error: {e}"));
        }
    };
    analyze_jar_bytes(&source, &bytes, available_classes)
}

/// Analyze an in-memory mod JAR archive against `available_classes`.
pub fn analyze_jar_bytes(
    source: &str,
    bytes: &[u8],
    available_classes: &BTreeSet<String>,
) -> ModCompatReport {
    let loader = match classify_loader_bytes(bytes, source) {
        Ok(l) => l,
        Err(e) => return invalid_report(source.to_owned(), LoaderKind::Unknown, e.to_string()),
    };
    if loader != LoaderKind::Fabric {
        return ModCompatReport {
            source: source.to_owned(),
            mod_id: None,
            version: None,
            loader,
            mixin_count: 0,
            access_widener_rules: 0,
            referenced_targets: Vec::new(),
            status: CompatStatus::UnsupportedLoader(loader),
        };
    }

    let mut archive = match ZipArchive::new(Cursor::new(bytes)) {
        Ok(a) => a,
        Err(e) => return invalid_report(source.to_owned(), loader, e.to_string()),
    };

    let meta_bytes = match read_entry_bounded(&mut archive, FABRIC_MOD_JSON, MAX_CONFIG_BYTES) {
        Ok(b) => b,
        Err(e) => return invalid_report(source.to_owned(), loader, e),
    };
    let meta = match FabricModMetadata::parse_bytes(&meta_bytes) {
        Ok(m) => m,
        Err(e) => return invalid_report(source.to_owned(), loader, e.to_string()),
    };

    if !meta.runs_on(Side::Server) {
        return ModCompatReport {
            source: source.to_owned(),
            mod_id: Some(meta.id),
            version: Some(meta.version),
            loader,
            mixin_count: 0,
            access_widener_rules: 0,
            referenced_targets: Vec::new(),
            status: CompatStatus::ClientOnly,
        };
    }

    let mut referenced: BTreeSet<String> = BTreeSet::new();
    let mut mixin_count = 0usize;
    let mut access_widener_rules = 0usize;

    // 1. Parse non-client Mixin configs and extract exact `@Mixin` target classes.
    for mx in meta.active_mixins(Side::Server) {
        let cfg_bytes = match read_entry_bounded(&mut archive, &mx.config, MAX_CONFIG_BYTES) {
            Ok(b) => b,
            Err(e) => {
                return ModCompatReport {
                    source: source.to_owned(),
                    mod_id: Some(meta.id.clone()),
                    version: Some(meta.version.clone()),
                    loader,
                    mixin_count,
                    access_widener_rules,
                    referenced_targets: referenced.into_iter().collect(),
                    status: CompatStatus::InvalidMetadata(format!(
                        "mixin config `{}`: {e}",
                        mx.config
                    )),
                };
            }
        };
        let cfg: RawMixinJson = match serde_json::from_slice(&cfg_bytes) {
            Ok(c) => c,
            Err(e) => {
                return ModCompatReport {
                    source: source.to_owned(),
                    mod_id: Some(meta.id.clone()),
                    version: Some(meta.version.clone()),
                    loader,
                    mixin_count,
                    access_widener_rules,
                    referenced_targets: referenced.into_iter().collect(),
                    status: CompatStatus::InvalidMetadata(format!(
                        "invalid mixin config `{}`: {e}",
                        mx.config
                    )),
                };
            }
        };
        let pkg_path = cfg.package.replace('.', "/");
        for entry in cfg.mixins.iter().chain(cfg.server.iter()) {
            mixin_count += 1;
            let cls_entry = if pkg_path.is_empty() {
                format!("{}.class", entry.replace('.', "/"))
            } else {
                format!("{pkg_path}/{}.class", entry.replace('.', "/"))
            };
            if let Ok(cls_bytes) = read_entry_bounded(&mut archive, &cls_entry, MAX_CLASS_BYTES) {
                for target in extract_mixin_targets(&cls_bytes) {
                    if is_game_class(&target) {
                        referenced.insert(target);
                    }
                }
            }
        }
    }

    // 2. Parse `classTweaker` / `accessWidener` rules if present.
    if let Some(aw_path) = &meta.access_widener {
        match read_entry_bounded(&mut archive, aw_path, MAX_CONFIG_BYTES) {
            Ok(aw_bytes) => {
                let text = String::from_utf8_lossy(&aw_bytes);
                let (count, targets) = parse_class_tweaker_targets(&text);
                access_widener_rules = count;
                for target in targets {
                    if is_game_class(&target) {
                        referenced.insert(target);
                    }
                }
            }
            Err(e) => {
                return ModCompatReport {
                    source: source.to_owned(),
                    mod_id: Some(meta.id),
                    version: Some(meta.version),
                    loader,
                    mixin_count,
                    access_widener_rules,
                    referenced_targets: referenced.into_iter().collect(),
                    status: CompatStatus::InvalidMetadata(format!(
                        "accessWidener `{aw_path}`: {e}"
                    )),
                };
            }
        }
    }

    let missing: Vec<String> = referenced
        .iter()
        .filter(|cls| {
            let outer = cls.split('$').next().unwrap_or(cls.as_str());
            !available_classes.contains(cls.as_str()) && !available_classes.contains(outer)
        })
        .cloned()
        .collect();

    let status = if missing.is_empty() {
        CompatStatus::Supported
    } else {
        CompatStatus::MissingFacadeClasses(missing)
    };

    ModCompatReport {
        source: source.to_owned(),
        mod_id: Some(meta.id),
        version: Some(meta.version),
        loader,
        mixin_count,
        access_widener_rules,
        referenced_targets: referenced.into_iter().collect(),
        status,
    }
}

/// Format a deterministic Markdown summary table for a slice of compatibility reports.
pub fn format_markdown(reports: &[ModCompatReport]) -> String {
    let mut out = String::from(
        "| Mod | Version | Loader | Mixins | AW Rules | Status |\n\
         | --- | --- | --- | ---: | ---: | --- |\n",
    );
    for r in reports {
        let mod_name = r.mod_id.as_deref().unwrap_or(r.source.as_str());
        let ver = r.version.as_deref().unwrap_or("-");
        let status = match &r.status {
            CompatStatus::Supported => "Supported".to_owned(),
            CompatStatus::ClientOnly => "ClientOnly".to_owned(),
            CompatStatus::UnsupportedLoader(l) => format!("UnsupportedLoader({l})"),
            CompatStatus::InvalidMetadata(msg) => format!("InvalidMetadata: {msg}"),
            CompatStatus::MissingFacadeClasses(missing) => {
                format!(
                    "Missing {} class(es): {}",
                    missing.len(),
                    missing.join(", ")
                )
            }
        };
        let _ = writeln!(
            out,
            "| `{mod_name}` | `{ver}` | {} | {} | {} | {status} |",
            r.loader, r.mixin_count, r.access_widener_rules
        );
    }
    out
}

/// Parse `classTweaker v1` / `accessWidener v2` lines, returning `(rule_count, target_classes)`.
pub fn parse_class_tweaker_targets(text: &str) -> (usize, BTreeSet<String>) {
    let mut count = 0usize;
    let mut targets = BTreeSet::new();
    for line in text.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if trimmed.is_empty()
            || trimmed.starts_with("classTweaker")
            || trimmed.starts_with("accessWidener")
        {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_ascii_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let kind = parts[0];
        if matches!(
            kind,
            "accessible"
                | "extendable"
                | "mutable"
                | "transitive-accessible"
                | "transitive-extendable"
                | "transitive-mutable"
        ) && matches!(parts[1], "class" | "field" | "method")
        {
            count += 1;
            targets.insert(parts[2].replace('.', "/"));
        } else if matches!(kind, "inject-interface" | "transitive-inject-interface") {
            count += 1;
            targets.insert(parts[1].replace('.', "/"));
        }
    }
    (count, targets)
}

fn is_game_class(internal_name: &str) -> bool {
    (internal_name.starts_with("net/minecraft/") || internal_name.starts_with("com/mojang/"))
        && !internal_name.starts_with("net/minecraft/client/")
}

fn invalid_report(source: String, loader: LoaderKind, reason: String) -> ModCompatReport {
    ModCompatReport {
        source,
        mod_id: None,
        version: None,
        loader,
        mixin_count: 0,
        access_widener_rules: 0,
        referenced_targets: Vec::new(),
        status: CompatStatus::InvalidMetadata(reason),
    }
}

fn read_entry_bounded<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let entry = archive
        .by_name(name)
        .map_err(|_| format!("missing entry `{name}`"))?;
    if entry.size() > max_bytes as u64 {
        return Err(format!("entry `{name}` exceeds {max_bytes} byte limit"));
    }
    let mut buf = Vec::new();
    entry
        .take(max_bytes.saturating_add(1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("failed reading `{name}`: {e}"))?;
    if buf.len() > max_bytes {
        return Err(format!("entry `{name}` exceeds {max_bytes} byte limit"));
    }
    Ok(buf)
}

// --- Minimal bounds-checked JVM classfile `@Mixin` target extractor ---

struct CfReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> CfReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn u8(&mut self) -> Option<u8> {
        let b = *self.bytes.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    fn u16(&mut self) -> Option<u16> {
        let slice = self.bytes.get(self.pos..self.pos.checked_add(2)?)?;
        self.pos += 2;
        Some(u16::from_be_bytes([slice[0], slice[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        let slice = self.bytes.get(self.pos..self.pos.checked_add(4)?)?;
        self.pos += 4;
        Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn skip(&mut self, n: usize) -> Option<()> {
        let next = self.pos.checked_add(n)?;
        if next > self.bytes.len() {
            return None;
        }
        self.pos = next;
        Some(())
    }

    fn slice(&mut self, n: usize) -> Option<&'a [u8]> {
        let next = self.pos.checked_add(n)?;
        let s = self.bytes.get(self.pos..next)?;
        self.pos = next;
        Some(s)
    }
}

/// Extract exact `@Mixin(value = ..., targets = ...)` internal class names from a `.class` file.
pub fn extract_mixin_targets(bytes: &[u8]) -> BTreeSet<String> {
    extract_mixin_targets_inner(bytes).unwrap_or_default()
}

fn extract_mixin_targets_inner(bytes: &[u8]) -> Option<BTreeSet<String>> {
    let mut r = CfReader::new(bytes);
    if r.u32()? != 0xCAFE_BABE {
        return None;
    }
    let _minor = r.u16()?;
    let _major = r.u16()?;
    let cp_count = r.u16()? as usize;
    let mut utf8: HashMap<u16, String> = HashMap::new();

    let mut i = 1usize;
    while i < cp_count {
        let tag = r.u8()?;
        match tag {
            1 => {
                let len = r.u16()? as usize;
                let data = r.slice(len)?;
                if let Ok(s) = std::str::from_utf8(data) {
                    utf8.insert(i as u16, s.to_owned());
                }
            }
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => r.skip(4)?,
            5 | 6 => {
                r.skip(8)?;
                i += 1; // Long and Double occupy two constant-pool slots.
            }
            7 | 8 | 16 | 19 | 20 => r.skip(2)?,
            15 => r.skip(3)?,
            _ => return None,
        }
        i += 1;
    }

    // access_flags, this_class, super_class
    r.skip(6)?;
    let iface_count = r.u16()? as usize;
    r.skip(iface_count.checked_mul(2)?)?;

    // Skip fields and methods (each has 8-byte header + attributes).
    for _ in 0..2 {
        let member_count = r.u16()? as usize;
        for _ in 0..member_count {
            r.skip(6)?;
            skip_attributes(&mut r)?;
        }
    }

    let mut targets = BTreeSet::new();
    let attr_count = r.u16()? as usize;
    for _ in 0..attr_count {
        let name_idx = r.u16()?;
        let attr_len = r.u32()? as usize;
        let attr_start = r.pos;
        let attr_name = utf8.get(&name_idx).map(String::as_str);
        if matches!(
            attr_name,
            Some("RuntimeInvisibleAnnotations" | "RuntimeVisibleAnnotations")
        ) {
            parse_annotations_attr(&mut r, &utf8, &mut targets)?;
        }
        r.pos = attr_start.checked_add(attr_len)?;
        if r.pos > r.bytes.len() {
            return None;
        }
    }
    Some(targets)
}

fn skip_attributes(r: &mut CfReader<'_>) -> Option<()> {
    let count = r.u16()? as usize;
    for _ in 0..count {
        r.skip(2)?;
        let len = r.u32()? as usize;
        r.skip(len)?;
    }
    Some(())
}

fn parse_annotations_attr(
    r: &mut CfReader<'_>,
    utf8: &HashMap<u16, String>,
    targets: &mut BTreeSet<String>,
) -> Option<()> {
    let count = r.u16()? as usize;
    for _ in 0..count {
        let type_idx = r.u16()?;
        let num_pairs = r.u16()? as usize;
        let is_mixin = utf8.get(&type_idx).map(String::as_str) == Some(MIXIN_ANNOTATION_DESC);
        for _ in 0..num_pairs {
            let name_idx = r.u16()?;
            let key = utf8.get(&name_idx).map(String::as_str);
            if is_mixin && matches!(key, Some("value" | "targets")) {
                parse_element_value(r, utf8, Some(targets), key == Some("targets"))?;
            } else {
                parse_element_value(r, utf8, None, false)?;
            }
        }
    }
    Some(())
}

fn parse_element_value(
    r: &mut CfReader<'_>,
    utf8: &HashMap<u16, String>,
    mut collect: Option<&mut BTreeSet<String>>,
    is_string_target: bool,
) -> Option<()> {
    let tag = r.u8()?;
    match tag {
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' => {
            r.skip(2)?;
        }
        b's' => {
            let idx = r.u16()?;
            if is_string_target
                && let (Some(set), Some(raw)) = (collect.as_deref_mut(), utf8.get(&idx))
            {
                let norm = raw.replace('.', "/");
                if !norm.is_empty() {
                    set.insert(norm);
                }
            }
        }
        b'c' => {
            let idx = r.u16()?;
            if !is_string_target
                && let (Some(set), Some(desc)) = (collect.as_deref_mut(), utf8.get(&idx))
                && let Some(inner) = desc.strip_prefix('L').and_then(|s| s.strip_suffix(';'))
            {
                set.insert(inner.to_owned());
            }
        }
        b'e' => r.skip(4)?,
        b'@' => {
            let _nested_type = r.u16()?;
            let n = r.u16()? as usize;
            for _ in 0..n {
                r.skip(2)?;
                parse_element_value(r, utf8, None, false)?;
            }
        }
        b'[' => {
            let n = r.u16()? as usize;
            for _ in 0..n {
                parse_element_value(r, utf8, collect.as_deref_mut(), is_string_target)?;
            }
        }
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    fn make_jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut zw = ZipWriter::new(Cursor::new(&mut buf));
            let opts = SimpleFileOptions::default();
            for (name, data) in entries {
                zw.start_file(*name, opts).unwrap();
                zw.write_all(data).unwrap();
            }
            zw.finish().unwrap();
        }
        buf
    }

    /// Build a minimal valid JVM classfile carrying `@Mixin(value = {class_desc}, targets = {str_target})`.
    fn make_mixin_class(class_desc: Option<&str>, str_target: Option<&str>) -> Vec<u8> {
        let mut cp_strings = vec![
            "RuntimeInvisibleAnnotations".to_owned(),
            MIXIN_ANNOTATION_DESC.to_owned(),
        ];
        let mut add_utf8 = |s: &str| -> u16 {
            let idx = (cp_strings.len() + 1) as u16;
            cp_strings.push(s.to_owned());
            idx
        };

        let mut pairs: Vec<(u16, u8, u16)> = Vec::new();
        if let Some(cd) = class_desc {
            let k = add_utf8("value");
            let v = add_utf8(cd);
            pairs.push((k, b'c', v));
        }
        if let Some(st) = str_target {
            let k = add_utf8("targets");
            let v = add_utf8(st);
            pairs.push((k, b's', v));
        }

        let mut out = Vec::new();
        out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes()); // minor
        out.extend_from_slice(&69u16.to_be_bytes()); // major (Java 25)
        out.extend_from_slice(&((cp_strings.len() + 1) as u16).to_be_bytes());
        for s in &cp_strings {
            out.push(1); // CONSTANT_Utf8
            out.extend_from_slice(&(s.len() as u16).to_be_bytes());
            out.extend_from_slice(s.as_bytes());
        }
        out.extend_from_slice(&[0u8; 6]); // access, this, super
        out.extend_from_slice(&0u16.to_be_bytes()); // interfaces
        out.extend_from_slice(&0u16.to_be_bytes()); // fields
        out.extend_from_slice(&0u16.to_be_bytes()); // methods
        out.extend_from_slice(&1u16.to_be_bytes()); // attributes_count

        let mut attr = Vec::new();
        attr.extend_from_slice(&1u16.to_be_bytes()); // num_annotations
        attr.extend_from_slice(&2u16.to_be_bytes()); // type_idx = MIXIN_ANNOTATION_DESC
        attr.extend_from_slice(&(pairs.len() as u16).to_be_bytes());
        for (k, tag, v) in pairs {
            attr.extend_from_slice(&k.to_be_bytes());
            attr.push(b'[');
            attr.extend_from_slice(&1u16.to_be_bytes());
            attr.push(tag);
            attr.extend_from_slice(&v.to_be_bytes());
        }

        out.extend_from_slice(&1u16.to_be_bytes()); // attr name_idx = RuntimeInvisibleAnnotations
        out.extend_from_slice(&(attr.len() as u32).to_be_bytes());
        out.extend_from_slice(&attr);
        out
    }

    #[test]
    fn fabric_mod_with_mixin_and_class_tweaker_reports_supported_and_missing() {
        let cls = make_mixin_class(
            Some("Lnet/minecraft/server/MinecraftServer;"),
            Some("net.minecraft.server.level.ServerLevel$EntityCallbacks"),
        );
        let aw = b"classTweaker v1 official\n\
                   accessible field net/minecraft/core/MappedRegistry frozen Z\n\
                   transitive-inject-interface net/minecraft/world/entity/Entity com/example/Data\n";
        let jar = make_jar(&[
            (
                "fabric.mod.json",
                br#"{"schemaVersion":1,"id":"demo_mod","version":"1.0.0","mixins":["demo.mixins.json"],"accessWidener":"demo.classtweaker"}"#,
            ),
            (
                "demo.mixins.json",
                br#"{"package":"com.example.mixin","mixins":["ServerMixin"],"client":["IgnoredClientMixin"]}"#,
            ),
            ("com/example/mixin/ServerMixin.class", &cls),
            ("demo.classtweaker", aw),
        ]);

        let full_facade: BTreeSet<String> = [
            "net/minecraft/server/MinecraftServer",
            "net/minecraft/server/level/ServerLevel",
            "net/minecraft/core/MappedRegistry",
            "net/minecraft/world/entity/Entity",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();

        let ok = analyze_jar_bytes("demo.jar", &jar, &full_facade);
        assert_eq!(ok.status, CompatStatus::Supported);
        assert_eq!(ok.mixin_count, 1);
        assert_eq!(ok.access_widener_rules, 2);

        let partial_facade: BTreeSet<String> = ["net/minecraft/server/MinecraftServer"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let missing = analyze_jar_bytes("demo.jar", &jar, &partial_facade);
        assert_eq!(
            missing.status,
            CompatStatus::MissingFacadeClasses(vec![
                "net/minecraft/core/MappedRegistry".to_owned(),
                "net/minecraft/server/level/ServerLevel$EntityCallbacks".to_owned(),
                "net/minecraft/world/entity/Entity".to_owned(),
            ])
        );

        let md = format_markdown(&[ok, missing]);
        assert!(md.contains("| `demo_mod` | `1.0.0` | Fabric | 1 | 2 | Supported |"));
        assert!(md.contains("Missing 3 class(es)"));
    }

    #[test]
    fn handles_client_only_neoforge_and_invalid_json() {
        let client = make_jar(&[(
            "fabric.mod.json",
            br#"{"schemaVersion":1,"id":"hud_mod","version":"1.0","environment":"client"}"#,
        )]);
        assert_eq!(
            analyze_jar_bytes("hud.jar", &client, &BTreeSet::new()).status,
            CompatStatus::ClientOnly
        );

        let neoforge = make_jar(&[("META-INF/neoforge.mods.toml", b"modLoader='javafml'")]);
        assert_eq!(
            analyze_jar_bytes("nf.jar", &neoforge, &BTreeSet::new()).status,
            CompatStatus::UnsupportedLoader(LoaderKind::NeoForge)
        );

        let bad = make_jar(&[("fabric.mod.json", b"{not json")]);
        assert!(matches!(
            analyze_jar_bytes("bad.jar", &bad, &BTreeSet::new()).status,
            CompatStatus::InvalidMetadata(_)
        ));
    }

    #[test]
    fn integration_analyzes_real_fabric_api_nested_modules_if_present() {
        let Some(path) = std::env::var_os("FABRIC_API_JAR").map(std::path::PathBuf::from) else {
            eprintln!("skipping real fabric-api report test (FABRIC_API_JAR not set)");
            return;
        };
        if !path.is_file() {
            return;
        }
        let raw = fs::read(&path).unwrap();
        let mut outer = ZipArchive::new(Cursor::new(&raw)).unwrap();
        let top_meta = FabricModMetadata::parse_bytes(
            &read_entry_bounded(&mut outer, FABRIC_MOD_JSON, MAX_CONFIG_BYTES).unwrap(),
        )
        .unwrap();
        let mut reports = Vec::new();
        for jar_ref in &top_meta.jars {
            let nested = read_entry_bounded(&mut outer, &jar_ref.file, 8 * 1024 * 1024).unwrap();
            reports.push(analyze_jar_bytes(&jar_ref.file, &nested, &BTreeSet::new()));
        }
        assert_eq!(reports.len(), 45);
        assert_eq!(
            reports
                .iter()
                .filter(|r| r.status == CompatStatus::ClientOnly)
                .count(),
            7
        );
        // `fabric-api-base` has zero mixins and zero AW rules, so it passes even against an empty façade.
        let base = reports
            .iter()
            .find(|r| r.mod_id.as_deref() == Some("fabric-api-base"))
            .unwrap();
        assert_eq!(base.status, CompatStatus::Supported);
        // `fabric-lifecycle-events-v1` must report `MinecraftServer` via exact `@Mixin` extraction.
        let lc = reports
            .iter()
            .find(|r| r.mod_id.as_deref() == Some("fabric-lifecycle-events-v1"))
            .unwrap();
        assert!(
            lc.referenced_targets
                .iter()
                .any(|t| t == "net/minecraft/server/MinecraftServer")
        );
        assert!(
            lc.referenced_targets
                .iter()
                .any(|t| t == "net/minecraft/server/level/ServerLevel$EntityCallbacks")
        );
    }
}
