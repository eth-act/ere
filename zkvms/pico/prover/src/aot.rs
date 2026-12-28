//! Proving on the guest's prove-time AOT code: Pico generates it from the ELF, builds it with cargo
//! into a library cached by ELF, and the prover loads it, so the emulation that feeds proving runs
//! compiled code instead of interpreting every block.

use std::{env, fs, path::PathBuf, time::Instant};

use ere_compiler_core::Elf;
use pico_prover::{AotBuildOptions, AotLibrary, Prover, build_aot_library};
use tracing::{info, warn};

use crate::{
    error::Error,
    prover::{private_cache_dir, private_dir},
};

/// The lockfile used to build the bundled Pico workspace binaries.
pub(crate) const WORKSPACE_LOCKFILE: &str =
    include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.lock"));

/// What `ERE_PICO_AOT` asks of proving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AotMode {
    /// The interpreted runtime, as without AOT.
    Off,
    /// Compiled code on the snapshot thread; the replay workers interpret.
    Snapshot,
    /// Compiled code on the snapshot thread and the replay workers.
    Full,
}

/// `ERE_PICO_AOT`, and whether it was set. Unset is [`AotMode::Full`] that falls back to the
/// interpreted runtime if the library cannot be built or loaded; set, a failure is an error.
pub(crate) fn aot_mode() -> Result<(AotMode, bool), Error> {
    match env::var("ERE_PICO_AOT").as_deref() {
        Err(env::VarError::NotPresent) | Ok("") => Ok((AotMode::Full, false)),
        Err(env::VarError::NotUnicode(_)) => {
            Err(Error::AotBuild("ERE_PICO_AOT must be valid UTF-8".into()))
        }
        Ok("off") => Ok((AotMode::Off, true)),
        Ok("snapshot") => Ok((AotMode::Snapshot, true)),
        Ok("full") => Ok((AotMode::Full, true)),
        Ok(other) => Err(Error::AotBuild(format!(
            "ERE_PICO_AOT={other}: expected off, snapshot or full"
        ))),
    }
}

/// Builds the guest's library into the cache, or finds it there; returns its path.
pub(crate) fn build(elf: &Elf, workspace_lockfile: Option<&str>) -> Result<PathBuf, Error> {
    let lockfile = host_lockfile(
        env::var_os("ERE_PICO_AOT_LOCKFILE").map(PathBuf::from),
        workspace_lockfile,
    )?;
    let cache_dir = private_cache_dir("ERE_PICO_AOT_CACHE", "pico-aot", Error::AotBuild)?;
    let options = AotBuildOptions {
        runtime: env::var("ERE_PICO_AOT_RUNTIME").ok(),
        offline: env::var("ERE_PICO_AOT_OFFLINE").is_ok_and(|value| value == "1"),
        cargo: None,
        rustflags: env::var("ERE_PICO_AOT_RUSTFLAGS")
            .map(|flags| flags.split_whitespace().map(str::to_owned).collect())
            .unwrap_or_default(),
        deps_dir: deps_dir()?,
        lockfile: Some(lockfile),
    };
    let start = Instant::now();
    let path = build_aot_library(&elf.0, &cache_dir, &options)
        .map_err(|err| Error::AotBuild(err.to_string()))?;
    info!(
        "Pico AOT library ready in {:.1} s: {}",
        start.elapsed().as_secs_f64(),
        path.display()
    );
    Ok(path)
}

fn host_lockfile(path: Option<PathBuf>, workspace_lockfile: Option<&str>) -> Result<String, Error> {
    if let Some(path) = path {
        return fs::read_to_string(&path)
            .map_err(|err| Error::AotBuild(format!("{}: {err}", path.display())));
    }
    workspace_lockfile.map(str::to_owned).ok_or_else(|| {
        Error::AotBuild("set ERE_PICO_AOT_LOCKFILE to the loading host's Cargo.lock".into())
    })
}

/// `ERE_PICO_AOT_DEPS`, held to the cache's checks: its rlibs are linked into the library the
/// prover loads. Absolute, since cargo resolves it from the build's own directory.
fn deps_dir() -> Result<Option<PathBuf>, Error> {
    let Some(dir) = env::var_os("ERE_PICO_AOT_DEPS").map(PathBuf::from) else {
        return Ok(None);
    };
    if dir.is_relative() {
        return Err(Error::AotBuild(format!(
            "ERE_PICO_AOT_DEPS={}: expected an absolute path",
            dir.display()
        )));
    }
    private_dir(dir, Error::AotBuild).map(Some)
}

/// Puts the guest's library under `prover` as `mode` asks.
fn attach(
    prover: &mut Prover,
    elf: &Elf,
    mode: AotMode,
    workspace_lockfile: Option<&str>,
) -> Result<(), Error> {
    let start = Instant::now();
    let path = build(elf, workspace_lockfile)?;
    // SAFETY: Pico built the library from this ELF under a trusted cache path, using the
    // lockfile supplied by the operator or compiled into the bundled workspace binary.
    let library =
        unsafe { AotLibrary::load(&path) }.map_err(|err| Error::AotBuild(err.to_string()))?;
    prover
        .use_aot_library(library, mode == AotMode::Full)
        .map_err(|err| Error::AotBuild(err.to_string()))?;
    info!(
        "Pico proves on the AOT library ({mode:?}), set up in {:.1} s",
        start.elapsed().as_secs_f64()
    );
    Ok(())
}

/// [`attach`] as `ERE_PICO_AOT` asks: nothing for `off`; an error when it was set and the library
/// cannot be used; a warning, and the interpreted runtime, when it was not.
pub(crate) fn prepare(
    prover: &mut Prover,
    elf: &Elf,
    workspace_lockfile: Option<&str>,
) -> Result<(), Error> {
    let (mode, explicit) = aot_mode()?;
    if mode == AotMode::Off {
        return Ok(());
    }
    match attach(prover, elf, mode, workspace_lockfile) {
        Err(err) if !explicit => {
            warn!("{err}; proving on the interpreted runtime (set ERE_PICO_AOT=off to skip AOT)");
            Ok(())
        }
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_host_requires_its_own_lockfile() {
        assert!(matches!(host_lockfile(None, None), Err(Error::AotBuild(_))));
        assert_eq!(
            host_lockfile(None, Some(WORKSPACE_LOCKFILE)).unwrap(),
            WORKSPACE_LOCKFILE
        );
    }
}
