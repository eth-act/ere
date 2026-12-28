//! Pico [`zkVMProver`] implementation.
//!
//! # Requirements
//!
//! To install all requirements on Ubuntu 24.04, run [`pico.sh`] from the Ere repository at the same
//! git revision as your `ere-prover-pico` dependency. `pico.sh deps` installs the system packages
//! and the Rust toolchain, and `pico.sh sdk` installs the SDK.
//!
//! `pico-vm` needs nightly features, so build with the nightly that [`pico.sh`] installs, for
//! example `cargo +nightly-2026-09-27 test -p ere-prover-pico`.
//!
//! To use with GPU proving support, make sure CUDA 12.8 or newer is installed, and turn on the
//! `cuda` feature.
//!
//! ## `zkVMProver` requirements
//!
//! - A Rust toolchain and a linker, used by Pico to build the pure-mode AOT library of each guest
//!   program the first time it executes
//!
//! # `Compiler` implementation
//!
//! See the separate [`ere-compiler-pico`](https://github.com/eth-act/ere/tree/master/zkvms/pico/compiler) crate.
//!
//! # `zkVMProver` implementation
//!
//! ## Supported `ProverResource`
//!
//! | Resource  | Supported |
//! | --------- | :-------: |
//! | `Cpu`     |    Yes    |
//! | `Gpu`     |    Yes    |
//! | `Network` |    No     |
//! | `Cluster` |    No     |
//!
//! `Gpu` needs the `cuda` feature, and a build with it supports only `Gpu`: `pico-vm/cuda`
//! makes every proving machine a GPU one. Use a build without `cuda` for `Cpu`.
//!
//! On the GPU, a failing guest (for example an invalid input) makes `prove` return an error and
//! the process keeps proving. A GPU failure leaves the process unable to prove on the GPU again;
//! restart it, since `setup` rebuilds the prover but not the GPU pipeline.
//!
//! Construction reserves most of the card's memory, and GPU proves pin host memory for event
//! buffers (tens of GiB), both for the life of the process. Every visible card is used; the GPU
//! memory tier follows the smallest card, and `PICO_GPU_MEM=4090` forces the 24 GB tier.
//!
//! `G1_JIT=1` and `Z1_JIT=1` JIT-compile the GPU constraint kernels. It is off by default: the
//! first prove of a program compiles them, which can take tens of minutes, so mount
//! `ERE_PICO_CACHE_VOLUME` to keep the compiled kernels across containers.
//!
//! Pico reads `MEMORY_POOL_SIZE` itself: the cap on emulator memories the replay workers share.
//! Unset, it is 16 (4 in a `cuda` build on a low-memory host), raised to fit every worker and the
//! batch being cut; a set size is kept. `0`, or fewer than one batch needs, fails setup.
//!
//! ## Execution
//!
//! Execution runs the pure-mode AOT code that Pico generates from the ELF, built with cargo into a
//! shared library.
//!
//! - The first execution of a program builds the library, outside the reported time, which takes
//!   about 30 s for a block-validation guest. Later executions use the library cached by ELF.
//! - If the build fails, the execution fails, and the next execution builds again.
//! - The cache must be owned by the current user and accessible only by it (mode 700), because the
//!   prover loads the library as it is.
//!
//! ## Proving
//!
//! Proving emulates the guest on its prove-time AOT code, which Pico generates from the ELF and
//! builds with cargo into a shared library cached by ELF, as it does for execution. The snapshot
//! thread, which bounds proving on several cards, and the replay workers run compiled code
//! instead of interpreting every block. The proof is the same either way.
//!
//! - `preprocess` builds the library and reports any build error. A successful `preprocess` also
//!   lets the next prove load AOT after an earlier fallback. Otherwise the first prove of a program
//!   builds the library outside the reported time, and later proves reuse it.
//! - `ERE_PICO_AOT` picks what runs compiled code: `full` (the snapshot thread and the replay
//!   workers), `snapshot` (the snapshot thread alone) or `off`. Unset, it is `full`, and a library
//!   that cannot be built or loaded is logged and proving goes on interpreted; set, that is an
//!   error.
//! - The cache and prebuilt dependencies contain native code. The current user must own those
//!   directories, keep them private (mode 700), and use parent directories that other users cannot
//!   write to. The same requirements apply to the pure-mode cache.
//!
//! ## Cost estimation
//!
//! The unit is main-trace cells of the RISC-V chips: rows times width, summed
//! over every chunk, before padding. Recursion is not counted.
//!
//! | Component    | Meaning                                                        |
//! | ------------ | -------------------------------------------------------------- |
//! | `rv64`       | The instruction set: CPU, ALU, memory access and ecall chips   |
//! | `precompile` | The precompile chips and the syscall tables that dispatch them |
//! | `system`     | Byte, program, memory and global lookup tables                 |
//!
//! ## Profile
//!
//! `profile` returns `Error::ProfileUnsupported`.
//!
//! ## Security
//!
//! Proofs are proved in whitelist mode at log stacked height 23, the only operating point the
//! shipped whitelist of recursion keys covers. The Pico MLE backend targets 128 bits of
//! provable round-by-round soundness.
//!
//! ## Environment variables
//!
//! | Variable                       | Type  | Default                                                | Description                                                    |
//! | ------------------------------ | ----- | ------------------------------------------------------ | -------------------------------------------------------------- |
//! | `ERE_PICO_PURE_CACHE`          | Value | `$XDG_CACHE_HOME/pico-pure`, else `~/.cache/pico-pure` | Absolute path of the pure-mode library cache                   |
//! | `ERE_PICO_PURE_RUNTIME`        | Value | The Pico source `pico-prover` was built from           | Cargo dependency entry of `pico-aot-pure` for the library      |
//! | `ERE_PICO_PURE_OFFLINE`        | Flag  |                                                        | Build the pure-mode library with `--offline` when set to `1`   |
//! | `ERE_PICO_GPU_EVENT_POOL_SIZE` | Value | The Pico default                                       | Number of pinned history slots for CUDA proving                |
//! | `ERE_PICO_EMULATION_WORKERS`   | Value | The Pico default                                       | Replay workers for GPU proving; above the usable cores, fails  |
//! | `ERE_PICO_AOT`                 | Value | `full`, falling back to interpreted                    | `full`, `snapshot` or `off`: what runs the prove-time AOT code |
//! | `ERE_PICO_AOT_CACHE`           | Value | `$XDG_CACHE_HOME/pico-aot`, else `~/.cache/pico-aot`   | Absolute path of the prove-time AOT library cache              |
//! | `ERE_PICO_AOT_RUNTIME`         | Value | The Pico source `pico-prover` was built from           | Cargo dependency entry of `pico-aot-runtime` for the library   |
//! | `ERE_PICO_AOT_OFFLINE`         | Flag  |                                                        | Build the prove-time library with `--offline` when set to `1`  |
//! | `ERE_PICO_AOT_DEPS`            | Value | `deps` in the cache                                    | Absolute path of the library's compiled dependencies           |
//! | `ERE_PICO_AOT_RUSTFLAGS`       | Value |                                                        | Rustflags of the library: the ones the server was built with   |
//! | `ERE_PICO_AOT_LOCKFILE`        | Value | Embedded lockfile in the bundled server                | Path of the lockfile the loading application was built with                 |
//!
//! Applications embedding `PicoProver` must set `ERE_PICO_AOT_LOCKFILE` to the application's
//! `Cargo.lock` to use prove-time AOT. The library shares the host's Rust data and must use the
//! same toolchain and dependency versions. The lockfile must also resolve the Pico AOT runtime's
//! dependencies. The default mode falls back to interpretation if AOT is unavailable. The bundled
//! server uses its embedded Pico workspace lockfile.
//!
//! [`pico.sh`]: https://github.com/eth-act/ere/blob/master/scripts/setup/pico.sh

#![cfg_attr(not(any(test, feature = "server")), warn(unused_crate_dependencies))]

mod aot;
mod error;
mod prover;

use std::path::PathBuf;

pub use ere_prover_core::*;
pub use ere_verifier_pico::*;

pub use crate::{error::Error, prover::PicoProver};

/// Builds the prove-time AOT library of `elf` into its cache, as the first prove would, and returns
/// its path; for preparing an image or a host ahead of time.
pub fn build_aot_library(elf: &Elf) -> Result<PathBuf, Error> {
    aot::build(elf, Some(aot::WORKSPACE_LOCKFILE))
}
