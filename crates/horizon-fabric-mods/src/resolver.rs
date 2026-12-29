//! Dependency, conflict, break, `provides`, and environment resolver for Fabric mods.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::jar::ScannedMod;
use crate::metadata::Side;
use crate::version::{FabricVersion, VersionRange};

/// Policy for handling multiple mods that declare the same `id`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuplicatePolicy {
    /// Pick the highest version when duplicates involve nested JiJ mods, but error if
    /// two top-level (`depth == 0`) mods share an ID with different versions.
    #[default]
    HighestVersionForNested,
    /// Always pick the highest version (preferring shallower depth on ties).
    HighestVersion,
    /// Treat any differing-version duplicate mod ID as a hard error.
    Error,
}

/// Resolution options including target side and built-in runtime versions.
#[derive(Debug, Clone)]
pub struct ResolveOptions {
    pub side: Side,
    /// Built-in environment entries (e.g. `minecraft`, `java`, `fabricloader`).
    pub environment: BTreeMap<String, FabricVersion>,
    pub duplicate_policy: DuplicatePolicy,
}

impl ResolveOptions {
    /// Construct options for a dedicated server with the given runtime versions.
    pub fn for_server(
        minecraft: &str,
        java: &str,
        fabric_loader: &str,
    ) -> Result<Self, crate::version::VersionError> {
        let mut environment = BTreeMap::new();
        environment.insert("minecraft".to_owned(), FabricVersion::parse(minecraft)?);
        environment.insert("java".to_owned(), FabricVersion::parse(java)?);
        environment.insert(
            "fabricloader".to_owned(),
            FabricVersion::parse(fabric_loader)?,
        );
        Ok(Self {
            side: Side::Server,
            environment,
            duplicate_policy: DuplicatePolicy::default(),
        })
    }
}

/// Severity of a resolver diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

/// Structured category for a resolver diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticCode {
    SkippedWrongEnvironment,
    DeduplicatedMod,
    MissingRecommendation,
    MissingSuggestion,
    DependencyCycle,
}

/// Non-fatal diagnostic produced during resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub mod_id: String,
    pub message: String,
}

/// Record of a scanned mod excluded from the final resolved load set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedMod {
    pub id: String,
    pub version: String,
    pub source: String,
    pub reason: String,
}

/// Hard resolution error preventing the mod set from loading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResolveError {
    DuplicateModId {
        mod_id: String,
        versions: Vec<String>,
    },
    ProvidesCollision {
        alias: String,
        existing: String,
        colliding: String,
    },
    MissingDependency {
        mod_id: String,
        dependency: String,
        required: String,
    },
    IncompatibleVersion {
        mod_id: String,
        dependency: String,
        required: String,
        found: String,
    },
    Breaks {
        mod_id: String,
        target: String,
        range: String,
        found: String,
    },
    Conflicts {
        mod_id: String,
        target: String,
        range: String,
        found: String,
    },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateModId { mod_id, versions } => {
                write!(
                    f,
                    "duplicate mod `{mod_id}` with conflicting versions: {}",
                    versions.join(", ")
                )
            }
            Self::ProvidesCollision {
                alias,
                existing,
                colliding,
            } => write!(
                f,
                "mod `{colliding}` provides `{alias}`, which collides with `{existing}`"
            ),
            Self::MissingDependency {
                mod_id,
                dependency,
                required,
            } => write!(
                f,
                "mod `{mod_id}` requires `{dependency}` ({required}), which is missing"
            ),
            Self::IncompatibleVersion {
                mod_id,
                dependency,
                required,
                found,
            } => write!(
                f,
                "mod `{mod_id}` requires `{dependency}` ({required}), but found `{found}`"
            ),
            Self::Breaks {
                mod_id,
                target,
                range,
                found,
            } => write!(
                f,
                "mod `{mod_id}` breaks `{target}` ({range}), and found `{found}`"
            ),
            Self::Conflicts {
                mod_id,
                target,
                range,
                found,
            } => write!(
                f,
                "mod `{mod_id}` conflicts with `{target}` ({range}), and found `{found}`"
            ),
        }
    }
}

impl std::error::Error for ResolveError {}

/// Successful resolution output in deterministic load order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Resolution {
    pub selected: Vec<ScannedMod>,
    pub skipped: Vec<SkippedMod>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Failure output containing all hard errors discovered alongside diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolveFailure {
    pub errors: Vec<ResolveError>,
    pub skipped: Vec<SkippedMod>,
    pub diagnostics: Vec<Diagnostic>,
}

impl fmt::Display for ResolveFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, err) in self.errors.iter().enumerate() {
            if i > 0 {
                f.write_str("; ")?;
            }
            write!(f, "{err}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ResolveFailure {}

#[derive(Clone)]
struct VersionEntry {
    owner_id: String,
    version: FabricVersion,
}

/// Resolve a set of scanned Fabric mods against target side and runtime environment versions.
pub fn resolve(
    mods: &[ScannedMod],
    options: &ResolveOptions,
) -> Result<Resolution, ResolveFailure> {
    let mut diagnostics = Vec::new();
    let mut skipped = Vec::new();
    let mut errors = Vec::new();

    // 1. Filter by environment side.
    let mut by_id: BTreeMap<String, Vec<&ScannedMod>> = BTreeMap::new();
    for m in mods {
        if !m.metadata.runs_on(options.side) {
            let reason = format!(
                "mod environment `{:?}` does not support `{:?}`",
                m.metadata.environment, options.side
            );
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::SkippedWrongEnvironment,
                mod_id: m.metadata.id.clone(),
                message: reason.clone(),
            });
            skipped.push(SkippedMod {
                id: m.metadata.id.clone(),
                version: m.metadata.version.clone(),
                source: m.display_source(),
                reason,
            });
            continue;
        }
        by_id.entry(m.metadata.id.clone()).or_default().push(m);
    }

    // 2. Deduplicate mod IDs deterministically.
    let mut selected_map: BTreeMap<String, (&ScannedMod, FabricVersion)> = BTreeMap::new();
    for (id, candidates) in by_id {
        let mut parsed: Vec<(&ScannedMod, FabricVersion)> = candidates
            .into_iter()
            .filter_map(|m| {
                FabricVersion::parse(&m.metadata.version)
                    .ok()
                    .map(|v| (m, v))
            })
            .collect();
        // Sort best-first: highest version, then shallowest depth, then lexicographic source.
        parsed.sort_by(|(am, av), (bm, bv)| {
            bv.cmp(av)
                .then_with(|| am.depth.cmp(&bm.depth))
                .then_with(|| am.display_source().cmp(&bm.display_source()))
        });
        if parsed.is_empty() {
            continue;
        }

        let distinct_versions: Vec<String> = {
            let mut seen = BTreeSet::new();
            parsed
                .iter()
                .filter(|(_, v)| seen.insert(v.as_str().to_owned()))
                .map(|(_, v)| v.as_str().to_owned())
                .collect()
        };
        let root_distinct_versions: usize = {
            let mut seen = BTreeSet::new();
            parsed
                .iter()
                .filter(|(m, _)| m.depth == 0)
                .map(|(_, v)| v.as_str().to_owned())
                .filter(|v| seen.insert(v.clone()))
                .count()
        };

        let conflict = distinct_versions.len() > 1
            && match options.duplicate_policy {
                DuplicatePolicy::Error => true,
                DuplicatePolicy::HighestVersionForNested => root_distinct_versions > 1,
                DuplicatePolicy::HighestVersion => false,
            };

        if conflict {
            errors.push(ResolveError::DuplicateModId {
                mod_id: id,
                versions: distinct_versions,
            });
            continue;
        }

        let mut iter = parsed.into_iter();
        let (winner, winner_ver) = iter.next().expect("non-empty candidates");
        for (loser, loser_ver) in iter {
            let reason = format!(
                "deduplicated in favor of `{}` version `{}`",
                winner.display_source(),
                winner_ver
            );
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::DeduplicatedMod,
                mod_id: id.clone(),
                message: format!(
                    "dropped `{}` version `{}`: {reason}",
                    loser.display_source(),
                    loser_ver
                ),
            });
            skipped.push(SkippedMod {
                id: id.clone(),
                version: loser.metadata.version.clone(),
                source: loser.display_source(),
                reason,
            });
        }
        selected_map.insert(id, (winner, winner_ver));
    }

    // 3. Build version index from built-in environment, real mod IDs, and `provides` aliases.
    let mut index: BTreeMap<String, VersionEntry> = BTreeMap::new();
    for (env_id, env_ver) in &options.environment {
        index.insert(
            env_id.clone(),
            VersionEntry {
                owner_id: env_id.clone(),
                version: env_ver.clone(),
            },
        );
    }
    for (id, (_, ver)) in &selected_map {
        if let Some(existing) = index.get(id) {
            errors.push(ResolveError::ProvidesCollision {
                alias: id.clone(),
                existing: existing.owner_id.clone(),
                colliding: id.clone(),
            });
            continue;
        }
        index.insert(
            id.clone(),
            VersionEntry {
                owner_id: id.clone(),
                version: ver.clone(),
            },
        );
    }
    for (id, (m, ver)) in &selected_map {
        for alias in &m.metadata.provides {
            if let Some(existing) = index.get(alias) {
                errors.push(ResolveError::ProvidesCollision {
                    alias: alias.clone(),
                    existing: existing.owner_id.clone(),
                    colliding: id.clone(),
                });
                continue;
            }
            index.insert(
                alias.clone(),
                VersionEntry {
                    owner_id: id.clone(),
                    version: ver.clone(),
                },
            );
        }
    }

    // 4. Evaluate depends, breaks, conflicts, recommends, and suggests.
    for (id, (m, _)) in &selected_map {
        for (dep_id, range) in &m.metadata.depends {
            match index.get(dep_id) {
                None => errors.push(ResolveError::MissingDependency {
                    mod_id: id.clone(),
                    dependency: dep_id.clone(),
                    required: range.to_string(),
                }),
                Some(entry) if !range.matches(&entry.version) => {
                    errors.push(ResolveError::IncompatibleVersion {
                        mod_id: id.clone(),
                        dependency: dep_id.clone(),
                        required: range.to_string(),
                        found: entry.version.to_string(),
                    });
                }
                Some(_) => {}
            }
        }

        for (target_id, range) in &m.metadata.breaks {
            if let Some(entry) = index.get(target_id)
                && entry.owner_id != *id
                && range.matches(&entry.version)
            {
                errors.push(ResolveError::Breaks {
                    mod_id: id.clone(),
                    target: target_id.clone(),
                    range: range.to_string(),
                    found: entry.version.to_string(),
                });
            }
        }

        for (target_id, range) in &m.metadata.conflicts {
            if let Some(entry) = index.get(target_id)
                && entry.owner_id != *id
                && range.matches(&entry.version)
            {
                errors.push(ResolveError::Conflicts {
                    mod_id: id.clone(),
                    target: target_id.clone(),
                    range: range.to_string(),
                    found: entry.version.to_string(),
                });
            }
        }

        check_optional(
            id,
            &m.metadata.recommends,
            &index,
            DiagnosticCode::MissingRecommendation,
            "recommended",
            &mut diagnostics,
        );
        check_optional(
            id,
            &m.metadata.suggests,
            &index,
            DiagnosticCode::MissingSuggestion,
            "suggested",
            &mut diagnostics,
        );
    }

    if !errors.is_empty() {
        return Err(ResolveFailure {
            errors,
            skipped,
            diagnostics,
        });
    }

    // 5. Deterministic topological sort by dependencies (breaking ties / cycles by mod ID).
    let order = topo_sort(&selected_map, &index, &mut diagnostics);
    let selected = order
        .into_iter()
        .map(|id| selected_map[&id].0.clone())
        .collect();

    Ok(Resolution {
        selected,
        skipped,
        diagnostics,
    })
}

fn check_optional(
    mod_id: &str,
    map: &BTreeMap<String, VersionRange>,
    index: &BTreeMap<String, VersionEntry>,
    code: DiagnosticCode,
    label: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (dep_id, range) in map {
        let missing = match index.get(dep_id) {
            None => Some(format!(
                "{label} dependency `{dep_id}` ({range}) is not installed"
            )),
            Some(entry) if !range.matches(&entry.version) => Some(format!(
                "{label} dependency `{dep_id}` ({range}) did not match installed `{}`",
                entry.version
            )),
            Some(_) => None,
        };
        if let Some(message) = missing {
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Warning,
                code: code.clone(),
                mod_id: mod_id.to_owned(),
                message,
            });
        }
    }
}

fn topo_sort(
    selected_map: &BTreeMap<String, (&ScannedMod, FabricVersion)>,
    index: &BTreeMap<String, VersionEntry>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<String> {
    let mut dependents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();

    for id in selected_map.keys() {
        indegree.insert(id.clone(), 0);
        dependents.entry(id.clone()).or_default();
    }

    for (id, (m, _)) in selected_map {
        let mut deps = BTreeSet::new();
        for dep_id in m.metadata.depends.keys() {
            if let Some(entry) = index.get(dep_id)
                && entry.owner_id != *id
                && selected_map.contains_key(&entry.owner_id)
            {
                deps.insert(entry.owner_id.clone());
            }
        }
        *indegree.get_mut(id).expect("node exists") = deps.len();
        for dep in deps {
            dependents.entry(dep).or_default().insert(id.clone());
        }
    }

    let mut ready: BTreeSet<String> = indegree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut remaining: BTreeSet<String> = selected_map.keys().cloned().collect();
    let mut order = Vec::with_capacity(selected_map.len());

    while !remaining.is_empty() {
        let next = if let Some(first) = ready.pop_first() {
            first
        } else {
            // Break cycle deterministically using the smallest remaining mod ID.
            let cycle_pick = remaining
                .iter()
                .next()
                .expect("non-empty remaining")
                .clone();
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::DependencyCycle,
                mod_id: cycle_pick.clone(),
                message: format!(
                    "dependency cycle detected; ordering `{cycle_pick}` deterministically"
                ),
            });
            cycle_pick
        };

        if !remaining.remove(&next) {
            continue;
        }
        order.push(next.clone());
        if let Some(children) = dependents.get(&next) {
            for child in children {
                if !remaining.contains(child) {
                    continue;
                }
                let deg = indegree.get_mut(child).expect("child exists");
                if *deg > 0 {
                    *deg -= 1;
                }
                if *deg == 0 {
                    ready.insert(child.clone());
                }
            }
        }
    }

    // Keep ordering reproducible even if callers inspect diagnostic order.
    diagnostics.sort_by(|a, b| {
        a.mod_id
            .cmp(&b.mod_id)
            .then_with(|| format!("{:?}", a.code).cmp(&format!("{:?}", b.code)))
            .then_with(|| {
                if a.message == b.message {
                    Ordering::Equal
                } else {
                    a.message.cmp(&b.message)
                }
            })
    });

    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jar::{LoaderKind, scan_jar};
    use crate::metadata::FabricModMetadata;
    use std::path::PathBuf;

    fn make_mod(json: &str, source: &str, depth: usize) -> ScannedMod {
        ScannedMod {
            loader: LoaderKind::Fabric,
            source_path: PathBuf::from(source),
            parent_chain: if depth == 0 {
                Vec::new()
            } else {
                vec!["parent_mod".to_owned()]
            },
            nested_path: if depth == 0 {
                Vec::new()
            } else {
                vec!["META-INF/jars/nested.jar".to_owned()]
            },
            depth,
            nested_count: 0,
            metadata: FabricModMetadata::parse_json(json).unwrap(),
        }
    }

    fn server_opts() -> ResolveOptions {
        ResolveOptions::for_server("26.4.1", "25", "0.20.1").unwrap()
    }

    #[test]
    fn resolves_satisfied_graph_in_topological_order_and_skips_client_only() {
        let lib = make_mod(
            r#"{"schemaVersion":1,"id":"lib_a","version":"1.2.0","provides":["lib_legacy"]}"#,
            "lib_a.jar",
            0,
        );
        let app = make_mod(
            r#"{"schemaVersion":1,"id":"app_b","version":"2.0.0","depends":{"lib_legacy":">=1.0","minecraft":"~26.4-","java":">=25","fabricloader":">=0.20.0"}}"#,
            "app_b.jar",
            0,
        );
        let client = make_mod(
            r#"{"schemaVersion":1,"id":"hud_c","version":"1.0.0","environment":"client"}"#,
            "hud_c.jar",
            0,
        );

        let res = resolve(&[app, client, lib], &server_opts()).unwrap();
        let ids: Vec<&str> = res
            .selected
            .iter()
            .map(|m| m.metadata.id.as_str())
            .collect();
        assert_eq!(ids, vec!["lib_a", "app_b"]);
        assert_eq!(res.skipped.len(), 1);
        assert_eq!(res.skipped[0].id, "hud_c");
    }

    #[test]
    fn reports_missing_dep_incompatible_version_breaks_and_conflicts() {
        let a = make_mod(
            r#"{"schemaVersion":1,"id":"mod_a","version":"1.0.0","depends":{"missing_lib":"*","minecraft":">=27.0"},"breaks":{"mod_b":">=2.0"},"conflicts":{"mod_c":"*"}}"#,
            "a.jar",
            0,
        );
        let b = make_mod(
            r#"{"schemaVersion":1,"id":"mod_b","version":"2.1.0"}"#,
            "b.jar",
            0,
        );
        let c = make_mod(
            r#"{"schemaVersion":1,"id":"mod_c","version":"0.5.0"}"#,
            "c.jar",
            0,
        );

        let err = resolve(&[a, b, c], &server_opts()).unwrap_err();
        assert!(err.errors.iter().any(|e| matches!(
            e,
            ResolveError::MissingDependency { dependency, .. } if dependency == "missing_lib"
        )));
        assert!(err.errors.iter().any(|e| matches!(
            e,
            ResolveError::IncompatibleVersion { dependency, .. } if dependency == "minecraft"
        )));
        assert!(err.errors.iter().any(|e| matches!(
            e,
            ResolveError::Breaks { target, .. } if target == "mod_b"
        )));
        assert!(err.errors.iter().any(|e| matches!(
            e,
            ResolveError::Conflicts { target, .. } if target == "mod_c"
        )));
    }

    #[test]
    fn deduplicates_nested_jij_by_highest_version() {
        let old = make_mod(
            r#"{"schemaVersion":1,"id":"shared_lib","version":"1.0.0"}"#,
            "a.jar",
            1,
        );
        let new = make_mod(
            r#"{"schemaVersion":1,"id":"shared_lib","version":"1.4.0"}"#,
            "b.jar",
            1,
        );
        let res = resolve(&[old, new], &server_opts()).unwrap();
        assert_eq!(res.selected.len(), 1);
        assert_eq!(res.selected[0].metadata.version, "1.4.0");
        assert_eq!(res.skipped.len(), 1);
        assert_eq!(res.skipped[0].version, "1.0.0");

        // Two conflicting top-level mods error under HighestVersionForNested.
        let r1 = make_mod(
            r#"{"schemaVersion":1,"id":"dup_root","version":"1.0.0"}"#,
            "r1.jar",
            0,
        );
        let r2 = make_mod(
            r#"{"schemaVersion":1,"id":"dup_root","version":"2.0.0"}"#,
            "r2.jar",
            0,
        );
        let err = resolve(&[r1, r2], &server_opts()).unwrap_err();
        assert!(matches!(
            err.errors.as_slice(),
            [ResolveError::DuplicateModId { mod_id, .. }] if mod_id == "dup_root"
        ));
    }

    #[test]
    fn integration_resolves_real_fabric_api_on_server_if_present() {
        let path = std::env::var_os("FABRIC_API_JAR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(
                    "/home/seand/Projects/FastFabricServer/.local/fabric-test/fabric-api-0.170.1+26.4.1.jar",
                )
            });
        if !path.is_file() {
            eprintln!(
                "skipping real fabric-api resolver test (not present at {})",
                path.display()
            );
            return;
        }
        let scanned = scan_jar(&path).expect("real fabric-api jar should scan cleanly");
        let res = resolve(&scanned, &server_opts()).expect(
            "real fabric-api should resolve cleanly on server 26.4.1/java 25/loader 0.20.1",
        );
        assert_eq!(res.skipped.len(), 7);
        assert_eq!(res.selected.len(), 39);
    }
}
