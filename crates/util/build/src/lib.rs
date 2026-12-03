#![cfg_attr(not(test), warn(unused_crate_dependencies))]

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

/// Returns path to the closest workspace that contains `Cargo.lock` from `CARGO_MANIFEST_DIR`,
/// returns `None` if not found.
pub fn workspace() -> Option<PathBuf> {
    let mut dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .canonicalize()
        .ok()?;
    loop {
        if dir.join("Cargo.lock").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Resolves the version of `dep_name` as a direct dependency of `crate_name` in `cargo_lock`. It
/// only reads the file, so it needs no network and no `cargo` call.
///
/// Panics if `crate_name` is not in `cargo_lock`, if `dep_name` is not a direct dependency of
/// `crate_name`, or if more than one direct dependency named `dep_name` exists.
pub fn detect_dep_version(cargo_lock: &Path, crate_name: &str, dep_name: &str) -> String {
    let cargo_lock = fs::read_to_string(cargo_lock).expect("Cargo.lock should be readable");
    let CargoLock { package: packages } =
        toml::from_str(&cargo_lock).expect("Cargo.lock should be valid");

    let crate_pkg = packages
        .iter()
        .find(|pkg| pkg.name == crate_name)
        .unwrap_or_else(|| panic!("package `{crate_name}` not found in Cargo.lock"));

    let dep_pkgs = packages
        .iter()
        .filter(|pkg| {
            pkg.name == dep_name
                && crate_pkg
                    .dependencies
                    .iter()
                    .any(|dep| pkg.is_named_by(dep))
        })
        .collect::<Vec<_>>();
    let [dep_pkg] = dep_pkgs.as_slice() else {
        panic!(
            "expected exactly one dependency named `{dep_name}` in package `{crate_name}`, found {}",
            dep_pkgs.len()
        )
    };

    resolve_pkg_version(dep_pkg.source.as_deref(), &dep_pkg.version)
}

#[derive(Deserialize)]
struct CargoLock {
    package: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    version: String,
    source: Option<String>,
    #[serde(default)]
    dependencies: Vec<String>,
}

impl Package {
    /// Returns `true` if the dependency entry `dep` names this package. An entry is `{name}`,
    /// `{name} {version}` or `{name} {version} ({source})`. The lock adds the version and the
    /// source only when the name alone is ambiguous, and the source of an entry has no
    /// `#{revision}` part.
    fn is_named_by(&self, dep: &str) -> bool {
        let name_version = format!("{} {}", self.name, self.version);
        dep == self.name
            || dep == name_version
            || self.source.as_ref().is_some_and(|source| {
                dep == format!("{name_version} ({})", source.split('#').next().unwrap())
            })
    }
}

/// Resolution based on the package's `source` and `version` in `Cargo.lock`:
///
/// | source                                                  | output       | example   |
/// | ------------------------------------------------------- | ------------ | --------- |
/// | `git+...?tag={tag}#{sha}`                               | `{tag}`      | `v1.4.3`  |
/// | `git+...?...#{sha}` (non-tag deps)                      | `{sha:7}`    | `d15b86d` |
/// | anything else (crates.io, path deps)                    | `v{version}` | `v3.0.5`  |
pub fn resolve_pkg_version(source: Option<&str>, version: &str) -> String {
    if let Some(source) = source
        && let Some(repr) = source.strip_prefix("git+")
        && let Some((repr, rev)) = repr.split_once('#')
    {
        return repr
            .split_once("?tag=")
            .map(|(_, tag)| tag.to_string())
            .unwrap_or_else(|| rev[..7].to_string());
    }

    format!("v{version}")
}

/// Returns tag for Docker image.
///
/// Returns:
/// - Short git revision (7 digits)
/// - Crate version from Cargo.toml as fallback if git is not available
pub fn get_docker_image_tag() -> String {
    // Get short git revision
    let rev_output = std::process::Command::new("git")
        .args(["rev-parse", "--short=7", "HEAD"])
        .output();

    match rev_output {
        Ok(output) if output.status.success() => {
            let rev = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !rev.is_empty() {
                return rev;
            }
        }
        _ => {}
    }

    // Fallback to the version of the crate of the `build.rs` that runs.
    env::var("CARGO_PKG_VERSION").unwrap()
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use crate::{detect_dep_version, resolve_pkg_version};

    #[test]
    fn test_detect_dep_version() {
        const CARGO_LOCK: &str = r#"
version = 4

[[package]]
name = "ere-verifier-zkvm"
version = "0.1.0"
dependencies = [
 "plain",
 "two-versions 2.0.0",
 "two-sources 1.0.0 (git+https://github.com/org/repo?tag=v1.0.0)",
]

[[package]]
name = "plain"
version = "3.0.5"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "two-versions"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "two-versions"
version = "2.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "two-sources"
version = "1.0.0"
source = "git+https://github.com/org/repo?tag=v1.0.0#0123456789abcdef"

[[package]]
name = "two-sources"
version = "1.0.0"
source = "git+https://github.com/fork/repo?branch=patch#fedcba9876543210"
"#;
        let cargo_lock = env::temp_dir().join(format!("ere-util-build-{}.lock", process::id()));
        fs::write(&cargo_lock, CARGO_LOCK).unwrap();
        for (dep_name, expected) in [
            ("plain", "v3.0.5"),
            ("two-versions", "v2.0.0"),
            ("two-sources", "v1.0.0"),
        ] {
            assert_eq!(
                detect_dep_version(&cargo_lock, "ere-verifier-zkvm", dep_name),
                expected
            );
        }
        fs::remove_file(&cargo_lock).unwrap();
    }

    #[test]
    fn test_parse_sdk_version() {
        for (repr, version, expected) in [
            (
                "registry+https://github.com/rust-lang/crates.io-index".into(),
                "3.0.5",
                "v3.0.5",
            ),
            (
                "registry+https://github.com/rust-lang/crates.io-index".into(),
                "6.1.0",
                "v6.1.0",
            ),
            (
                "git+https://github.com/openvm-org/openvm.git?tag=v1.4.3#e8feb93717200e6f334b4f368dd2d0a143f69436".into(),
                "x.x.x",
                "v1.4.3",
            ),
            (
                "git+https://github.com/0xPolygonHermez/zisk.git?tag=v0.16.1#48cf7ccefb5ed62261abf6bfb007b5be8a23c547".into(),
                "x.x.x",
                "v0.16.1",
            ),
            (
                "git+https://github.com/han0110/openvm.git?branch=patch%2Fv2.0.0#8f86342c6c292b52b34f80f27b366a0f50c1baba".into(),
                "x.x.x",
                "8f86342",
            ),
            (None, "0.1.0", "v0.1.0"),
        ] {
            assert_eq!(resolve_pkg_version(repr, version), expected);
        }
    }
}
