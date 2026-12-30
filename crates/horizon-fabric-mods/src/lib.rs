//! Pure-Rust Fabric mod discovery, metadata parsing, version predicate matching,
//! safe Jar-in-Jar extraction, loader classification, and dependency resolution.
//!
//! This crate performs no network I/O and spawns no JVM. It is designed to sit in
//! the `platform` layer with `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

pub mod jar;
pub mod metadata;
pub mod report;
pub mod resolver;
pub mod version;

pub use jar::{
    LoaderKind, ScanDiagnostic, ScanError, ScanLimits, ScanReport, ScannedMod, SkippedFile,
    SkippedReason, classify_loader, classify_loader_bytes, scan_dir, scan_dir_with_limits,
    scan_jar, scan_jar_bytes, scan_jar_bytes_with_limits, scan_jar_with_limits,
};
pub use metadata::{
    Entrypoint, Environment, FabricModMetadata, MetadataError, MixinConfig, ModIcon, NestedJarRef,
    Person, Side, is_valid_mod_id,
};
pub use report::{
    CompatStatus, ModCompatReport, analyze_jar, analyze_jar_bytes, extract_mixin_targets,
    format_markdown, parse_class_tweaker_targets,
};
pub use resolver::{
    Diagnostic, DiagnosticCode, DiagnosticSeverity, DuplicatePolicy, Resolution, ResolveError,
    ResolveFailure, ResolveOptions, SkippedMod, resolve,
};
pub use version::{FabricVersion, VersionError, VersionPredicate, VersionRange};
