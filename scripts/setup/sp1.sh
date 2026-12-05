#!/bin/bash
# Sets up Ubuntu 24.04 for the SP1 crates of Ere.
#
# `sp1.sh deps` installs the system packages and the Rust toolchain that build the crates.
# `sp1.sh sdk` installs the SDK that builds guest programs.
# With `CUDA` set, `sdk` also installs `sp1-gpu-server`.
set -eo pipefail

RUST_TOOLCHAIN_VERSION="1.91.1"
# Keep in sync with the SP1 version in the workspace `Cargo.toml`.
SP1_VERSION="v6.10.0"

# Runs a command as root.
as_root() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@"
    else
        sudo "$@"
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
        libprotobuf-dev

    if ! command -v rustup > /dev/null; then
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none
        . "${CARGO_HOME:-${HOME}/.cargo}/env"
    fi
    rustup toolchain install "${RUST_TOOLCHAIN_VERSION}" --profile minimal --component clippy,rustfmt
    rustup default "${RUST_TOOLCHAIN_VERSION}"
}

install_sdk() {
    export SP1_DIR="${HOME}/.sp1"
    curl -fL https://sp1up.succinct.xyz | bash
    export PATH="${SP1_DIR}/bin:${PATH}"
    # `sp1up` reads `GITHUB_TOKEN` to stay below the rate limit of the GitHub API.
    sp1up -v "${SP1_VERSION}"
    cargo prove --version
    rustup toolchain list | grep -q succinct
    # The archive of the guest toolchain is not used after the installation.
    rm "${SP1_DIR:?}"/*.tar.gz

    # `sp1-gpu-server` supports the CUDA compute capabilities 80, 86, 89, 90, 100 and 120.
    if [ -n "${CUDA}" ]; then
        curl -fL "https://github.com/succinctlabs/sp1/releases/download/${SP1_VERSION}/sp1_gpu_server_${SP1_VERSION}_x86_64.tar.gz" \
            | tar -xzf - -C "${SP1_DIR}/bin"
    fi

    add_path "${SP1_DIR}/bin"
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
