//! SHA-256 verified atomic runtime JAR cache (`.part` -> verify -> rename).
//!
//! No external download host is hardcoded in this module: callers supply either a local seed
//! directory (`runtime_override_dir`) or a configurable Maven repository base URL
//! (`download_base_url`).

use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::manifest::{ManifestError, RuntimeJar, RuntimeManifest};

/// Relative cache directory inside `mods/` where verified runtime JARs live.
pub const RUNTIME_CACHE_REL: &str = ".cache/fabric/runtime";

const COPY_BUF_LEN: usize = 64 * 1024;
const DEFAULT_HTTP_TIMEOUT: Duration = Duration::from_secs(30);

/// Return the default runtime cache path for a given `mods/` directory.
pub fn runtime_cache_dir(mods_dir: &Path) -> PathBuf {
    mods_dir.join(RUNTIME_CACHE_REL)
}

/// Configuration for verifying and populating the Fabric runtime cache.
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Destination directory storing verified runtime JARs (typically `mods/.cache/fabric/runtime`).
    pub cache_dir: PathBuf,
    /// Optional local seed directory for offline / airgapped / test setups.
    pub runtime_override_dir: Option<PathBuf>,
    /// Optional Maven base URL (e.g. from config/env) used when a JAR is absent locally.
    /// Production callers must use `https://`.
    pub download_base_url: Option<String>,
    /// Allow plaintext `http://` **only** for loopback addresses (`127.0.0.1`, `localhost`,
    /// `[::1]`) in local tests. Defaults to `false`.
    pub allow_insecure_http: bool,
    /// HTTP timeout for downloading runtime JARs.
    pub timeout: Duration,
}

impl CacheConfig {
    /// Create a default cache configuration storing JARs under `mods_dir/.cache/fabric/runtime`.
    pub fn for_mods_dir(mods_dir: &Path) -> Self {
        Self {
            cache_dir: runtime_cache_dir(mods_dir),
            runtime_override_dir: None,
            download_base_url: None,
            allow_insecure_http: false,
            timeout: DEFAULT_HTTP_TIMEOUT,
        }
    }
}

/// Errors returned by runtime cache verification or population.
#[derive(Debug)]
pub enum CacheError {
    Manifest(ManifestError),
    Io {
        path: PathBuf,
        source: io::Error,
    },
    MissingSeedJar {
        path: PathBuf,
    },
    HashMismatch {
        filename: String,
        expected: String,
        actual: String,
    },
    SizeMismatch {
        filename: String,
        expected: u64,
        actual: u64,
    },
    SizeLimitExceeded {
        filename: String,
        limit: u64,
    },
    DownloadDisabled {
        filename: String,
    },
    InsecureDownloadUrl {
        url: String,
    },
    Http {
        url: String,
        message: String,
    },
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest(e) => write!(f, "invalid runtime manifest: {e}"),
            Self::Io { path, source } => write!(f, "I/O error at `{}`: {source}", path.display()),
            Self::MissingSeedJar { path } => {
                write!(f, "missing seed runtime JAR: `{}`", path.display())
            }
            Self::HashMismatch {
                filename,
                expected,
                actual,
            } => write!(
                f,
                "SHA-256 mismatch for {filename}: expected {expected}, got {actual}"
            ),
            Self::SizeMismatch {
                filename,
                expected,
                actual,
            } => write!(
                f,
                "size mismatch for {filename}: expected {expected} bytes, got {actual} bytes"
            ),
            Self::SizeLimitExceeded { filename, limit } => {
                write!(
                    f,
                    "{filename} exceeded expected size limit of {limit} bytes"
                )
            }
            Self::DownloadDisabled { filename } => write!(
                f,
                "runtime JAR {filename} is missing and neither runtime_override_dir nor download_base_url is configured"
            ),
            Self::InsecureDownloadUrl { url } => write!(
                f,
                "download URL must use https:// (plaintext http:// is permitted only for loopback hosts with allow_insecure_http=true): {url}"
            ),
            Self::Http { url, message } => write!(f, "HTTP download failed for {url}: {message}"),
        }
    }
}

impl std::error::Error for CacheError {}

impl From<ManifestError> for CacheError {
    fn from(value: ManifestError) -> Self {
        Self::Manifest(value)
    }
}

/// Compute lowercase hex SHA-256 digest and byte length of a file on disk.
pub fn sha256_file(path: &Path) -> io::Result<(String, u64)> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; COPY_BUF_LEN];
    let mut total = 0u64;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((hex_lower(&hasher.finalize()), total))
}

/// Ensure every JAR in `manifest` exists in `config.cache_dir` and matches its pinned size and
/// SHA-256 digest.
///
/// Missing or corrupted cache entries are staged into a `.part` file, verified against size and
/// SHA-256, and atomically renamed into place. On any failure, the `.part` file is removed.
pub fn ensure_runtime(
    manifest: &RuntimeManifest,
    config: &CacheConfig,
) -> Result<Vec<PathBuf>, CacheError> {
    manifest.validate()?;
    fs::create_dir_all(&config.cache_dir).map_err(|source| CacheError::Io {
        path: config.cache_dir.clone(),
        source,
    })?;

    let mut resolved = Vec::with_capacity(manifest.jars.len());
    let mut agent: Option<ureq::Agent> = None;

    for jar in manifest.jars {
        let dest = config.cache_dir.join(jar.filename);
        if dest.is_file() && file_matches_pin(&dest, jar) {
            resolved.push(dest);
            continue;
        }

        let part = config.cache_dir.join(format!("{}.part", jar.filename));
        let stage_result = if let Some(seed_dir) = &config.runtime_override_dir {
            let src = seed_dir.join(jar.filename);
            if !src.is_file() {
                return Err(CacheError::MissingSeedJar { path: src });
            }
            let file = File::open(&src).map_err(|source| CacheError::Io {
                path: src.clone(),
                source,
            })?;
            stream_verify_to_part(file, &part, jar)
        } else if let Some(base_url) = &config.download_base_url {
            validate_download_base_url(base_url, config.allow_insecure_http)?;
            let maven_path = jar.maven_path()?;
            let url = format!("{}/{maven_path}", base_url.trim_end_matches('/'));
            let http = agent
                .get_or_insert_with(|| ureq::AgentBuilder::new().timeout(config.timeout).build());
            let resp = http.get(&url).call().map_err(|e| CacheError::Http {
                url: url.clone(),
                message: e.to_string(),
            })?;
            let reader = resp.into_reader();
            stream_verify_to_part(reader, &part, jar)
        } else {
            return Err(CacheError::DownloadDisabled {
                filename: jar.filename.to_owned(),
            });
        };

        if let Err(err) = stage_result {
            let _ = fs::remove_file(&part);
            return Err(err);
        }

        fs::rename(&part, &dest).map_err(|source| {
            let _ = fs::remove_file(&part);
            CacheError::Io {
                path: dest.clone(),
                source,
            }
        })?;
        resolved.push(dest);
    }

    Ok(resolved)
}

fn validate_download_base_url(url: &str, allow_insecure_http: bool) -> Result<(), CacheError> {
    let trimmed = url.trim();
    if trimmed
        .as_bytes()
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case(b"https://"))
    {
        return Ok(());
    }
    if allow_insecure_http
        && trimmed
            .as_bytes()
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case(b"http://"))
        && is_loopback_authority(&trimmed[7..])
    {
        return Ok(());
    }
    Err(CacheError::InsecureDownloadUrl {
        url: trimmed.to_owned(),
    })
}

fn is_loopback_authority(rest: &str) -> bool {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);
    let host = if let Some(bracketed) = host_port.strip_prefix('[') {
        bracketed.split_once(']').map_or("", |(h, _)| h)
    } else {
        host_port.split_once(':').map_or(host_port, |(h, _)| h)
    };
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

fn file_matches_pin(path: &Path, jar: &RuntimeJar) -> bool {
    match sha256_file(path) {
        Ok((digest, size)) => size == jar.size && digest == jar.sha256,
        Err(_) => false,
    }
}

fn stream_verify_to_part<R: Read>(
    mut reader: R,
    part_path: &Path,
    jar: &RuntimeJar,
) -> Result<(), CacheError> {
    let mut out = File::create(part_path).map_err(|source| CacheError::Io {
        path: part_path.to_path_buf(),
        source,
    })?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; COPY_BUF_LEN];
    let mut written = 0u64;

    loop {
        let n = reader.read(&mut buf).map_err(|source| CacheError::Io {
            path: part_path.to_path_buf(),
            source,
        })?;
        if n == 0 {
            break;
        }
        written = written.saturating_add(n as u64);
        if written > jar.size {
            return Err(CacheError::SizeLimitExceeded {
                filename: jar.filename.to_owned(),
                limit: jar.size,
            });
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|source| CacheError::Io {
            path: part_path.to_path_buf(),
            source,
        })?;
    }

    out.flush().map_err(|source| CacheError::Io {
        path: part_path.to_path_buf(),
        source,
    })?;
    out.sync_all().map_err(|source| CacheError::Io {
        path: part_path.to_path_buf(),
        source,
    })?;
    drop(out);

    if written != jar.size {
        return Err(CacheError::SizeMismatch {
            filename: jar.filename.to_owned(),
            expected: jar.size,
            actual: written,
        });
    }
    let actual = hex_lower(&hasher.finalize());
    if actual != jar.sha256 {
        return Err(CacheError::HashMismatch {
            filename: jar.filename.to_owned(),
            expected: jar.sha256.to_owned(),
            actual,
        });
    }
    Ok(())
}

fn hex_lower(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::DEFAULT_MANIFEST;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ffs-fabric-cache-{label}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sha256_bytes(data: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(data);
        hex_lower(&h.finalize())
    }

    #[test]
    fn seeds_from_override_dir_and_verifies() {
        let root = temp_dir("seed-ok");
        let seed = root.join("seed");
        let cache = root.join("cache");
        fs::create_dir_all(&seed).unwrap();

        let payload = b"fake-runtime-jar-bytes";
        fs::write(seed.join("sample-1.0.jar"), payload).unwrap();
        let digest = sha256_bytes(payload);
        let digest_leak: &'static str = Box::leak(digest.into_boxed_str());
        let jars: &'static [RuntimeJar] = Box::leak(Box::new([RuntimeJar {
            maven: "org.example:sample:1.0",
            filename: "sample-1.0.jar",
            sha256: digest_leak,
            size: payload.len() as u64,
        }]));
        let manifest = RuntimeManifest {
            jars,
            ..DEFAULT_MANIFEST
        };

        let cfg = CacheConfig {
            cache_dir: cache.clone(),
            runtime_override_dir: Some(seed),
            download_base_url: None,
            allow_insecure_http: false,
            timeout: Duration::from_secs(5),
        };
        let out = ensure_runtime(&manifest, &cfg).expect("seed should succeed");
        assert_eq!(out, vec![cache.join("sample-1.0.jar")]);
        assert_eq!(fs::read(&out[0]).unwrap(), payload);
        assert!(!cache.join("sample-1.0.jar.part").exists());

        // Second call succeeds even with override removed (uses verified cache).
        let cfg2 = CacheConfig {
            cache_dir: cache,
            runtime_override_dir: None,
            download_base_url: None,
            allow_insecure_http: false,
            timeout: Duration::from_secs(5),
        };
        let out2 = ensure_runtime(&manifest, &cfg2).expect("cached file should be reused");
        assert_eq!(out2, out);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_hash_mismatch_and_cleans_part_file() {
        let root = temp_dir("bad-hash");
        let seed = root.join("seed");
        let cache = root.join("cache");
        fs::create_dir_all(&seed).unwrap();

        let bad_payload = b"corrupt-jar-bytes";
        let good_payload = b"correct-jar-bytes";
        assert_eq!(bad_payload.len(), good_payload.len());
        fs::write(seed.join("sample-1.0.jar"), bad_payload).unwrap();

        let digest_leak: &'static str = Box::leak(sha256_bytes(good_payload).into_boxed_str());
        let jars: &'static [RuntimeJar] = Box::leak(Box::new([RuntimeJar {
            maven: "org.example:sample:1.0",
            filename: "sample-1.0.jar",
            sha256: digest_leak,
            size: good_payload.len() as u64,
        }]));
        let manifest = RuntimeManifest {
            jars,
            ..DEFAULT_MANIFEST
        };

        let cfg = CacheConfig {
            cache_dir: cache.clone(),
            runtime_override_dir: Some(seed),
            download_base_url: None,
            allow_insecure_http: false,
            timeout: Duration::from_secs(5),
        };
        let err = ensure_runtime(&manifest, &cfg).expect_err("hash mismatch must fail");
        assert!(matches!(err, CacheError::HashMismatch { .. }), "got {err}");
        assert!(!cache.join("sample-1.0.jar").exists());
        assert!(!cache.join("sample-1.0.jar.part").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn overwrites_corrupted_cached_file_atomically() {
        let root = temp_dir("overwrite");
        let seed = root.join("seed");
        let cache = root.join("cache");
        fs::create_dir_all(&seed).unwrap();
        fs::create_dir_all(&cache).unwrap();

        let payload = b"authentic-runtime-bytes";
        fs::write(seed.join("sample-1.0.jar"), payload).unwrap();
        fs::write(cache.join("sample-1.0.jar"), b"stale-bad").unwrap();

        let digest_leak: &'static str = Box::leak(sha256_bytes(payload).into_boxed_str());
        let jars: &'static [RuntimeJar] = Box::leak(Box::new([RuntimeJar {
            maven: "org.example:sample:1.0",
            filename: "sample-1.0.jar",
            sha256: digest_leak,
            size: payload.len() as u64,
        }]));
        let manifest = RuntimeManifest {
            jars,
            ..DEFAULT_MANIFEST
        };

        let cfg = CacheConfig {
            cache_dir: cache.clone(),
            runtime_override_dir: Some(seed),
            download_base_url: None,
            allow_insecure_http: false,
            timeout: Duration::from_secs(5),
        };
        let out = ensure_runtime(&manifest, &cfg).expect("atomic overwrite should repair cache");
        assert_eq!(fs::read(&out[0]).unwrap(), payload);
        assert!(!cache.join("sample-1.0.jar.part").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_oversized_seed_and_cleans_part() {
        let root = temp_dir("oversized");
        let seed = root.join("seed");
        let cache = root.join("cache");
        fs::create_dir_all(&seed).unwrap();

        let good_payload = b"short";
        fs::write(seed.join("sample-1.0.jar"), b"much-longer-than-expected").unwrap();

        let digest_leak: &'static str = Box::leak(sha256_bytes(good_payload).into_boxed_str());
        let jars: &'static [RuntimeJar] = Box::leak(Box::new([RuntimeJar {
            maven: "org.example:sample:1.0",
            filename: "sample-1.0.jar",
            sha256: digest_leak,
            size: good_payload.len() as u64,
        }]));
        let manifest = RuntimeManifest {
            jars,
            ..DEFAULT_MANIFEST
        };

        let cfg = CacheConfig {
            cache_dir: cache.clone(),
            runtime_override_dir: Some(seed),
            download_base_url: None,
            allow_insecure_http: false,
            timeout: Duration::from_secs(5),
        };
        let err = ensure_runtime(&manifest, &cfg).expect_err("oversized file must fail");
        assert!(
            matches!(err, CacheError::SizeLimitExceeded { .. }),
            "got {err}"
        );
        assert!(!cache.join("sample-1.0.jar").exists());
        assert!(!cache.join("sample-1.0.jar.part").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn enforces_https_and_allows_loopback_http_only_with_flag() {
        assert!(validate_download_base_url("https://repo.example.invalid/maven", false).is_ok());
        assert!(matches!(
            validate_download_base_url("http://repo.example.invalid/maven", false),
            Err(CacheError::InsecureDownloadUrl { .. })
        ));
        assert!(matches!(
            validate_download_base_url("http://repo.example.invalid/maven", true),
            Err(CacheError::InsecureDownloadUrl { .. })
        ));
        assert!(matches!(
            validate_download_base_url("http://127.0.0.1:8080/maven", false),
            Err(CacheError::InsecureDownloadUrl { .. })
        ));
        assert!(validate_download_base_url("http://127.0.0.1:8080/maven", true).is_ok());
        assert!(validate_download_base_url("http://localhost:9000/maven", true).is_ok());
        assert!(validate_download_base_url("http://[::1]:9000/maven", true).is_ok());
        assert!(matches!(
            validate_download_base_url("file:///tmp/maven", true),
            Err(CacheError::InsecureDownloadUrl { .. })
        ));

        // Verify a real loopback HTTP download + SHA-256 check when allow_insecure_http=true.
        use std::net::TcpListener;
        let payload = b"loopback-http-runtime-bytes";
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut req_buf = [0u8; 512];
            let _ = stream.read(&mut req_buf);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                payload.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
            stream.write_all(payload).unwrap();
        });

        let root = temp_dir("loopback-http");
        let cache = root.join("cache");
        let digest_leak: &'static str = Box::leak(sha256_bytes(payload).into_boxed_str());
        let jars: &'static [RuntimeJar] = Box::leak(Box::new([RuntimeJar {
            maven: "org.example:httpjar:1.0",
            filename: "httpjar-1.0.jar",
            sha256: digest_leak,
            size: payload.len() as u64,
        }]));
        let manifest = RuntimeManifest {
            jars,
            ..DEFAULT_MANIFEST
        };
        let cfg = CacheConfig {
            cache_dir: cache.clone(),
            runtime_override_dir: None,
            download_base_url: Some(format!("http://{addr}")),
            allow_insecure_http: true,
            timeout: Duration::from_secs(5),
        };
        let out = ensure_runtime(&manifest, &cfg).expect("loopback http download should succeed");
        server.join().unwrap();
        assert_eq!(fs::read(&out[0]).unwrap(), payload);
        let _ = fs::remove_dir_all(&root);
    }
}
