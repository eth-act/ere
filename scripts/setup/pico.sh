#!/bin/bash
# Sets up Ubuntu 24.04 for the Pico crates of Ere.
#
# `pico.sh deps` installs the system packages and the Rust toolchain that build the crates.
# `pico.sh sdk` installs the SDK that builds guest programs.
# With `CUDA` set, `deps` also installs the packages that the `cuda` feature needs.
set -eo pipefail

# Pico pins this toolchain in https://github.com/brevis-network/pico/blob/v3.1.5/rust-toolchain
# The guest toolchain links its `rust-src` for `-Z build-std`.
RUST_TOOLCHAIN_VERSION="nightly-2026-09-27"
# Keep in sync with the Pico version in the workspace `Cargo.toml`.
PICO_VERSION="v3.1.5"

# Runs a command as root.
as_root() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@"
    else
        sudo "$@"
    fi
}

install_deps() {
    as_root apt-get update
    as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        build-essential \
        clang \
        cmake \
        pkg-config \
        curl \
        wget \
        git \
        jq \
        tar \
        unzip \
        ca-certificates \
        openssl \
        libssl-dev \
        protobuf-compiler

    # Under CUDA, `pico-gpu-api` compiles with `-ccbin=/usr/bin/g++-11`, `distributed-vm`'s
    # protos import the well-known types that `libprotobuf-dev` ships, and `ere-prover-pico/cuda`
    # builds GMP (needs `m4`) and links tcmalloc.
    if [ -n "${CUDA}" ]; then
        as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
            g++-11 \
            libprotobuf-dev \
            m4 \
            libgoogle-perftools-dev
    fi

    if ! command -v rustup > /dev/null; then
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none
        . "${CARGO_HOME:-${HOME}/.cargo}/env"
    fi
    rustup toolchain install "${RUST_TOOLCHAIN_VERSION}" --profile minimal --component clippy
    rustup default "${RUST_TOOLCHAIN_VERSION}"
}

install_sdk() {
    # Add nightly toolchain to provide cargo fallback for stock compilation
    rustup toolchain install nightly --profile minimal

    rustup toolchain install "${RUST_TOOLCHAIN_VERSION}" --profile minimal --component rust-src
    # `cargo-pico` links `pico-vm`, so it builds with the toolchain that Pico pins.
    cargo "+${RUST_TOOLCHAIN_VERSION}" install --locked --git https://github.com/brevis-network/pico --tag "${PICO_VERSION}" pico-cli
    cargo "+${RUST_TOOLCHAIN_VERSION}" pico --version
    cargo "+${RUST_TOOLCHAIN_VERSION}" pico install
    rustup run pico rustc --print target-list | grep -q '^riscv64im-pico-zkvm-elf$'
    # The archive of the guest toolchain is not used after the installation. A second run
    # downloads no archive.
    rm -f "${HOME:?}"/.pico/*.tar.gz
}

case "$1" in
    deps)
        install_deps
        ;;
    sdk)
        install_sdk
        ;;
    *)
        echo "Usage: $0 <deps|sdk>" >&2
        exit 1
        ;;
esac
