#!/bin/bash
# Sets up Ubuntu 24.04 for the LambdaVM crates of Ere.
#
# `lambdavm.sh deps` installs the system packages and the Rust toolchain that build the crates.
# `lambdavm.sh sdk` installs the Rust toolchains that build guest programs.
set -eo pipefail

# Rust toolchain that builds the LambdaVM crates, according to
# https://github.com/yetanotherco/lambda_vm/blob/v0.1.0/rust-toolchain.toml
RUST_TOOLCHAIN_VERSION="1.94.0"

# LambdaVM has no CLI, Ere links the LambdaVM crates directly. Guest programs
# are built with this nightly toolchain and `-Z build-std`, which needs
# `rust-src`, according to https://github.com/yetanotherco/lambda_vm/blob/v0.1.0/Makefile#L201
LAMBDAVM_TOOLCHAIN_VERSION="nightly-2026-02-01"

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

    if ! command -v rustup > /dev/null; then
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none
        . "${CARGO_HOME:-${HOME}/.cargo}/env"
    fi
    rustup toolchain install "${RUST_TOOLCHAIN_VERSION}" --profile minimal --component clippy,rustfmt
    rustup default "${RUST_TOOLCHAIN_VERSION}"
}

install_sdk() {
    # Add nightly toolchain to provide cargo fallback for stock compilation
    rustup toolchain install nightly --profile minimal

    rustup toolchain install "${LAMBDAVM_TOOLCHAIN_VERSION}" --profile minimal --component rust-src
    rustup run "${LAMBDAVM_TOOLCHAIN_VERSION}" rustc --version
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
