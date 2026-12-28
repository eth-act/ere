<p align="center">
  <img src="assets/logo-blue-white.svg" alt="Ere logo" width="260"/>
</p>

<h1 align="center">Ere – Unified zkVM Interface & Toolkit</h1>

<p align="center">
  <b>Compile. Execute. Prove. Verify.</b><br/>
  One ergonomic Rust API, multiple zero‑knowledge virtual machines.
</p>

---

## Table of Contents

- [Table of Contents](#table-of-contents)
- [Supported Rust Versions (MSRV)](#supported-rust-versions-msrv)
- [Overview](#overview)
- [Architecture](#architecture)
  - [The Interface](#the-interface)
  - [Communication between Host and Guest](#communication-between-host-and-guest)
    - [Reading Private Values from Host](#reading-private-values-from-host)
    - [Writing Public Values to Host](#writing-public-values-to-host)
- [Supported zkVMs](#supported-zkvms)
- [Standards Compliance](#standards-compliance)
- [Examples](#examples)
  - [With SDK Installation](#with-sdk-installation)
    - [1. Install SDKs](#1-install-sdks)
    - [2. Create Guest Program](#2-create-guest-program)
    - [3. Create Host](#3-create-host)
  - [Docker-Only Setup](#docker-only-setup)
    - [1. Create Guest Program](#1-create-guest-program)
    - [2. Create Host](#2-create-host)
- [Environment Variables](#environment-variables)
- [Directory Layout](#directory-layout)
- [Contributing](#contributing)
- [Disclaimer](#disclaimer)
- [License](#license)

## Supported Rust Versions (MSRV)

The current MSRV (minimum supported rust version) is 1.91.

## Overview

This repository contains the following crates:

- Traits
  - [`ere-compiler-core`] - `Compiler` trait and `Elf` type for compiling guest programs
  - [`ere-prover-core`] - `zkVMProver` trait, `Input`, `ProverResource`, `CostEstimation`, and `CostProfile`
  - [`ere-platform-core`] - `Platform` trait for guest program
  - [`ere-verifier-core`] - `zkVMVerifier` trait and `PublicValues`
- Per-zkVM implementations for [`ere-compiler-core`] (host)
  - [`ere-compiler-lambdavm`]
  - [`ere-compiler-openvm`]
  - [`ere-compiler-pico`]
  - [`ere-compiler-sp1`]
  - [`ere-compiler-zisk`]
- Per-zkVM implementations for [`ere-prover-core`] (host)
  - [`ere-prover-lambdavm`]
  - [`ere-prover-openvm`]
  - [`ere-prover-pico`]
  - [`ere-prover-sp1`]
  - [`ere-prover-zisk`]
- Per-zkVM implementations for [`ere-platform-core`] (guest)
  - [`ere-platform-lambdavm`]
  - [`ere-platform-openvm`]
  - [`ere-platform-pico`]
  - [`ere-platform-sp1`]
  - [`ere-platform-zisk`]
- Per-zkVM implementations for [`ere-verifier-core`] (lightweight host verifier)
  - [`ere-verifier-lambdavm`]
  - [`ere-verifier-openvm`]
  - [`ere-verifier-pico`]
  - [`ere-verifier-sp1`]
  - [`ere-verifier-zisk`]
- [`ere-verifier-c`] - C ABI of the verifiers of all zkVMs, with Go and Rust bindings in `bindings/`
- [`ere-dockerized`] - Docker wrapper that spawns [`ere-server`] containers to run zkVM operations without local SDK installation
- [`ere-cluster-client-zisk`] - ZisK distributed-cluster client used by [`ere-prover-zisk`] when `ProverResource::Cluster` is selected
- [`ere-codec`] - Canonical byte codec (`Encode`/`Decode` + macros) shared across crates
- [`ere-catalog`] - Catalog of supported zkVMs and compilers (`zkVMKind`, `CompilerKind`, SDK versions)
- Internal crates
  - [`ere-compiler`] - CLI binary to run `Compiler` used by [`ere-dockerized`]
  - [`ere-server`] - Server binary that exposes `zkVMProver` operations over gRPC (also provides `keygen` and `preprocess` subcommands)
  - [`ere-server-api`] - gRPC wire contract (`proto/api.proto` and generated prost/twirp types) shared by [`ere-server`] and [`ere-server-client`]
  - [`ere-server-client`] - Client library for [`ere-server`], used by [`ere-dockerized`]
  - [`ere-util-build`] - Lock and git utilities (SDK version check against the locks, Docker image tag detection)
  - [`ere-util-compile`] - Cross-compilation utilities (`CargoBuildCmd`, `RustTarget`, toolchain management)
  - [`ere-util-test`] - Testing utilities (`Program`, `TestCase`, `BasicProgram`, codec markers)
  - [`ere-util-tokio`] - Tokio runtime bridge (`block_on`) used by sync constructors that call async SDK APIs

[`ere-compiler-core`]: https://github.com/eth-act/ere/tree/master/crates/compiler/core
[`ere-prover-core`]: https://github.com/eth-act/ere/tree/master/crates/prover/core
[`ere-platform-core`]: https://github.com/eth-act/ere/tree/master/crates/platform/core
[`ere-verifier-core`]: https://github.com/eth-act/ere/tree/master/crates/verifier/core
[`ere-compiler-lambdavm`]: https://github.com/eth-act/ere/tree/master/zkvms/lambdavm/compiler
[`ere-compiler-openvm`]: https://github.com/eth-act/ere/tree/master/zkvms/openvm/compiler
[`ere-compiler-sp1`]: https://github.com/eth-act/ere/tree/master/zkvms/sp1/compiler
[`ere-compiler-zisk`]: https://github.com/eth-act/ere/tree/master/zkvms/zisk/compiler
[`ere-cluster-client-zisk`]: https://github.com/eth-act/ere/tree/master/zkvms/zisk/cluster-client
[`ere-prover-lambdavm`]: https://github.com/eth-act/ere/tree/master/zkvms/lambdavm/prover
[`ere-platform-lambdavm`]: https://github.com/eth-act/ere/tree/master/zkvms/lambdavm/platform
[`ere-verifier-lambdavm`]: https://github.com/eth-act/ere/tree/master/zkvms/lambdavm/verifier
[`ere-prover-openvm`]: https://github.com/eth-act/ere/tree/master/zkvms/openvm/prover
[`ere-platform-openvm`]: https://github.com/eth-act/ere/tree/master/zkvms/openvm/platform
[`ere-verifier-openvm`]: https://github.com/eth-act/ere/tree/master/zkvms/openvm/verifier
[`ere-compiler-pico`]: https://github.com/eth-act/ere/tree/master/zkvms/pico/compiler
[`ere-prover-pico`]: https://github.com/eth-act/ere/tree/master/zkvms/pico/prover
[`ere-platform-pico`]: https://github.com/eth-act/ere/tree/master/zkvms/pico/platform
[`ere-verifier-pico`]: https://github.com/eth-act/ere/tree/master/zkvms/pico/verifier
[`ere-prover-sp1`]: https://github.com/eth-act/ere/tree/master/zkvms/sp1/prover
[`ere-platform-sp1`]: https://github.com/eth-act/ere/tree/master/zkvms/sp1/platform
[`ere-verifier-sp1`]: https://github.com/eth-act/ere/tree/master/zkvms/sp1/verifier
[`ere-prover-zisk`]: https://github.com/eth-act/ere/tree/master/zkvms/zisk/prover
[`ere-platform-zisk`]: https://github.com/eth-act/ere/tree/master/zkvms/zisk/platform
[`ere-verifier-zisk`]: https://github.com/eth-act/ere/tree/master/zkvms/zisk/verifier
[`ere-verifier-c`]: https://github.com/eth-act/ere/tree/master/bindings/c
[`ere-dockerized`]: https://github.com/eth-act/ere/tree/master/crates/dockerized
[`ere-compiler`]: https://github.com/eth-act/ere/tree/master/crates/compiler/cli
[`ere-server`]: https://github.com/eth-act/ere/tree/master/crates/server/cli
[`ere-server-api`]: https://github.com/eth-act/ere/tree/master/crates/server/api
[`ere-server-client`]: https://github.com/eth-act/ere/tree/master/crates/server/client
[`ere-codec`]: https://github.com/eth-act/ere/tree/master/crates/codec
[`ere-catalog`]: https://github.com/eth-act/ere/tree/master/crates/catalog
[`ere-util-build`]: https://github.com/eth-act/ere/tree/master/crates/util/build
[`ere-util-compile`]: https://github.com/eth-act/ere/tree/master/crates/util/compile
[`ere-util-test`]: https://github.com/eth-act/ere/tree/master/crates/util/test
[`ere-util-tokio`]: https://github.com/eth-act/ere/tree/master/crates/util/tokio

## Architecture

### The Interface

Host-side traits:

- `Compiler` (from `ere-compiler-core`)

  Compile a guest program into an `Elf`.

- `zkVMProver` (from `ere-prover-core`)

  Execute, prove and verify. A zkVM prover instance is created for an `Elf` produced by a `Compiler`. `Elf` specific verifying key generation happens in the constructor. `setup` switches an instance to another `Elf` and keeps the state that does not depend on the program.

- `zkVMVerifier` (from `ere-verifier-core`)

  zkVM verifier that is created by a succinct `ProgramVk` for specific `Elf` produced by `zkVMProver`. A zkVM verifier instance verifies a `Proof` and returns `PublicValues`. Pulled in standalone by verify-only consumers without the prover deps if upstream zkVM SDK provides verifier-only crate.

Guest-side trait (`ere-platform-core`):

- `Platform`

  Provides platform-dependent methods for IO read/write and cycle tracking. It also re-exports the runtime SDK of the zkVM, guaranteed to match the host when `ere-prover-{zkvm}` and `ere-platform-{zkvm}` share the same version.

### Communication between Host and Guest

Host and guest communicate through raw bytes. Serialization/deserialization can be done in any way as long as they agree with each other.

#### Reading Private Values from Host

The `Input` structure holds stdin as raw bytes. Set them with `Input::new().with_stdin(data)`, and the guest reads them back via `Platform::read_input()`.

zkVM-specific stdin APIs (e.g., `sp1_zkvm::io::read`) can also be used directly when finer-grained control is needed.

#### Writing Public Values to Host

Public values written in the guest program (via `Platform::write_output()` or zkVM-specific output APIs) are returned as raw bytes to the host after `zkVMProver::execute`, `zkVMProver::prove` and `zkVMProver::verify` methods.

Different zkVMs handles public values in different approaches:

| zkVM     | Size Limit | Note                           |
| -------- | ---------- | ------------------------------ |
| LambdaVM | 1 MiB      |                                |
| OpenVM   | 256 bytes  | Padded to 256 bytes with zeros |
| Pico     | unlimited  | Hashed internally              |
| SP1      | unlimited  | Hashed internally              |
| ZisK     | 256 bytes  |                                |

## Supported zkVMs

| zkVM     | Version                                                                         | ISA      |  GPU  | Multi GPU | Cluster |
| -------- | ------------------------------------------------------------------------------- | -------- | :---: | :-------: | :-----: |
| LambdaVM | [`0.1.0`](https://github.com/yetanotherco/lambda_vm/tree/v0.1.0)                | `RV64IM` |       |           |         |
| OpenVM   | [`2.x.0-preview.2`](https://github.com/openvm-org/openvm/tree/v2.x.0-preview.2) | `RV64IM` |   V   |           |         |
| Pico     | [`v3.3.0`](https://github.com/brevis-network/pico/tree/v3.3.0)                   | `RV64IM` |   V   |     V     |         |
| SP1      | [`6.10.0`](https://github.com/succinctlabs/sp1/tree/v6.10.0)                    | `RV64IM` |   V   |           |         |
| ZisK     | [`1.4.0-alpha`](https://github.com/0xPolygonHermez/zisk/tree/v1.4.0-alpha)      | `RV64IM` |   V   |     V     |    V    |

## Standards Compliance

[docs/standard-compliance.md](docs/standard-compliance.md) lists what Ere adds on top of each zkVM SDK to meet the [zkevm-standards](https://github.com/eth-act/zkevm-standards).

## Examples

### With SDK Installation

Install the required zkVM SDKs locally for better performance and debugging.

#### 1. Install SDKs

Install the SP1 SDK as an example

```bash
bash scripts/setup/sp1.sh sdk
```

#### 2. Create Guest Program

```toml
# guest/Cargo.toml

[workspace]

[package]
name = "guest"
edition = "2024"

[dependencies]
ere-platform-sp1 = { git = "https://github.com/eth-act/ere.git" }
```

```rust
// guest/src/main.rs

#![no_main]

use ere_platform_sp1::{sp1_zkvm, Platform, SP1Platform};

sp1_zkvm::entrypoint!(main);

type P = SP1Platform;

pub fn main() {
    // Read serialized input and deserialize it.
    let input = P::read_input();
    let n = u64::from_le_bytes(input[..].try_into().unwrap());

    // Compute nth fib.
    let fib_n = fib(n);

    // Write serialized output.
    let output = [&input[..], &fib_n.to_le_bytes()].concat();
    P::write_output(&output);
}

fn fib(n: u64) -> u64 {
    let mut a = 0;
    let mut b = 1;
    for _ in 0..n {
        let c = a + b;
        a = b;
        b = c;
    }
    a
}
```

#### 3. Create Host

```toml
# host/Cargo.toml

[workspace]

[package]
name = "host"
edition = "2024"

[dependencies]
ere-compiler-core = { git = "https://github.com/eth-act/ere.git" }
ere-compiler-sp1 = { git = "https://github.com/eth-act/ere.git" }
ere-prover-core = { git = "https://github.com/eth-act/ere.git" }
ere-prover-sp1 = { git = "https://github.com/eth-act/ere.git" }
```

```rust
// host/src/main.rs

use ere_compiler_core::Compiler;
use ere_compiler_sp1::SP1RustRv64imaCustomized;
use ere_prover_core::{Input, ProverResource, zkVMProver};
use ere_prover_sp1::SP1Prover;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let guest_directory = Path::new("path/to/guest");

    // Compile guest program with SP1 customized toolchain
    let compiler = SP1RustRv64imaCustomized;
    let elf = compiler.compile(guest_directory, &[])?;

    // Create zkVM instance (setup happens here)
    let zkvm = SP1Prover::new(elf, ProverResource::Cpu)?;

    // Prepare input as raw bytes. The prover handles any framing needed by the SDK.
    let stdin = 10u64.to_le_bytes().to_vec();
    let input = Input::new().with_stdin(stdin.clone());
    let expected_output = [stdin, 55u64.to_le_bytes().to_vec()].concat();

    // Execute
    let (public_values, execution_duration) = zkvm.execute(&input)?;
    assert_eq!(*public_values, *expected_output);
    println!("Execution duration: {execution_duration:?}");

    // Prove
    let (public_values, proof, proving_time) = zkvm.prove(&input)?;
    assert_eq!(*public_values, *expected_output);
    println!("Proving time: {proving_time:?}");

    // Verify
    let public_values = zkvm.verify(&proof)?;
    assert_eq!(*public_values, *expected_output);
    println!("Proof verified successfully!");

    Ok(())
}
```

### Docker-Only Setup

Use Docker for zkVM operations without installing SDKs locally. Only requires Docker to be installed.

For a local build, run `.github/scripts/build-image.sh`, and `ere-dockerized` then uses the images that exist on the Docker host. Set `ERE_IMAGE_REGISTRY` to the `--registry` value of the build, or to the empty string for a build with no `--registry`, and set `ERE_IMAGE_TAG` to the `--tag` value with no `-cuda` suffix.

The Pico server and its prove-time AOT libraries default to the `x86-64-v3` CPU baseline (including AVX2). For a different CPU target, rebuild the server image with `--rustflags` and flags that match the host.

#### 1. Create Guest Program

We use the same guest program created above.

#### 2. Create Host

```toml
# host/Cargo.toml

[workspace]

[package]
name = "host"
edition = "2024"

[dependencies]
ere-compiler-core = { git = "https://github.com/eth-act/ere.git" }
ere-prover-core = { git = "https://github.com/eth-act/ere.git" }
ere-dockerized = { git = "https://github.com/eth-act/ere.git" }
```

```rust
// host/src/main.rs

use ere_compiler_core::Compiler;
use ere_dockerized::{
    CompilerKind, DockerizedCompiler, DockerizedzkVM, DockerizedzkVMConfig, zkVMKind,
};
use ere_prover_core::{Input, ProverResource};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let guest_directory = Path::new("path/to/guest");

    // Compile guest program with SP1 customized toolchain (pulls Docker images if needed)
    let compiler =
        DockerizedCompiler::new(zkVMKind::SP1, CompilerKind::RustCustomized, guest_directory)?;
    let elf = compiler.compile(guest_directory, &[])?;

    // Create zkVM instance (pulls Docker images if needed)
    // It spawns a container that runs a gRPC server handling zkVM operations
    let zkvm = DockerizedzkVM::new(
        zkVMKind::SP1,
        elf,
        ProverResource::Cpu,
        DockerizedzkVMConfig::default(),
    )?;

    // Prepare input as raw bytes. The prover handles any framing needed by the SDK.
    let stdin = 10u64.to_le_bytes().to_vec();
    let input = Input::new().with_stdin(stdin.clone());
    let expected_output = [stdin, 55u64.to_le_bytes().to_vec()].concat();

    // Execute
    let (public_values, execution_duration) = zkvm.execute(&input)?;
    assert_eq!(*public_values, *expected_output);
    println!("Execution duration: {execution_duration:?}");

    // Prove
    let (public_values, proof, proving_time) = zkvm.prove(&input)?;
    assert_eq!(*public_values, *expected_output);
    println!("Proving time: {proving_time:?}");

    // Verify
    let public_values = zkvm.verify(&proof)?;
    assert_eq!(*public_values, *expected_output);
    println!("Proof verified successfully!");

    Ok(())
}
```

## Environment Variables

| Variable                         | Description                                                                                                                             | Default |
| -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| `ERE_IMAGE_REGISTRY`             | Registry of the images. An image that does not exist locally is pulled, and a failed pull is an error. An empty value is no registry.   | `ghcr.io/eth-act/ere` |
| `ERE_IMAGE_TAG`                  | Overrides the image tag, by default the short git revision of `ere`. GPU images still get the `-cuda` suffix.                           | ``      |
| `ERE_GPU_DEVICES`                | Specifies which GPU devices to use when running Docker containers for GPU-enabled zkVMs. The value is passed to Docker's `--gpus` flag. | `all`   |
| `ERE_DOCKER_NETWORK`             | Specifies the Docker network being used (if any) so spawned `ere-server-*` containers will join that network.                           | ``      |
| `ERE_DOCKER_MEMORY`              | RAM limit of each spawned container. The value is passed to Docker's `--memory` flag.                                                   | 90% of Docker host memory |
| `ERE_DOCKER_MEMORY_SWAP`         | RAM and swap limit of each spawned container. The value is passed to Docker's `--memory-swap` flag, and `-1` allows all free host swap. | `-1`    |
| `ERE_ZISK_PROVING_KEY_VOLUME`    | Volume or absolute host path mounted at the ZisK proving key directory, so the downloaded key persists across containers.               | ``      |
| `ERE_ZISK_CACHE_VOLUME`          | Volume or absolute host path mounted at the ZisK cache directory, so the ROM setup of each program persists across containers.          | ``      |
| `ERE_OPENVM_CACHE_VOLUME`        | Volume or absolute host path mounted at the OpenVM `rvr` cache directory, so each compiled program persists across containers.          | ``      |
| `ERE_PICO_CACHE_VOLUME`          | Volume or absolute host path mounted at the Pico GPU JIT cache directory, so kernels compiled with `G1_JIT`/`Z1_JIT` persist across containers. | ``      |
| `ERE_PICO_PURE_CACHE_VOLUME`     | Volume or absolute host path mounted at the Pico pure-mode library cache, so each program's library persists across containers. It must be owned by root and accessible only by root (mode 700). | ``      |
| `ERE_PICO_AOT_CACHE_VOLUME`      | Volume or absolute host path mounted at the Pico prove-time AOT library cache. Use a root-owned directory with mode 700 and trusted parent directories. | ``      |
| `ERE_PICO_AOT`                   | Sets prove-time AOT to `full`, `snapshot`, or `off`. When unset, the server tries `full` and falls back to interpretation if the library cannot be used. | ``      |

Example usage:

```bash
# Use all GPUs (default)
cargo run --release

# Use specific GPU devices
ERE_GPU_DEVICES="device=0" cargo run --release

# Use multiple specific GPUs
ERE_GPU_DEVICES="device=0,1" cargo run --release

# Use any 4 available GPUs
ERE_GPU_DEVICES="4" cargo run --release
```

## Directory Layout

```
ere/
├── crates/                        # Rust crates
│   ├── catalog/                   # ere-catalog
│   ├── codec/                     # ere-codec
│   ├── prover/
│   │   └── core/                  # ere-prover-core
│   ├── platform/
│   │   └── core/                  # ere-platform-core
│   ├── verifier/
│   │   └── core/                  # ere-verifier-core
│   ├── dockerized/                # ere-dockerized
│   ├── compiler/
│   │   ├── cli/                   # ere-compiler
│   │   └── core/                  # ere-compiler-core
│   ├── server/
│   │   ├── api/                   # ere-server-api
│   │   ├── cli/                   # ere-server
│   │   └── client/                # ere-server-client
│   └── util/
│       ├── build/                 # ere-util-build
│       ├── compile/               # ere-util-compile
│       ├── test/                  # ere-util-test
│       └── tokio/                 # ere-util-tokio
│
├── zkvms/                         # Rust crates of each zkVM
│   └── {zkvm}/
│       ├── compiler/              # ere-compiler-{zkvm}, with the bin ere-compiler-{zkvm} (feature cli)
│       ├── platform/              # ere-platform-{zkvm}
│       ├── prover/                # ere-prover-{zkvm}, with the bin ere-server-{zkvm} (feature server)
│       ├── verifier/              # ere-verifier-{zkvm}
│       └── cluster-client/        # ere-cluster-client-zisk, ZisK only
│
├── docker/                        # Dockerfile used by ere-dockerized
│   └── {zkvm}/
│       ├── Dockerfile.compiler    # ere-compiler-{zkvm}
│       └── Dockerfile.server      # ere-server-{zkvm}
│
├── bindings/                      # C, Go and Rust bindings of the verifiers
├── scripts/                       # Setup scripts per zkVM
└── tests/                         # Guest programs per zkVM for integration test
```

## Contributing

PRs and issues are welcome!

## Disclaimer

zkVMs evolve quickly; expect breaking changes. Although the API is generic, its primary target is **zkEVMs**, which may for example, guide the default set of precompiles.

## License

Licensed under either of

* MIT license (LICENSE‑MIT or [http://opensource.org/licenses/MIT](http://opensource.org/licenses/MIT))
* Apache License, Version 2.0 (LICENSE‑APACHE or [http://www.apache.org/licenses/LICENSE-2.0](http://www.apache.org/licenses/LICENSE-2.0))

at your option.
