#!/bin/bash
# Sets up Ubuntu 24.04 for the ZisK crates of Ere.
#
# `zisk.sh deps` installs the system packages and the Rust toolchain that build the crates.
# `zisk.sh sdk` installs the SDK that builds guest programs.
# With `CUDA` set, `sdk` installs the binaries with CUDA support.
set -eo pipefail

RUST_TOOLCHAIN_VERSION="1.96.0"
# Keep in sync with the ZisK version in the workspace `Cargo.toml`.
ZISK_VERSION="1.4.0-alpha"

# Runs a command as root.
as_root() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@"
    else
        sudo "$@"
    fi
}

# Sets an environment variable for the next steps of a GitHub Actions job.
# In other environments, the caller must set it.
set_env() {
    if [ -n "${GITHUB_ENV}" ]; then
        echo "$1=$2" >> "${GITHUB_ENV}"
    else
        echo "Set the environment variable $1=$2"
    fi
}

# Adds a directory to `PATH` for the next steps of a GitHub Actions job.
# In other environments, the caller must add it.
add_path() {
    if [ -n "${GITHUB_PATH}" ]; then
        echo "$1" >> "${GITHUB_PATH}"
    else
        echo "Add $1 to PATH"
    fi
}

install_deps() {
    # The ZisK packages are a subset of
    # https://0xpolygonhermez.github.io/zisk/getting_started/installation.html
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
        protobuf-compiler \
        xz-utils \
        libomp-dev \
        libgmp-dev \
        nlohmann-json3-dev \
        libsodium-dev \
        nasm \
        libopenmpi-dev \
        openmpi-bin \
        openmpi-common \
        libclang-dev \
        libprotobuf-dev \
        gcc-riscv64-unknown-elf

    if ! command -v rustup > /dev/null; then
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none
        . "${CARGO_HOME:-${HOME}/.cargo}/env"
    fi
    rustup toolchain install "${RUST_TOOLCHAIN_VERSION}" --profile minimal --component clippy,rustfmt
    rustup default "${RUST_TOOLCHAIN_VERSION}"
}

install_sdk() {
    # Add nightly toolchain to provide cargo fallback for zisk toolchain
    rustup toolchain install nightly --profile minimal

    # `ziskup` installs to `${XDG_CONFIG_HOME}/.zisk` when that variable is set, but the ZisK
    # crates read `${HOME}/.zisk`.
    export ZISK_DIR="${HOME}/.zisk"
    export ZISK_VERSION
    # `USE_GPU` selects the binaries with CUDA support. `SETUP_KEY=none` installs no proving
    # key, because the prover downloads it at run time.
    export USE_GPU=$([ -n "${CUDA}" ] && echo true || echo false)
    export SETUP_KEY=none
    curl -fsSL "https://raw.githubusercontent.com/0xPolygonHermez/zisk/v${ZISK_VERSION}/ziskup/ziskup" | bash
    "${ZISK_DIR}/bin/cargo-zisk" --version

    add_path "${ZISK_DIR}/bin"
    # Makes the prover build the ASM services from the SDK.
    set_env ZISK_USE_INSTALLED 1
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
