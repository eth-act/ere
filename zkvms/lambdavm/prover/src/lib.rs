//! LambdaVM [`zkVMProver`] implementation.
//!
//! # Requirements
//!
//! To install all requirements on Ubuntu 24.04, run [`lambdavm.sh`] from the Ere repository at the
//! same git revision as your `ere-prover-lambdavm` dependency. `lambdavm.sh deps` installs the
//! system packages and the Rust toolchain, and `lambdavm.sh sdk` installs the SDK.
//!
//! # `Compiler` implementation
//!
//! See the separate [`ere-compiler-lambdavm`](https://github.com/eth-act/ere/tree/master/zkvms/lambdavm/compiler) crate.
//!
//! # `zkVMProver` implementation
//!
//! ## Supported `ProverResource`
//!
//! | Resource  | Supported |
//! | --------- | :-------: |
//! | `Cpu`     |    Yes    |
//! | `Gpu`     |    No     |
//! | `Network` |    No     |
//! | `Cluster` |    No     |
//!
//! ## Cost estimation
//!
//! The unit is field elements of the traces the prover commits to.
//!
//! | Component       | Meaning                                                      |
//! | --------------- | ------------------------------------------------------------ |
//! | `main_elements` | Field elements of the main traces of all tables              |
//! | `aux_elements`  | Field elements of the auxiliary (LogUp) traces of all tables |
//!
//! Execution runs in chunks, so its memory use does not grow with the cycle
//! count, but the cost estimation and proving keep one log per cycle in memory,
//! because `lambda-vm-prover` executes at once.
//!
//! ## Profile
//!
//! `profile` returns `Error::ProfileUnsupported`.
//!
//! ## Security
//!
//! Proofs are generated and verified with FRI blowup factor [`BLOWUP_FACTOR`]:
//! 128-bit target, 20 grinding bits, FRI query count from the Johnson bound
//! regime.
//!
//! Proofs are not zero-knowledge. A proof opens trace columns at the query
//! positions, so it does not hide the private input.
//!
//! [`lambdavm.sh`]: https://github.com/eth-act/ere/blob/master/scripts/setup/lambdavm.sh

#![cfg_attr(not(any(test, feature = "server")), warn(unused_crate_dependencies))]

mod cost;
mod error;
mod executor;
mod prover;

pub use ere_prover_core::*;
pub use ere_verifier_lambdavm::*;

pub use crate::{error::Error, prover::LambdaVMProver};
