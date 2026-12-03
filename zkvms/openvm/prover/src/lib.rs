//! OpenVM [`zkVMProver`] implementation.
//!
//! # Requirements
//!
//! To install all requirements, run [`install_openvm_sdk.sh`] from the Ere
//! repository at the same git revision as your `ere-prover-openvm` dependency.
//!
//! To use with GPU proving support, make sure CUDA 12.9 is installed, and turn
//! on the `cuda` feature.
//!
//! ## `zkVMProver` requirements
//!
//! - `cargo-openvm`
//! - Setup via `cargo openvm setup` - Writes the aggregation proving key that `OpenVMProver::new`
//!   reads from `~/.openvm/v{OPENVM_VERSION}/internal_recursive.pk`, where `OPENVM_VERSION` is the
//!   major and minor version of the OpenVM SDK
//! - LLVM clang 19 or newer, `lld` and `make`, used by OpenVM's `rvr` backend to compile each guest
//!   program to a shared library the first time it executes or proves
//!
//! # `Compiler` implementation
//!
//! See the separate [`ere-compiler-openvm`](https://github.com/eth-act/ere/tree/master/zkvms/openvm/compiler) crate.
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
//! ## Setup
//!
//! The prover sets up a program when it first proves. When `ERE_OPENVM_SETUP_ON_INIT` is set, `new`
//! and `setup` do this work instead. If
//! `OPENVM_RVR_NATIVE_CACHE_DIR` is also set, they build the `rvr` libraries of the prove in
//! parallel into that cache, so the first prove only loads them.
//!
//! `preprocess` builds the same `rvr` libraries and the preflight interpreter of the CPU prover on
//! the CPU, without the prover. It keeps the libraries in that cache when the variable is set, and
//! in a temporary directory that it removes otherwise.
//!
//! ## Cost estimation
//!
//! The unit is trace cells. A table costs its rows times its width. The count is
//! unpadded, because the prover rounds each table up to a power of two rows.
//!
//! | Component    | Meaning                                                         |
//! | ------------ | --------------------------------------------------------------- |
//! | `rv64`       | Plain RISC-V instructions                                       |
//! | `precompile` | Accelerated chips, such as Keccak, SHA-2 and modular arithmetic |
//! | `system`     | Tables both groups share, plus fixed VM overhead                |
//!
//! A long run splits into segments, and a table of fixed height is paid once per
//! segment. `ERE_OPENVM_SEGMENT_MEMORY` sets the limit that starts a new segment,
//! by default 14.5 GiB.
//!
//! ## Profile
//!
//! `profile` splits the cost estimate over the guest call stacks, in the same unit, and its
//! `cost_estimation` equals the `execute_estimated_cost` result. The frames follow
//! [`ere_prover_core::CallTree`], and the `[segment base]` frame holds the rows that start each
//! segment. The memory rows of public-value and deferral accesses go to the frame that runs at the
//! next segmentation check or at the exit, or to `[segment base]` when that check starts a segment.
//!
//! [`install_openvm_sdk.sh`]: https://github.com/eth-act/ere/blob/master/scripts/sdk_installers/install_openvm_sdk.sh

#![cfg_attr(not(any(test, feature = "server")), warn(unused_crate_dependencies))]

mod baseline;
mod cost;
mod error;
mod executor;
mod prover;
mod thread;

pub use ere_prover_core::*;
pub use ere_verifier_openvm::*;

pub use crate::{error::Error, prover::OpenVMProver};
