//! ZisK [`zkVMProver`] implementation.
//!
//! # Requirements
//!
//! To install all requirements on Ubuntu 24.04, run [`zisk.sh`] from the Ere repository at the same
//! git revision as your `ere-prover-zisk` dependency. `zisk.sh deps` installs the system packages
//! and the Rust toolchain, and `zisk.sh sdk` installs the SDK.
//!
//! GPU proving requires the `cuda` Cargo feature and CUDA 12.9 installed.
//!
//! Local proving downloads the pinned proving key archive into
//! `$HOME/.zisk/provingKey` before the first setup, unless a previous download
//! left its `.md5` marker there. `ERE_ZISK_SETUP_ON_INIT` moves this into
//! construction, so allow for the download time there.
//!
//! The first execution of a program, and the setup of the ASM prover, build its ASM services from
//! the SDK that [`zisk.sh`] installs.
//!
//! `preprocess` builds these ASM binaries into the ZisK cache, also when `ERE_ZISK_ASM_PROVER` is
//! not set. A guest too large for the address space of the ASM emulator fails there.
//!
//! ## `zkVMProver` requirements
//!
//! - Installation via [`ziskup`]
//!
//! # `Compiler` implementation
//!
//! See the separate [`ere-compiler-zisk`](https://github.com/eth-act/ere/tree/master/zkvms/zisk/compiler) crate.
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
//! | `Cluster` |    Yes    |
//!
//! ## Execution
//!
//! On x86_64 Linux, execution runs the guest as native x86-64 code that ZisK generates from the ELF
//! (the ASM emulator in Fast mode). This is much faster than the Rust emulator for long runs.
//!
//! - The first execution of a program compiles it, which takes seconds. Later executions use the
//!   cached binary.
//! - Each execution runs on an idle service of the program, and concurrent executions start more
//!   services, up to `ERE_ZISK_EXECUTE_CONCURRENCY`. Each service keeps its ROM, its RAM and its
//!   input in `/dev/shm`. In Docker, raise the 64 MiB default with `--shm-size`.
//! - A run above the 2^36-step limit of the ZisK prover fails with `EmulatorNotTerminated`. The ASM
//!   emulator does not count steps as it runs, so a service that takes longer than
//!   `ERE_ZISK_EXECUTE_TIMEOUT_SECS` (5 minutes by default) to start or to run is killed, and the
//!   execution fails with `AsmEmulatorTimeout`.
//! - The native code does not check guest memory accesses, as in the ASM services of the prover. A
//!   load past the input reads zeros, as in the Rust emulator. A load from the control pages below
//!   the input, which the Rust emulator rejects, reads the control words. A guest can also read and
//!   write the memory of its service process, so execute and prove only trusted programs.
//! - Guest prints do not appear.
//! - Other targets and guests with the `cycle-scope` feature use the Rust emulator.
//! - A service that runs a guest stays until the run ends, also after a hard kill of its process.
//!
//! Execution, cost estimation, profiling and proving reject a stdin above
//! `zisk_core::MAX_STDIN_SIZE`, which is 2 GiB - 16 bytes.
//!
//! ## Cost estimation
//!
//! The unit is trace cells. A table costs its rows times its width.
//!
//! | Component    | Meaning                                     |
//! | ------------ | ------------------------------------------- |
//! | `base`       | Fixed cost of the ROM and the lookup tables |
//! | `precompile` | Accelerated operations, such as hashes      |
//! | `memory`     | Memory reads, writes and alignment work     |
//! | `opcode`     | Plain RISC-V instructions                   |
//! | `main`       | The main table, one entry per step          |
//!
//! The emulator runs with statistics turned on. ZisK sums the five components into the total, so a
//! mismatch means the estimator misread the report and the estimate fails.
//!
//! ## Profile
//!
//! `profile` splits the cost estimate over the guest call stacks, in the same unit, and its
//! `cost_estimation` equals the `execute_estimated_cost` result. The frames follow
//! [`ere_prover_core::CallTree`]. Two root frames hold the cost that no step spends.
//!
//! | Frame    | Cost                                      |
//! | -------- | ----------------------------------------- |
//! | `[base]` | The `base` component                      |
//! | `[init]` | The `memory` cost of the ROM and RAM init |
//!
//! ## Proving
//!
//! A local prove runs the guest on the Rust emulator. `ERE_ZISK_ASM_PROVER` selects the ASM prover,
//! which is much faster for a long guest and has these limits.
//!
//! - A guest that fails in a prove can make each later prove fail until the process restarts.
//! - Each new program adds its ROM and three ASM services, which stay until the process ends.
//! - The services share about 17 GB of `/dev/shm`. In Docker, raise the limit with `--shm-size`.
//!
//! ## Environment variables
//!
//! | Variable                               | Type  | Default        | Description                                            |
//! | -------------------------------------- | ----- | -------------- | ------------------------------------------------------ |
//! | `ERE_ZISK_ASM_PROVER`                  | Flag  |                | Prove with the ASM prover, not the Rust emulator       |
//! | `ERE_ZISK_SETUP_ON_INIT`               | Flag  |                | Setup local prover on `new` and `setup`, not lazily    |
//! | `ERE_ZISK_UNLOCK_MAPPED_MEMORY`        | Flag  |                | Configure the ASM prover to unlock mapped memory       |
//! | `ERE_ZISK_MINIMAL_MEMORY`              | Value | `true`         | Configure the prover to use minimal memory             |
//! | `ERE_ZISK_CPU_MOPS`                    | Flag  |                | Configure the GPU prover to run its planner on the CPU |
//! | `ERE_ZISK_PACKED`                      | Flag  |                | Configure the prover to use the packed trace layout    |
//! | `ERE_ZISK_MAX_STREAMS`                 | Value |                | Configure the prover max streams                       |
//! | `ERE_ZISK_MAX_RECURSIVE_STREAMS`       | Value |                | Configure the prover max recursive streams per GPU     |
//! | `ERE_ZISK_NUMBER_THREADS_WITNESS`      | Value |                | Configure the prover number of witness threads         |
//! | `ERE_ZISK_MAX_WITNESS_STORED`          | Value |                | Configure the prover max witness stored                |
//! | `ERE_ZISK_CLUSTER_PROVE_TIMEOUT_SECS`  | Value | `600`          | Timeout for the cluster client prove job               |
//! | `ERE_ZISK_EXECUTE_TIMEOUT_SECS`        | Value | `300`          | Timeout for the start and each run of an ASM service   |
//! | `ERE_ZISK_EXECUTE_CONCURRENCY`         | Value | CPUs, max 32   | Services that execute one program at once              |
//!
//! [`zisk.sh`]: https://github.com/eth-act/ere/blob/master/scripts/setup/zisk.sh
//! [`ziskup`]: https://raw.githubusercontent.com/0xPolygonHermez/zisk/main/ziskup/install.sh

#![cfg_attr(not(any(test, feature = "server")), warn(unused_crate_dependencies))]

mod cost;
mod error;
mod executor;
mod prover;
mod sdk;

pub use ere_prover_core::*;
pub use ere_verifier_zisk::*;

pub use crate::{error::Error, prover::ZiskProver};
