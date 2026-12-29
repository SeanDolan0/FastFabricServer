//! Pinned Fabric Loader runtime manifest (no intermediary JAR).

use std::collections::HashSet;
use std::fmt;

/// Target Minecraft version for this runtime manifest.
pub const MINECRAFT_VERSION: &str = "26.4.1";

/// Pinned Fabric Loader version matching the verified server launch metadata.
pub const FABRIC_LOADER_VERSION: &str = "0.20.1";

/// Minimum Java feature version required by Fabric Loader 0.20.1 / MC 26.4.1.
pub const REQUIRED_JAVA_VERSION: u32 = 25;

/// Sidecar IPC entrypoint class contained in `launcher.jar`.
pub const MAIN_CLASS: &str = "org.fastfabric.bridge.launcher.LoaderMain";

/// JVM flags required by the Fabric Loader 0.20.1 server metadata.
pub const LOADER_JVM_FLAGS: &[&str] =
    &["-XX:+UnlockDiagnosticVMOptions", "-XX:-UseBASE64Intrinsics"];

/// A single pinned runtime JAR required on the launcher classpath.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeJar {
    /// Maven coordinate in `group:artifact:version` format.
    pub maven: &'static str,
    /// Filename stored in the runtime cache directory.
    pub filename: &'static str,
    /// Expected lowercase 64-character SHA-256 hex digest.
    pub sha256: &'static str,
    /// Expected exact file size in bytes.
    pub size: u64,
}

impl RuntimeJar {
    /// Convert the Maven coordinate to its relative repository JAR path.
    pub fn maven_path(&self) -> Result<String, ManifestError> {
        let mut parts = self.maven.split(':');
        let (Some(group), Some(artifact), Some(version), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(ManifestError::InvalidCoordinate {
                maven: self.maven.to_owned(),
            });
        };
        if group.is_empty() || artifact.is_empty() || version.is_empty() {
            return Err(ManifestError::InvalidCoordinate {
                maven: self.maven.to_owned(),
            });
        }
        let group_path = group.replace('.', "/");
        Ok(format!(
            "{group_path}/{artifact}/{version}/{artifact}-{version}.jar"
        ))
    }
}

/// Complete pinned Fabric Loader runtime manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeManifest {
    pub mc_version: &'static str,
    pub loader_version: &'static str,
    pub java_version: u32,
    pub jvm_flags: &'static [&'static str],
    pub jars: &'static [RuntimeJar],
}

/// Validation errors returned for a malformed runtime manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    EmptyJarList,
    IntermediaryForbidden { entry: String },
    DuplicateFilename { filename: String },
    DuplicateCoordinate { maven: String },
    InvalidCoordinate { maven: String },
    InvalidFilename { filename: String },
    InvalidSha256 { filename: String, sha256: String },
    ZeroSize { filename: String },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyJarList => f.write_str("runtime manifest contains no JARs"),
            Self::IntermediaryForbidden { entry } => {
                write!(
                    f,
                    "intermediary JAR is forbidden in official-namespace manifest: {entry}"
                )
            }
            Self::DuplicateFilename { filename } => {
                write!(f, "duplicate runtime JAR filename: {filename}")
            }
            Self::DuplicateCoordinate { maven } => {
                write!(f, "duplicate runtime JAR coordinate: {maven}")
            }
            Self::InvalidCoordinate { maven } => {
                write!(f, "invalid Maven coordinate: {maven}")
            }
            Self::InvalidFilename { filename } => {
                write!(f, "invalid runtime JAR filename: {filename}")
            }
            Self::InvalidSha256 { filename, sha256 } => {
                write!(f, "invalid SHA-256 pin for {filename}: {sha256}")
            }
            Self::ZeroSize { filename } => {
                write!(f, "runtime JAR size must be non-zero for {filename}")
            }
        }
    }
}

impl std::error::Error for ManifestError {}

impl RuntimeManifest {
    /// Validate manifest invariants: non-empty, zero intermediary JARs, unique valid coordinates
    /// and filenames, lowercase 64-hex SHA-256 pins, and non-zero sizes.
    pub fn validate(&self) -> Result<(), ManifestError> {
        if self.jars.is_empty() {
            return Err(ManifestError::EmptyJarList);
        }
        let mut filenames = HashSet::with_capacity(self.jars.len());
        let mut coords = HashSet::with_capacity(self.jars.len());
        for jar in self.jars {
            if jar.maven.to_ascii_lowercase().contains("intermediary")
                || jar.filename.to_ascii_lowercase().contains("intermediary")
            {
                return Err(ManifestError::IntermediaryForbidden {
                    entry: jar.filename.to_owned(),
                });
            }
            if jar.filename.is_empty()
                || !jar.filename.ends_with(".jar")
                || jar.filename.contains('/')
                || jar.filename.contains('\\')
                || jar.filename.contains("..")
            {
                return Err(ManifestError::InvalidFilename {
                    filename: jar.filename.to_owned(),
                });
            }
            let _ = jar.maven_path()?;
            if !is_valid_sha256_hex(jar.sha256) {
                return Err(ManifestError::InvalidSha256 {
                    filename: jar.filename.to_owned(),
                    sha256: jar.sha256.to_owned(),
                });
            }
            if jar.size == 0 {
                return Err(ManifestError::ZeroSize {
                    filename: jar.filename.to_owned(),
                });
            }
            if !filenames.insert(jar.filename) {
                return Err(ManifestError::DuplicateFilename {
                    filename: jar.filename.to_owned(),
                });
            }
            if !coords.insert(jar.maven) {
                return Err(ManifestError::DuplicateCoordinate {
                    maven: jar.maven.to_owned(),
                });
            }
        }
        Ok(())
    }
}

fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The 7 pinned runtime JARs for Fabric Loader `0.20.1` on Minecraft `26.4.1` (no intermediary).
pub const RUNTIME_JARS: &[RuntimeJar] = &[
    RuntimeJar {
        maven: "org.ow2.asm:asm:9.10.1",
        filename: "asm-9.10.1.jar",
        sha256: "ed825d10ab1399c8c0cb669e688cf0c8c82629b4c8399b58352b68e92ca10fcb",
        size: 126_151,
    },
    RuntimeJar {
        maven: "org.ow2.asm:asm-analysis:9.10.1",
        filename: "asm-analysis-9.10.1.jar",
        sha256: "dede75a21306b65974ecd8f87114ff6970f09fb794157a4ca09ab25c888c2bfc",
        size: 35_140,
    },
    RuntimeJar {
        maven: "org.ow2.asm:asm-commons:9.10.1",
        filename: "asm-commons-9.10.1.jar",
        sha256: "6d0abefb7cbf972ea16edb37ec14835372505063a45f976ab7ea889ed9497895",
        size: 74_840,
    },
    RuntimeJar {
        maven: "org.ow2.asm:asm-tree:9.10.1",
        filename: "asm-tree-9.10.1.jar",
        sha256: "3dfb0d5b6a106cd40b5b250e39935fbf2f927f4477546a5369a3ac609cf0506b",
        size: 51_958,
    },
    RuntimeJar {
        maven: "org.ow2.asm:asm-util:9.10.1",
        filename: "asm-util-9.10.1.jar",
        sha256: "1bb99d091fba2597dc6d51193e9bbcf0d8447e7ed96bd8f0198b18152f09655c",
        size: 95_628,
    },
    RuntimeJar {
        maven: "net.fabricmc:sponge-mixin:0.17.5+mixin.0.8.7",
        filename: "sponge-mixin-0.17.5+mixin.0.8.7.jar",
        sha256: "03f0065023bfc3045d71bfb99872451d9ad5a0800a5a0dac34ab8c7d5c134f5d",
        size: 1_551_593,
    },
    RuntimeJar {
        maven: "net.fabricmc:fabric-loader:0.20.1",
        filename: "fabric-loader-0.20.1.jar",
        sha256: "d0c5a082e07410aaff9de7ab196aa6b4236002870f9ba3ad5c1260fcce5110ad",
        size: 1_988_880,
    },
];

/// Default pinned runtime manifest for Fabric Loader `0.20.1` + Minecraft `26.4.1`.
pub const DEFAULT_MANIFEST: RuntimeManifest = RuntimeManifest {
    mc_version: MINECRAFT_VERSION,
    loader_version: FABRIC_LOADER_VERSION,
    java_version: REQUIRED_JAVA_VERSION,
    jvm_flags: LOADER_JVM_FLAGS,
    jars: RUNTIME_JARS,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_manifest_is_valid_seven_jars_no_intermediary() {
        DEFAULT_MANIFEST.validate().expect("default manifest valid");
        assert_eq!(DEFAULT_MANIFEST.jars.len(), 7);
        assert_eq!(DEFAULT_MANIFEST.mc_version, "26.4.1");
        assert_eq!(DEFAULT_MANIFEST.loader_version, "0.20.1");
        assert_eq!(DEFAULT_MANIFEST.java_version, 25);
        for jar in DEFAULT_MANIFEST.jars {
            assert!(!jar.maven.to_ascii_lowercase().contains("intermediary"));
            assert!(!jar.filename.to_ascii_lowercase().contains("intermediary"));
            assert_eq!(jar.sha256.len(), 64);
        }
    }

    #[test]
    fn maven_path_conversion() {
        let asm = &RUNTIME_JARS[0];
        assert_eq!(
            asm.maven_path().unwrap(),
            "org/ow2/asm/asm/9.10.1/asm-9.10.1.jar"
        );
        let mixin = &RUNTIME_JARS[5];
        assert_eq!(
            mixin.maven_path().unwrap(),
            "net/fabricmc/sponge-mixin/0.17.5+mixin.0.8.7/sponge-mixin-0.17.5+mixin.0.8.7.jar"
        );
    }

    #[test]
    fn rejects_intermediary_jar() {
        let bad_jars = &[RuntimeJar {
            maven: "net.fabricmc:intermediary:26.4.1",
            filename: "intermediary-26.4.1.jar",
            sha256: "0000000000000000000000000000000000000000000000000000000000000000",
            size: 123,
        }];
        let manifest = RuntimeManifest {
            jars: bad_jars,
            ..DEFAULT_MANIFEST
        };
        assert!(matches!(
            manifest.validate(),
            Err(ManifestError::IntermediaryForbidden { .. })
        ));
    }

    #[test]
    fn rejects_bad_sha256_and_duplicates() {
        let bad_hash = &[RuntimeJar {
            maven: "org.example:lib:1.0",
            filename: "lib-1.0.jar",
            sha256: "ABCDEF",
            size: 10,
        }];
        let manifest = RuntimeManifest {
            jars: bad_hash,
            ..DEFAULT_MANIFEST
        };
        assert!(matches!(
            manifest.validate(),
            Err(ManifestError::InvalidSha256 { .. })
        ));

        let dup = &[
            RuntimeJar {
                maven: "org.example:a:1.0",
                filename: "dup.jar",
                sha256: "0000000000000000000000000000000000000000000000000000000000000000",
                size: 10,
            },
            RuntimeJar {
                maven: "org.example:b:1.0",
                filename: "dup.jar",
                sha256: "1111111111111111111111111111111111111111111111111111111111111111",
                size: 10,
            },
        ];
        let manifest = RuntimeManifest {
            jars: dup,
            ..DEFAULT_MANIFEST
        };
        assert!(matches!(
            manifest.validate(),
            Err(ManifestError::DuplicateFilename { .. })
        ));
    }
}
