//! Fabric version parsing and predicate matching.
//!
//! Fabric Loader uses a flexible Semantic Versioning variant:
//! - Numeric cores may have one or more dot-separated integers (e.g. `25`, `26.4`,
//!   `26.4.1`, `1.2.3.4`), with missing trailing components treated as `0`.
//! - Pre-release suffixes (`-<id>`) compare dot-separated identifiers per SemVer 2.0,
//!   except a bare trailing `-` (e.g. `~26.4-`) represents the lowest possible
//!   pre-release of that core version, strictly less than `26.4-alpha.1` and `26.4`.
//! - Build metadata (`+<meta>`) is preserved for display and ignored for ordering.
//! - Non-numeric versions fall back to exact string comparison.
//! - Predicates support `*`, exact, `=`, `>`, `>=`, `<`, `<=`, `~`, `^`, wildcard
//!   components (`1.x`, `1.2.*`), whitespace-separated AND terms, and OR arrays.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Errors produced when parsing a Fabric version or predicate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionError {
    /// The version string was empty.
    Empty,
    /// A version predicate string was invalid.
    InvalidPredicate { input: String, reason: String },
}

impl fmt::Display for VersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("version string must not be empty"),
            Self::InvalidPredicate { input, reason } => {
                write!(f, "invalid version predicate `{input}`: {reason}")
            }
        }
    }
}

impl std::error::Error for VersionError {}

/// Parsed Fabric version: either a flexible numeric semantic version or a raw string.
#[derive(Debug, Clone, Eq)]
pub struct FabricVersion {
    raw: String,
    parsed: VersionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum VersionKind {
    Semantic {
        /// Numeric core components (e.g. `[26, 4, 1]`).
        components: Vec<u64>,
        /// `None` = release, `Some("")` = bare trailing `-` (minimum pre-release),
        /// `Some(s)` = dot-separated pre-release identifiers.
        pre_release: Option<String>,
    },
    StringFallback(String),
}

impl FabricVersion {
    /// Parse a Fabric version string.
    ///
    /// Flexible numeric versions are parsed structurally; other non-empty strings
    /// become string-fallback versions matching Fabric Loader's `StringVersion`.
    pub fn parse(raw: &str) -> Result<Self, VersionError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(VersionError::Empty);
        }
        let parsed = parse_semantic_components(trimmed)
            .map(|(components, pre_release)| VersionKind::Semantic {
                components,
                pre_release,
            })
            .unwrap_or_else(|| VersionKind::StringFallback(trimmed.to_owned()));
        Ok(Self {
            raw: trimmed.to_owned(),
            parsed,
        })
    }

    /// Original trimmed version string (including any `+build` metadata).
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Returns `true` if this version parsed as a numeric semantic version.
    pub fn is_semantic(&self) -> bool {
        matches!(self.parsed, VersionKind::Semantic { .. })
    }

    /// Returns the semantic numeric components, if any.
    pub fn components(&self) -> Option<&[u64]> {
        match &self.parsed {
            VersionKind::Semantic { components, .. } => Some(components),
            VersionKind::StringFallback(_) => None,
        }
    }

    /// Returns the pre-release tag (`Some("")` for bare trailing `-`), if semantic.
    pub fn pre_release(&self) -> Option<&str> {
        match &self.parsed {
            VersionKind::Semantic { pre_release, .. } => pre_release.as_deref(),
            VersionKind::StringFallback(_) => None,
        }
    }

    /// Construct a semantic version from components and optional pre-release tag.
    fn semantic(components: Vec<u64>, pre_release: Option<String>) -> Self {
        let mut raw = components
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(".");
        if let Some(pre) = &pre_release {
            raw.push('-');
            raw.push_str(pre);
        }
        Self {
            raw,
            parsed: VersionKind::Semantic {
                components,
                pre_release,
            },
        }
    }

    /// Semantic equality / ordering, returning `None` when comparing semantic with
    /// non-semantic or two distinct non-semantic strings.
    pub fn semantic_cmp(&self, other: &Self) -> Option<Ordering> {
        match (&self.parsed, &other.parsed) {
            (
                VersionKind::Semantic {
                    components: ac,
                    pre_release: ap,
                },
                VersionKind::Semantic {
                    components: bc,
                    pre_release: bp,
                },
            ) => Some(compare_semantic(ac, ap.as_deref(), bc, bp.as_deref())),
            (VersionKind::StringFallback(a), VersionKind::StringFallback(b)) => Some(a.cmp(b)),
            _ => None,
        }
    }
}

impl fmt::Display for FabricVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl FromStr for FabricVersion {
    type Err = VersionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl PartialEq for FabricVersion {
    fn eq(&self, other: &Self) -> bool {
        match (&self.parsed, &other.parsed) {
            (
                VersionKind::Semantic {
                    components: ac,
                    pre_release: ap,
                },
                VersionKind::Semantic {
                    components: bc,
                    pre_release: bp,
                },
            ) => compare_semantic(ac, ap.as_deref(), bc, bp.as_deref()) == Ordering::Equal,
            (VersionKind::StringFallback(a), VersionKind::StringFallback(b)) => a == b,
            _ => false,
        }
    }
}

impl PartialOrd for FabricVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FabricVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        match (&self.parsed, &other.parsed) {
            (
                VersionKind::Semantic {
                    components: ac,
                    pre_release: ap,
                },
                VersionKind::Semantic {
                    components: bc,
                    pre_release: bp,
                },
            ) => compare_semantic(ac, ap.as_deref(), bc, bp.as_deref()),
            (VersionKind::StringFallback(a), VersionKind::StringFallback(b)) => a.cmp(b),
            // Semantic versions sort above string fallbacks for deterministic ordering.
            (VersionKind::Semantic { .. }, VersionKind::StringFallback(_)) => Ordering::Greater,
            (VersionKind::StringFallback(_), VersionKind::Semantic { .. }) => Ordering::Less,
        }
    }
}

fn parse_semantic_components(input: &str) -> Option<(Vec<u64>, Option<String>)> {
    if input.is_empty() {
        return None;
    }
    let without_build = input.split('+').next().unwrap_or(input);
    let (core, pre_release) = match without_build.split_once('-') {
        Some((c, p)) => (c, Some(p.to_owned())),
        None => (without_build, None),
    };
    if core.is_empty() {
        return None;
    }
    let mut components = Vec::new();
    for part in core.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let value = part.parse::<u64>().ok()?;
        components.push(value);
    }
    // Validate pre-release identifiers if non-empty (must not contain empty dot segments).
    if let Some(pre) = &pre_release
        && !pre.is_empty()
        && pre.split('.').any(|seg| {
            seg.is_empty()
                || !seg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
    {
        return None;
    }
    Some((components, pre_release))
}

fn compare_semantic(ac: &[u64], ap: Option<&str>, bc: &[u64], bp: Option<&str>) -> Ordering {
    let max_len = ac.len().max(bc.len());
    for i in 0..max_len {
        let av = ac.get(i).copied().unwrap_or(0);
        let bv = bc.get(i).copied().unwrap_or(0);
        match av.cmp(&bv) {
            Ordering::Equal => {}
            ord => return ord,
        }
    }
    compare_prerelease(ap, bp)
}

fn compare_prerelease(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(""), Some("")) => Ordering::Equal,
        // Bare trailing `-` is the minimum pre-release of its numeric core.
        (Some(""), Some(_)) => Ordering::Less,
        (Some(_), Some("")) => Ordering::Greater,
        (Some(ap), Some(bp)) => {
            let mut ai = ap.split('.');
            let mut bi = bp.split('.');
            loop {
                match (ai.next(), bi.next()) {
                    (None, None) => return Ordering::Equal,
                    (None, Some(_)) => return Ordering::Less,
                    (Some(_), None) => return Ordering::Greater,
                    (Some(asg), Some(bsg)) => {
                        let ord = compare_prerelease_id(asg, bsg);
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                }
            }
        }
    }
}

fn compare_prerelease_id(a: &str, b: &str) -> Ordering {
    let a_num = a.bytes().all(|c| c.is_ascii_digit());
    let b_num = b.bytes().all(|c| c.is_ascii_digit());
    match (a_num, b_num) {
        (true, true) => {
            let at = a.trim_start_matches('0');
            let bt = b.trim_start_matches('0');
            at.len().cmp(&bt.len()).then_with(|| at.cmp(bt))
        }
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a.cmp(b),
    }
}

/// A single Fabric version predicate string (which may contain whitespace-separated AND terms).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionPredicate {
    raw: String,
    terms: Vec<PredicateTerm>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PredicateTerm {
    Any,
    Eq(FabricVersion),
    Gt(FabricVersion),
    Ge(FabricVersion),
    Lt(FabricVersion),
    Le(FabricVersion),
    /// Inclusive lower bound and exclusive upper bound.
    Interval {
        min: FabricVersion,
        min_inclusive: bool,
        max: FabricVersion,
        max_inclusive: bool,
    },
}

impl VersionPredicate {
    /// Parse a single predicate string (e.g. `"*"`, `">=0.20.0"`, `"~26.4-"`, `"1.x"`,
    /// `">=1.19 <1.20"`).
    pub fn parse(raw: &str) -> Result<Self, VersionError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(VersionError::InvalidPredicate {
                input: raw.to_owned(),
                reason: "predicate must not be empty".to_owned(),
            });
        }
        let mut terms = Vec::new();
        for token in trimmed.split_ascii_whitespace() {
            terms.push(parse_term(token, raw)?);
        }
        Ok(Self {
            raw: trimmed.to_owned(),
            terms,
        })
    }

    /// Original trimmed predicate string.
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Check whether `version` satisfies all AND terms in this predicate.
    pub fn matches(&self, version: &FabricVersion) -> bool {
        self.terms.iter().all(|term| term.matches(version))
    }

    /// Convenience helper to parse `version` and match it against this predicate.
    pub fn matches_str(&self, version: &str) -> Result<bool, VersionError> {
        Ok(self.matches(&FabricVersion::parse(version)?))
    }
}

impl PredicateTerm {
    fn matches(&self, version: &FabricVersion) -> bool {
        match self {
            Self::Any => true,
            Self::Eq(target) => version.semantic_cmp(target) == Some(Ordering::Equal),
            Self::Gt(target) => {
                matches!(
                    (&version.parsed, &target.parsed),
                    (VersionKind::Semantic { .. }, VersionKind::Semantic { .. })
                ) && version.semantic_cmp(target) == Some(Ordering::Greater)
            }
            Self::Ge(target) => {
                matches!(
                    (&version.parsed, &target.parsed),
                    (VersionKind::Semantic { .. }, VersionKind::Semantic { .. })
                ) && matches!(
                    version.semantic_cmp(target),
                    Some(Ordering::Greater | Ordering::Equal)
                )
            }
            Self::Lt(target) => {
                matches!(
                    (&version.parsed, &target.parsed),
                    (VersionKind::Semantic { .. }, VersionKind::Semantic { .. })
                ) && version.semantic_cmp(target) == Some(Ordering::Less)
            }
            Self::Le(target) => {
                matches!(
                    (&version.parsed, &target.parsed),
                    (VersionKind::Semantic { .. }, VersionKind::Semantic { .. })
                ) && matches!(
                    version.semantic_cmp(target),
                    Some(Ordering::Less | Ordering::Equal)
                )
            }
            Self::Interval {
                min,
                min_inclusive,
                max,
                max_inclusive,
            } => {
                if !version.is_semantic() {
                    return false;
                }
                let lower_ok = match version.semantic_cmp(min) {
                    Some(Ordering::Greater) => true,
                    Some(Ordering::Equal) => *min_inclusive,
                    _ => false,
                };
                let upper_ok = match version.semantic_cmp(max) {
                    Some(Ordering::Less) => true,
                    Some(Ordering::Equal) => *max_inclusive,
                    _ => false,
                };
                lower_ok && upper_ok
            }
        }
    }
}

fn parse_term(token: &str, full: &str) -> Result<PredicateTerm, VersionError> {
    if matches!(token, "*" | "x" | "X") {
        return Ok(PredicateTerm::Any);
    }

    let (op, rest) = if let Some(r) = token.strip_prefix(">=") {
        (">=", r)
    } else if let Some(r) = token.strip_prefix("<=") {
        ("<=", r)
    } else if let Some(r) = token.strip_prefix('>') {
        (">", r)
    } else if let Some(r) = token.strip_prefix('<') {
        ("<", r)
    } else if let Some(r) = token.strip_prefix('=') {
        ("=", r)
    } else if let Some(r) = token.strip_prefix('~') {
        ("~", r)
    } else if let Some(r) = token.strip_prefix('^') {
        ("^", r)
    } else {
        ("", token)
    };

    if rest.is_empty() {
        return Err(VersionError::InvalidPredicate {
            input: full.to_owned(),
            reason: format!("missing version after operator `{op}`"),
        });
    }

    if let Some(term) = parse_wildcard_term(op, rest, full)? {
        return Ok(term);
    }

    let ver = FabricVersion::parse(rest).map_err(|_| VersionError::InvalidPredicate {
        input: full.to_owned(),
        reason: format!("invalid version `{rest}`"),
    })?;

    match op {
        "" | "=" => Ok(PredicateTerm::Eq(ver)),
        ">" => Ok(PredicateTerm::Gt(ver)),
        ">=" => Ok(PredicateTerm::Ge(ver)),
        "<" => Ok(PredicateTerm::Lt(ver)),
        "<=" => Ok(PredicateTerm::Le(ver)),
        "~" => tilde_interval(ver, full),
        "^" => caret_interval(ver, full),
        _ => unreachable!(),
    }
}

/// Fabric wildcard rules: `1.x`, `1.X`, `1.*`, `1.2.x`, etc.
fn parse_wildcard_term(
    op: &str,
    rest: &str,
    full: &str,
) -> Result<Option<PredicateTerm>, VersionError> {
    if !rest.contains(['x', 'X', '*']) {
        return Ok(None);
    }
    if !matches!(op, "" | "=") {
        return Err(VersionError::InvalidPredicate {
            input: full.to_owned(),
            reason: format!("wildcard `{rest}` cannot be combined with operator `{op}`"),
        });
    }
    if rest.contains(['+', '-']) {
        return Err(VersionError::InvalidPredicate {
            input: full.to_owned(),
            reason: format!("wildcard `{rest}` cannot have pre-release or build metadata"),
        });
    }
    let parts: Vec<&str> = rest.split('.').collect();
    let mut prefix = Vec::new();
    let mut saw_wild = false;
    for part in parts {
        if matches!(part, "x" | "X" | "*") {
            saw_wild = true;
        } else if saw_wild {
            return Err(VersionError::InvalidPredicate {
                input: full.to_owned(),
                reason: format!("numeric component `{part}` cannot follow wildcard in `{rest}`"),
            });
        } else if part.bytes().all(|b| b.is_ascii_digit()) && !part.is_empty() {
            let n = part
                .parse::<u64>()
                .map_err(|_| VersionError::InvalidPredicate {
                    input: full.to_owned(),
                    reason: format!("component overflow in `{rest}`"),
                })?;
            prefix.push(n);
        } else {
            return Ok(None);
        }
    }
    if !saw_wild {
        return Ok(None);
    }
    if prefix.is_empty() {
        return Ok(Some(PredicateTerm::Any));
    }
    let mut upper = prefix.clone();
    let last = upper.last_mut().expect("non-empty prefix");
    *last = last
        .checked_add(1)
        .ok_or_else(|| VersionError::InvalidPredicate {
            input: full.to_owned(),
            reason: format!("component overflow incrementing `{rest}`"),
        })?;
    let min = FabricVersion::semantic(prefix, None);
    let max = FabricVersion::semantic(upper, Some(String::new()));
    Ok(Some(PredicateTerm::Interval {
        min,
        min_inclusive: true,
        max,
        max_inclusive: false,
    }))
}

/// Fabric Loader `~` (SAME_TO_NEXT_MINOR):
/// - `~X` -> `>= X` and `< (X+1)-`
/// - `~X.Y`, `~X.Y.Z`, `~X.Y-` -> `>= v` and `< X.(Y+1)-`
fn tilde_interval(min: FabricVersion, full: &str) -> Result<PredicateTerm, VersionError> {
    let Some(comps) = min.components() else {
        return Err(VersionError::InvalidPredicate {
            input: full.to_owned(),
            reason: "tilde operator `~` requires a semantic version".to_owned(),
        });
    };
    let max_comps = if comps.len() >= 2 {
        let minor = comps[1]
            .checked_add(1)
            .ok_or_else(|| VersionError::InvalidPredicate {
                input: full.to_owned(),
                reason: "minor version overflow".to_owned(),
            })?;
        vec![comps[0], minor]
    } else {
        let major = comps[0]
            .checked_add(1)
            .ok_or_else(|| VersionError::InvalidPredicate {
                input: full.to_owned(),
                reason: "major version overflow".to_owned(),
            })?;
        vec![major]
    };
    let max = FabricVersion::semantic(max_comps, Some(String::new()));
    Ok(PredicateTerm::Interval {
        min,
        min_inclusive: true,
        max,
        max_inclusive: false,
    })
}

/// Fabric Loader `^` (SAME_TO_NEXT_MAJOR):
/// - `^X`, `^X.Y`, `^X.Y.Z` -> `>= v` and `< (X+1)-`
///
/// Note: Fabric Loader always bumps the first component (`major + 1`) even when `major == 0`,
/// unlike npm/Cargo caret ranges.
fn caret_interval(min: FabricVersion, full: &str) -> Result<PredicateTerm, VersionError> {
    let Some(comps) = min.components() else {
        return Err(VersionError::InvalidPredicate {
            input: full.to_owned(),
            reason: "caret operator `^` requires a semantic version".to_owned(),
        });
    };
    let major = comps[0]
        .checked_add(1)
        .ok_or_else(|| VersionError::InvalidPredicate {
            input: full.to_owned(),
            reason: "major version overflow".to_owned(),
        })?;
    let max = FabricVersion::semantic(vec![major], Some(String::new()));
    Ok(PredicateTerm::Interval {
        min,
        min_inclusive: true,
        max,
        max_inclusive: false,
    })
}

impl fmt::Display for VersionPredicate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl FromStr for VersionPredicate {
    type Err = VersionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// A Fabric dependency range: one or more predicates ORed together (corresponding to
/// either a JSON string or a JSON array of strings in `fabric.mod.json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRange {
    predicates: Vec<VersionPredicate>,
}

impl VersionRange {
    /// Parse a single predicate string as a one-element range.
    pub fn parse_one(raw: &str) -> Result<Self, VersionError> {
        Ok(Self {
            predicates: vec![VersionPredicate::parse(raw)?],
        })
    }

    /// Parse a list of predicate strings ORed together.
    pub fn parse_any<I, S>(items: I) -> Result<Self, VersionError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut predicates = Vec::new();
        for item in items {
            predicates.push(VersionPredicate::parse(item.as_ref())?);
        }
        if predicates.is_empty() {
            return Err(VersionError::InvalidPredicate {
                input: "[]".to_owned(),
                reason: "version range array must not be empty".to_owned(),
            });
        }
        Ok(Self { predicates })
    }

    /// Predicates ORed together by this range.
    pub fn predicates(&self) -> &[VersionPredicate] {
        &self.predicates
    }

    /// Returns `true` if `version` matches any predicate in this range.
    pub fn matches(&self, version: &FabricVersion) -> bool {
        self.predicates.iter().any(|p| p.matches(version))
    }

    /// Convenience helper to parse `version` and match it against this range.
    pub fn matches_str(&self, version: &str) -> Result<bool, VersionError> {
        Ok(self.matches(&FabricVersion::parse(version)?))
    }
}

impl fmt::Display for VersionRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.predicates.len() == 1 {
            return f.write_str(self.predicates[0].as_str());
        }
        let joined = self
            .predicates
            .iter()
            .map(VersionPredicate::as_str)
            .collect::<Vec<_>>()
            .join(" || ");
        f.write_str(&joined)
    }
}

impl Serialize for VersionRange {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.predicates.len() == 1 {
            serializer.serialize_str(self.predicates[0].as_str())
        } else {
            let strs: Vec<&str> = self
                .predicates
                .iter()
                .map(VersionPredicate::as_str)
                .collect();
            strs.serialize(serializer)
        }
    }
}

impl<'de> Deserialize<'de> for VersionRange {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum RawRange {
            One(String),
            Many(Vec<String>),
        }
        match RawRange::deserialize(deserializer)? {
            RawRange::One(s) => Self::parse_one(&s).map_err(serde::de::Error::custom),
            RawRange::Many(list) => Self::parse_any(list).map_err(serde::de::Error::custom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(pred: &str, ver: &str) -> bool {
        VersionPredicate::parse(pred)
            .unwrap_or_else(|e| panic!("failed to parse predicate `{pred}`: {e}"))
            .matches_str(ver)
            .unwrap_or_else(|e| panic!("failed to parse version `{ver}`: {e}"))
    }

    #[test]
    fn fabric_api_real_predicates() {
        assert!(ok(">=0.20.0", "0.20.1"));
        assert!(ok(">=0.20.0", "0.20.0"));
        assert!(!ok(">=0.20.0", "0.19.9"));

        assert!(ok(">=25", "25"));
        assert!(ok(">=25", "25.0.5"));
        assert!(!ok(">=25", "21"));
        assert!(!ok(">=25", "25-beta.1"));

        // ~26.4- covers pre-releases, release, and patches of 26.4, stopping before 26.5-.
        assert!(ok("~26.4-", "26.4-alpha.1"));
        assert!(ok("~26.4-", "26.4-rc.1"));
        assert!(ok("~26.4-", "26.4"));
        assert!(ok("~26.4-", "26.4.1"));
        assert!(ok("~26.4-", "26.4.99"));
        assert!(!ok("~26.4-", "26.3.9"));
        assert!(!ok("~26.4-", "26.5-alpha.1"));
        assert!(!ok("~26.4-", "26.5"));

        // Additional predicates observed in Fabric API 0.170.1+26.4.1 nested modules.
        assert!(ok(">1.19-alpha.22.11.a", "26.4.1"));
        assert!(ok(">=1.15-alpha.19.37.a", "26.4.1"));
        assert!(ok(">=1.16-rc.3", "26.4.1"));
        assert!(ok(">=1.16.2", "26.4.1"));
        assert!(ok(">=1.19.2", "26.4.1"));
        assert!(ok(">=1.20.5-beta.1", "26.4.1"));
        assert!(ok(">=26.1-rc.2", "26.4.1"));
    }

    #[test]
    fn exact_comparison_and_build_metadata() {
        assert!(ok("=1.2.3", "1.2.3"));
        assert!(ok("=1.2.3", "1.2.3+build.42"));
        assert!(ok("1.2", "1.2.0"));
        assert!(!ok("=1.2.3", "1.2.4"));
        assert!(ok("*", "0.0.1-alpha"));
        assert!(ok("*", "custom-string-version"));
        assert!(ok("=custom-string-version", "custom-string-version"));
        assert!(!ok(">=1.0", "custom-string-version"));
    }

    #[test]
    fn caret_tilde_and_wildcards() {
        assert!(ok("^1.2", "1.2.0"));
        assert!(ok("^1.2", "1.9.9"));
        assert!(!ok("^1.2", "1.1.9"));
        assert!(!ok("^1.2", "2.0.0-alpha.1"));
        assert!(!ok("^1.2", "2.0.0"));
        // Fabric Loader's `^` bumps major even when major == 0.
        assert!(ok("^0.2.3", "0.3.0"));
        assert!(!ok("^0.2.3", "1.0.0-alpha.1"));

        assert!(ok("~1.2.3", "1.2.3"));
        assert!(ok("~1.2.3", "1.2.9"));
        assert!(!ok("~1.2.3", "1.2.2"));
        assert!(!ok("~1.2.3", "1.3.0-alpha.1"));
        assert!(!ok("~1.2.3", "1.3.0"));

        assert!(ok("1.x", "1.0.0"));
        assert!(ok("1.x", "1.7.3"));
        assert!(!ok("1.x", "0.9.9"));
        assert!(!ok("1.x", "2.0.0-rc.1"));
        assert!(ok("1.2.*", "1.2.0"));
        assert!(ok("1.2.X", "1.2.42"));
        assert!(!ok("1.2.*", "1.3.0"));
    }

    #[test]
    fn prerelease_ordering_and_and_or_ranges() {
        let a = FabricVersion::parse("1.19-alpha.2").unwrap();
        let b = FabricVersion::parse("1.19-alpha.10").unwrap();
        let c = FabricVersion::parse("1.19-rc.1").unwrap();
        let d = FabricVersion::parse("1.19").unwrap();
        let bare = FabricVersion::parse("1.19-").unwrap();
        assert!(bare < a);
        assert!(a < b);
        assert!(b < c);
        assert!(c < d);

        assert!(ok(">=1.19 <1.20", "1.19.4"));
        assert!(!ok(">=1.19 <1.20", "1.20.0"));

        let or_range = VersionRange::parse_any([">=1.19 <1.20", "~26.4-"]).unwrap();
        assert!(or_range.matches_str("1.19.4").unwrap());
        assert!(or_range.matches_str("26.4.1").unwrap());
        assert!(!or_range.matches_str("1.21.0").unwrap());
    }

    #[test]
    fn invalid_predicates_rejected() {
        assert!(VersionPredicate::parse("").is_err());
        assert!(VersionPredicate::parse(">=").is_err());
        assert!(VersionPredicate::parse(">=1.x").is_err());
        assert!(VersionPredicate::parse("1.x.2").is_err());
        assert!(VersionPredicate::parse("~custom").is_err());
        assert!(VersionRange::parse_any::<[&str; 0], &str>([]).is_err());
    }
}
