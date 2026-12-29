//! JAR scanning, loader classification, and safe recursive Jar-in-Jar extraction.

use std::fmt;
use std::fs;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::metadata::{FabricModMetadata, MetadataError};

const FABRIC_MOD_JSON: &str = "fabric.mod.json";
const NEOFORGE_MODS_TOML: &str = "META-INF/neoforge.mods.toml";
const FORGE_MODS_TOML: &str = "META-INF/mods.toml";
const BUKKIT_PLUGIN_YML: &str = "plugin.yml";
const PAPER_PLUGIN_YML: &str = "paper-plugin.yml";

/// Detected Minecraft mod/plugin loader format for a JAR archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LoaderKind {
    Fabric,
    NeoForge,
    Forge,
    Bukkit,
    Unknown,
}

impl fmt::Display for LoaderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fabric => f.write_str("Fabric"),
            Self::NeoForge => f.write_str("NeoForge"),
            Self::Forge => f.write_str("Forge"),
            Self::Bukkit => f.write_str("Bukkit/Paper"),
            Self::Unknown => f.write_str("Unknown"),
        }
    }
}

/// Resource and nesting limits enforced while scanning JARs and nested JiJ archives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanLimits {
    /// Maximum Jar-in-Jar recursion depth (root JAR is depth `0`). Default: `4`.
    pub max_nesting_depth: usize,
    /// Maximum uncompressed bytes read for `fabric.mod.json`. Default: 1 MiB.
    pub max_metadata_bytes: usize,
    /// Maximum uncompressed bytes read for a single nested JAR. Default: 64 MiB.
    pub max_nested_jar_bytes: usize,
    /// Maximum cumulative uncompressed bytes extracted across nested JARs of one root. Default: 256 MiB.
    pub max_total_nested_bytes: usize,
    /// Maximum number of nested JARs processed under one root JAR. Default: `256`.
    pub max_nested_jars: usize,
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            max_nesting_depth: 4,
            max_metadata_bytes: 1024 * 1024,
            max_nested_jar_bytes: 64 * 1024 * 1024,
            max_total_nested_bytes: 256 * 1024 * 1024,
            max_nested_jars: 256,
        }
    }
}

/// Errors returned when scanning a JAR archive fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanError {
    Io {
        path: PathBuf,
        message: String,
    },
    CorruptArchive {
        source: String,
        message: String,
    },
    MissingEntry {
        source: String,
        entry: String,
    },
    InvalidNestedPath {
        source: String,
        path: String,
    },
    MaxDepthExceeded {
        source: String,
        depth: usize,
        limit: usize,
    },
    SizeLimitExceeded {
        source: String,
        entry: String,
        limit: usize,
    },
    TooManyNestedJars {
        source: String,
        limit: usize,
    },
    Metadata {
        source: String,
        error: MetadataError,
    },
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, message } => {
                write!(f, "I/O error reading `{}`: {message}", path.display())
            }
            Self::CorruptArchive { source, message } => {
                write!(f, "corrupt JAR archive `{source}`: {message}")
            }
            Self::MissingEntry { source, entry } => {
                write!(f, "missing entry `{entry}` in `{source}`")
            }
            Self::InvalidNestedPath { source, path } => {
                write!(f, "invalid nested JAR path `{path}` in `{source}`")
            }
            Self::MaxDepthExceeded {
                source,
                depth,
                limit,
            } => write!(
                f,
                "nested JAR depth {depth} exceeds limit {limit} in `{source}`"
            ),
            Self::SizeLimitExceeded {
                source,
                entry,
                limit,
            } => write!(
                f,
                "entry `{entry}` in `{source}` exceeds uncompressed size limit of {limit} bytes"
            ),
            Self::TooManyNestedJars { source, limit } => {
                write!(f, "nested JAR count in `{source}` exceeds limit {limit}")
            }
            Self::Metadata { source, error } => {
                write!(f, "invalid metadata in `{source}`: {error}")
            }
        }
    }
}

impl std::error::Error for ScanError {}

/// A scanned Fabric mod (either a top-level `.jar` or a nested Jar-in-Jar entry).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScannedMod {
    pub loader: LoaderKind,
    pub source_path: PathBuf,
    /// Chain of enclosing mod IDs from outermost root to direct parent (empty for root mods).
    pub parent_chain: Vec<String>,
    /// Chain of nested ZIP entry paths from outermost root to this archive (empty for root mods).
    pub nested_path: Vec<String>,
    /// Nesting depth (`0` for root JARs, `1..=max_nesting_depth` for JiJ entries).
    pub depth: usize,
    /// Total number of nested Fabric mods transitively discovered inside this archive.
    pub nested_count: usize,
    pub metadata: FabricModMetadata,
}

impl ScannedMod {
    /// Human-readable source identifier including any nested JAR path chain.
    pub fn display_source(&self) -> String {
        if self.nested_path.is_empty() {
            self.source_path.display().to_string()
        } else {
            format!(
                "{}!/{}",
                self.source_path.display(),
                self.nested_path.join("!/")
            )
        }
    }
}

/// Reason a directory entry was skipped during `scan_dir`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkippedReason {
    Directory,
    Hidden,
    Disabled,
    NotJar,
    NonFabric(LoaderKind),
}

/// Record of an entry skipped while scanning a mods directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedFile {
    pub path: PathBuf,
    pub reason: SkippedReason,
}

/// Non-fatal diagnostic emitted while scanning JARs or directories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanDiagnostic {
    pub source: String,
    pub message: String,
}

/// Result of scanning a mods directory.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ScanReport {
    pub mods: Vec<ScannedMod>,
    pub skipped: Vec<SkippedFile>,
    pub diagnostics: Vec<ScanDiagnostic>,
    pub errors: Vec<String>,
}

/// Classify the loader type of a JAR file on disk.
pub fn classify_loader(path: &Path) -> Result<LoaderKind, ScanError> {
    let file = fs::File::open(path).map_err(|e| ScanError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    let source = path.display().to_string();
    classify_archive(file, &source)
}

/// Classify the loader type of an in-memory JAR archive.
pub fn classify_loader_bytes(bytes: &[u8], source: &str) -> Result<LoaderKind, ScanError> {
    classify_archive(Cursor::new(bytes), source)
}

fn classify_archive<R: Read + Seek>(reader: R, source: &str) -> Result<LoaderKind, ScanError> {
    let mut archive = ZipArchive::new(reader).map_err(|e| ScanError::CorruptArchive {
        source: source.to_owned(),
        message: e.to_string(),
    })?;
    Ok(detect_loader(&mut archive))
}

fn detect_loader<R: Read + Seek>(archive: &mut ZipArchive<R>) -> LoaderKind {
    if archive.by_name(FABRIC_MOD_JSON).is_ok() {
        return LoaderKind::Fabric;
    }
    if archive.by_name(NEOFORGE_MODS_TOML).is_ok() {
        return LoaderKind::NeoForge;
    }
    if archive.by_name(FORGE_MODS_TOML).is_ok() {
        return LoaderKind::Forge;
    }
    if archive.by_name(BUKKIT_PLUGIN_YML).is_ok() || archive.by_name(PAPER_PLUGIN_YML).is_ok() {
        return LoaderKind::Bukkit;
    }
    LoaderKind::Unknown
}

/// Scan a single Fabric `.jar` file with default limits, recursively extracting nested JiJ mods.
pub fn scan_jar(path: &Path) -> Result<Vec<ScannedMod>, ScanError> {
    scan_jar_with_limits(path, &ScanLimits::default())
}

/// Scan a single Fabric `.jar` file with custom limits.
pub fn scan_jar_with_limits(
    path: &Path,
    limits: &ScanLimits,
) -> Result<Vec<ScannedMod>, ScanError> {
    let file = fs::File::open(path).map_err(|e| ScanError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    let source = path.display().to_string();
    let mut budget = ScanBudget::new(limits);
    let mut out = Vec::new();
    let mut diagnostics = Vec::new();
    scan_archive_recursive(
        file,
        path,
        &source,
        Vec::new(),
        Vec::new(),
        0,
        limits,
        &mut budget,
        &mut out,
        &mut diagnostics,
    )?;
    Ok(out)
}

/// Scan an in-memory Fabric `.jar` archive with default limits.
pub fn scan_jar_bytes(source: &Path, bytes: &[u8]) -> Result<Vec<ScannedMod>, ScanError> {
    scan_jar_bytes_with_limits(source, bytes, &ScanLimits::default())
}

/// Scan an in-memory Fabric `.jar` archive with custom limits.
pub fn scan_jar_bytes_with_limits(
    source_path: &Path,
    bytes: &[u8],
    limits: &ScanLimits,
) -> Result<Vec<ScannedMod>, ScanError> {
    let source = source_path.display().to_string();
    let mut budget = ScanBudget::new(limits);
    let mut out = Vec::new();
    let mut diagnostics = Vec::new();
    scan_archive_recursive(
        Cursor::new(bytes),
        source_path,
        &source,
        Vec::new(),
        Vec::new(),
        0,
        limits,
        &mut budget,
        &mut out,
        &mut diagnostics,
    )?;
    Ok(out)
}

/// Scan a mods directory with default limits. Entries are processed in deterministic sorted order.
pub fn scan_dir(dir: &Path) -> Result<ScanReport, ScanError> {
    scan_dir_with_limits(dir, &ScanLimits::default())
}

/// Scan a mods directory with custom limits.
pub fn scan_dir_with_limits(dir: &Path, limits: &ScanLimits) -> Result<ScanReport, ScanError> {
    let read_dir = fs::read_dir(dir).map_err(|e| ScanError::Io {
        path: dir.to_path_buf(),
        message: e.to_string(),
    })?;
    let mut paths = Vec::new();
    for entry in read_dir {
        let entry = entry.map_err(|e| ScanError::Io {
            path: dir.to_path_buf(),
            message: e.to_string(),
        })?;
        paths.push(entry.path());
    }
    paths.sort();

    let mut report = ScanReport::default();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name.starts_with('.') {
            report.skipped.push(SkippedFile {
                path,
                reason: SkippedReason::Hidden,
            });
            continue;
        }
        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        if meta.is_dir() {
            report.skipped.push(SkippedFile {
                path,
                reason: SkippedReason::Directory,
            });
            continue;
        }
        if name.ends_with(".jar.disabled") || name.ends_with(".disabled") {
            report.skipped.push(SkippedFile {
                path,
                reason: SkippedReason::Disabled,
            });
            continue;
        }
        if !name.ends_with(".jar") {
            report.skipped.push(SkippedFile {
                path,
                reason: SkippedReason::NotJar,
            });
            continue;
        }

        let loader = match classify_loader(&path) {
            Ok(l) => l,
            Err(e) => {
                report.errors.push(e.to_string());
                continue;
            }
        };
        if loader != LoaderKind::Fabric {
            report.diagnostics.push(ScanDiagnostic {
                source: path.display().to_string(),
                message: format!("skipping {loader} JAR (not a Fabric mod)"),
            });
            report.skipped.push(SkippedFile {
                path,
                reason: SkippedReason::NonFabric(loader),
            });
            continue;
        }

        let file = match fs::File::open(&path) {
            Ok(f) => f,
            Err(e) => {
                report.errors.push(
                    ScanError::Io {
                        path: path.clone(),
                        message: e.to_string(),
                    }
                    .to_string(),
                );
                continue;
            }
        };
        let source = path.display().to_string();
        let mut budget = ScanBudget::new(limits);
        match scan_archive_recursive(
            file,
            &path,
            &source,
            Vec::new(),
            Vec::new(),
            0,
            limits,
            &mut budget,
            &mut report.mods,
            &mut report.diagnostics,
        ) {
            Ok(_) => {}
            Err(e) => report.errors.push(e.to_string()),
        }
    }
    Ok(report)
}

struct ScanBudget {
    nested_jars: usize,
    nested_bytes: usize,
}

impl ScanBudget {
    fn new(_limits: &ScanLimits) -> Self {
        Self {
            nested_jars: 0,
            nested_bytes: 0,
        }
    }
}

fn scan_archive_recursive<R: Read + Seek>(
    reader: R,
    source_path: &Path,
    source_label: &str,
    parent_chain: Vec<String>,
    nested_path: Vec<String>,
    depth: usize,
    limits: &ScanLimits,
    budget: &mut ScanBudget,
    out: &mut Vec<ScannedMod>,
    diagnostics: &mut Vec<ScanDiagnostic>,
) -> Result<Option<usize>, ScanError> {
    let mut archive = ZipArchive::new(reader).map_err(|e| ScanError::CorruptArchive {
        source: source_label.to_owned(),
        message: e.to_string(),
    })?;

    let loader = detect_loader(&mut archive);
    if loader != LoaderKind::Fabric {
        if depth == 0 {
            return Err(ScanError::MissingEntry {
                source: source_label.to_owned(),
                entry: FABRIC_MOD_JSON.to_owned(),
            });
        }
        diagnostics.push(ScanDiagnostic {
            source: source_label.to_owned(),
            message: format!("nested JAR has no {FABRIC_MOD_JSON} (detected {loader}); skipping"),
        });
        return Ok(None);
    }

    let meta_bytes = read_entry_bounded(
        &mut archive,
        FABRIC_MOD_JSON,
        source_label,
        limits.max_metadata_bytes,
    )?;
    let metadata =
        FabricModMetadata::parse_bytes(&meta_bytes).map_err(|error| ScanError::Metadata {
            source: source_label.to_owned(),
            error,
        })?;

    let mod_index = out.len();
    let mod_id = metadata.id.clone();
    let jar_refs = metadata.jars.clone();
    out.push(ScannedMod {
        loader,
        source_path: source_path.to_path_buf(),
        parent_chain: parent_chain.clone(),
        nested_path: nested_path.clone(),
        depth,
        nested_count: 0,
        metadata,
    });

    let mut total_nested_mods = 0usize;
    for jar_ref in jar_refs {
        validate_nested_path(source_label, &jar_ref.file)?;
        let next_depth = depth + 1;
        if next_depth > limits.max_nesting_depth {
            return Err(ScanError::MaxDepthExceeded {
                source: format!("{source_label}!/{}", jar_ref.file),
                depth: next_depth,
                limit: limits.max_nesting_depth,
            });
        }
        if budget.nested_jars >= limits.max_nested_jars {
            return Err(ScanError::TooManyNestedJars {
                source: source_label.to_owned(),
                limit: limits.max_nested_jars,
            });
        }
        budget.nested_jars += 1;

        let remaining_budget = limits
            .max_total_nested_bytes
            .saturating_sub(budget.nested_bytes);
        let entry_limit = limits.max_nested_jar_bytes.min(remaining_budget);
        let child_bytes =
            read_entry_bounded(&mut archive, &jar_ref.file, source_label, entry_limit)?;
        budget.nested_bytes = budget.nested_bytes.saturating_add(child_bytes.len());

        let mut child_parents = parent_chain.clone();
        child_parents.push(mod_id.clone());
        let mut child_nested_path = nested_path.clone();
        child_nested_path.push(jar_ref.file.clone());
        let child_label = format!("{source_label}!/{}", jar_ref.file);

        if let Some(child_nested) = scan_archive_recursive(
            Cursor::new(&child_bytes),
            source_path,
            &child_label,
            child_parents,
            child_nested_path,
            next_depth,
            limits,
            budget,
            out,
            diagnostics,
        )? {
            total_nested_mods += 1 + child_nested;
        }
    }

    out[mod_index].nested_count = total_nested_mods;
    Ok(Some(total_nested_mods))
}

/// Reject absolute paths, Windows drive prefixes, backslashes, NUL bytes, `.` and `..`.
fn validate_nested_path(source: &str, path: &str) -> Result<(), ScanError> {
    let invalid = || ScanError::InvalidNestedPath {
        source: source.to_owned(),
        path: path.to_owned(),
    };
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.contains('\0')
    {
        return Err(invalid());
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(invalid());
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(invalid());
        }
    }
    Ok(())
}

/// Read a ZIP entry strictly bounded to `max_bytes`, defending against lying headers / zip bombs.
fn read_entry_bounded<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    entry_name: &str,
    source: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, ScanError> {
    let entry = archive
        .by_name(entry_name)
        .map_err(|_| ScanError::MissingEntry {
            source: source.to_owned(),
            entry: entry_name.to_owned(),
        })?;
    if entry.size() > max_bytes as u64 {
        return Err(ScanError::SizeLimitExceeded {
            source: source.to_owned(),
            entry: entry_name.to_owned(),
            limit: max_bytes,
        });
    }
    let cap = max_bytes.saturating_add(1) as u64;
    let mut buf = Vec::new();
    entry
        .take(cap)
        .read_to_end(&mut buf)
        .map_err(|e| ScanError::CorruptArchive {
            source: source.to_owned(),
            message: format!("failed reading `{entry_name}`: {e}"),
        })?;
    if buf.len() > max_bytes {
        return Err(ScanError::SizeLimitExceeded {
            source: source.to_owned(),
            entry: entry_name.to_owned(),
            limit: max_bytes,
        });
    }
    Ok(buf)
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

    fn fabric_json(id: &str, version: &str, jars: &[&str]) -> String {
        let jar_list: Vec<serde_json::Value> = jars
            .iter()
            .map(|f| serde_json::json!({ "file": f }))
            .collect();
        serde_json::json!({
            "schemaVersion": 1,
            "id": id,
            "version": version,
            "jars": jar_list,
        })
        .to_string()
    }

    #[test]
    fn classifies_all_loader_types_and_corrupt_jar() {
        let fabric = make_jar(&[(
            "fabric.mod.json",
            br#"{"schemaVersion":1,"id":"fm","version":"1"}"#,
        )]);
        let neoforge = make_jar(&[("META-INF/neoforge.mods.toml", b"modLoader='javafml'")]);
        let forge = make_jar(&[("META-INF/mods.toml", b"modLoader='javafml'")]);
        let bukkit = make_jar(&[("plugin.yml", b"name: Demo\n")]);
        let paper = make_jar(&[("paper-plugin.yml", b"name: Demo\n")]);
        let unknown = make_jar(&[("README.txt", b"hi")]);

        assert_eq!(
            classify_loader_bytes(&fabric, "f.jar").unwrap(),
            LoaderKind::Fabric
        );
        assert_eq!(
            classify_loader_bytes(&neoforge, "n.jar").unwrap(),
            LoaderKind::NeoForge
        );
        assert_eq!(
            classify_loader_bytes(&forge, "fg.jar").unwrap(),
            LoaderKind::Forge
        );
        assert_eq!(
            classify_loader_bytes(&bukkit, "b.jar").unwrap(),
            LoaderKind::Bukkit
        );
        assert_eq!(
            classify_loader_bytes(&paper, "p.jar").unwrap(),
            LoaderKind::Bukkit
        );
        assert_eq!(
            classify_loader_bytes(&unknown, "u.jar").unwrap(),
            LoaderKind::Unknown
        );
        assert!(matches!(
            classify_loader_bytes(b"not a zip", "bad.jar"),
            Err(ScanError::CorruptArchive { .. })
        ));
    }

    #[test]
    fn recursive_jij_allows_depth_4_and_rejects_depth_5() {
        // Build chain: d0 -> d1 -> d2 -> d3 -> d4 (valid at max_nesting_depth = 4).
        let d4 = make_jar(&[(
            "fabric.mod.json",
            fabric_json("mod_d4", "1.0", &[]).as_bytes(),
        )]);
        let d3 = make_jar(&[
            (
                "fabric.mod.json",
                fabric_json("mod_d3", "1.0", &["META-INF/jars/d4.jar"]).as_bytes(),
            ),
            ("META-INF/jars/d4.jar", &d4),
        ]);
        let d2 = make_jar(&[
            (
                "fabric.mod.json",
                fabric_json("mod_d2", "1.0", &["META-INF/jars/d3.jar"]).as_bytes(),
            ),
            ("META-INF/jars/d3.jar", &d3),
        ]);
        let d1 = make_jar(&[
            (
                "fabric.mod.json",
                fabric_json("mod_d1", "1.0", &["META-INF/jars/d2.jar"]).as_bytes(),
            ),
            ("META-INF/jars/d2.jar", &d2),
        ]);
        let d0 = make_jar(&[
            (
                "fabric.mod.json",
                fabric_json("mod_d0", "1.0", &["META-INF/jars/d1.jar"]).as_bytes(),
            ),
            ("META-INF/jars/d1.jar", &d1),
        ]);

        let scanned = scan_jar_bytes(Path::new("d0.jar"), &d0).unwrap();
        assert_eq!(scanned.len(), 5);
        assert_eq!(scanned[0].depth, 0);
        assert_eq!(scanned[0].nested_count, 4);
        assert_eq!(scanned[4].depth, 4);
        assert_eq!(
            scanned[4].parent_chain,
            vec!["mod_d0", "mod_d1", "mod_d2", "mod_d3"]
        );

        // Wrap one more level to produce depth 5 -> must fail.
        let root5 = make_jar(&[
            (
                "fabric.mod.json",
                fabric_json("mod_root", "1.0", &["META-INF/jars/d0.jar"]).as_bytes(),
            ),
            ("META-INF/jars/d0.jar", &d0),
        ]);
        assert!(matches!(
            scan_jar_bytes(Path::new("root5.jar"), &root5),
            Err(ScanError::MaxDepthExceeded {
                depth: 5,
                limit: 4,
                ..
            })
        ));
    }

    #[test]
    fn rejects_path_traversal_and_oversized_metadata() {
        for bad in [
            "../evil.jar",
            "/etc/passwd",
            "a\\b.jar",
            "C:/evil.jar",
            "META-INF/../x.jar",
        ] {
            let jar = make_jar(&[(
                "fabric.mod.json",
                fabric_json("evil_mod", "1.0", &[bad]).as_bytes(),
            )]);
            assert!(
                matches!(
                    scan_jar_bytes(Path::new("evil.jar"), &jar),
                    Err(ScanError::InvalidNestedPath { .. })
                ),
                "expected InvalidNestedPath for `{bad}`"
            );
        }

        let big_json = format!(
            r#"{{"schemaVersion":1,"id":"big_mod","version":"1.0","description":"{}"}}"#,
            "x".repeat(2048)
        );
        let jar = make_jar(&[("fabric.mod.json", big_json.as_bytes())]);
        let limits = ScanLimits {
            max_metadata_bytes: 512,
            ..ScanLimits::default()
        };
        assert!(matches!(
            scan_jar_bytes_with_limits(Path::new("big.jar"), &jar, &limits),
            Err(ScanError::SizeLimitExceeded { .. })
        ));
    }

    #[test]
    fn scan_dir_skips_disabled_and_non_fabric_jars() {
        let dir =
            std::env::temp_dir().join(format!("horizon-fabric-mods-scan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let fabric = make_jar(&[(
            "fabric.mod.json",
            fabric_json("good_mod", "1.0.0", &[]).as_bytes(),
        )]);
        let forge = make_jar(&[("META-INF/mods.toml", b"modLoader='javafml'")]);
        fs::write(dir.join("good.jar"), fabric).unwrap();
        fs::write(dir.join("forge.jar"), forge).unwrap();
        fs::write(dir.join("off.jar.disabled"), b"ignored").unwrap();
        fs::write(dir.join("notes.txt"), b"ignored").unwrap();
        fs::write(dir.join(".hidden.jar"), b"ignored").unwrap();

        let report = scan_dir(&dir).unwrap();
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(report.mods.len(), 1);
        assert_eq!(report.mods[0].metadata.id, "good_mod");
        assert!(report.errors.is_empty());
        assert_eq!(report.skipped.len(), 4);
    }

    #[test]
    fn integration_real_fabric_api_jar_if_present() {
        let path = std::env::var_os("FABRIC_API_JAR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(
                    "/home/seand/Projects/FastFabricServer/.local/fabric-test/fabric-api-0.170.1+26.4.1.jar",
                )
            });
        if !path.is_file() {
            eprintln!(
                "skipping real fabric-api integration test (not present at {})",
                path.display()
            );
            return;
        }
        let scanned = scan_jar(&path).expect("real fabric-api jar should scan cleanly");
        let root = &scanned[0];
        assert_eq!(root.metadata.id, "fabric-api");
        assert_eq!(root.nested_count, 45);
        assert_eq!(scanned.len(), 46);
    }
}
