#!/bin/bash
# Sets up Ubuntu 24.04 for the OpenVM crates of Ere.
#
# `openvm.sh deps` installs the system packages and the Rust toolchain that build the crates.
# `openvm.sh sdk` installs the Rust toolchains that build guest programs.
set -eo pipefail

# Rust toolchain that builds the OpenVM crates.
RUST_TOOLCHAIN_VERSION="1.91.1"

# `openvm-build` defaults to `openvm-1.94.1`, which is too old for guests that
# need Rust 1.96. Keep in sync with `DEFAULT_TOOLCHAIN` in
# `zkvms/openvm/compiler/src/rust_rv64ima_customized.rs`.
OPENVM_TOOLCHAIN_VERSION="openvm-1.97.1"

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
        gnupg \
        lsb-release \
        software-properties-common

    # `rvr` compiles guest programs with clang and lld. Ubuntu 24.04 ships
    # clang-18 while rvr requires 19 or newer, so clang-22, rvr's own default,
    # comes from apt.llvm.org.
    curl -fsSL https://apt.llvm.org/llvm.sh -o /tmp/llvm.sh
    for attempt in $(seq 10); do
        as_root bash /tmp/llvm.sh 22 && break
        [ "${attempt}" -lt 10 ] || exit 1
        sleep 15
    done
    rm /tmp/llvm.sh
    as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends lld-22
    # rvr probes for a bare `lld`/`ld.lld`, and clang's `-fuse-ld=` only accepts
    # `lld` or an absolute path, so the versioned packages need plain aliases.
    as_root ln -sf /usr/bin/lld-22 /usr/bin/lld
    as_root ln -sf /usr/bin/ld.lld-22 /usr/bin/ld.lld
    # bindgen loads the newest libclang but probes the bare `clang` for builtin
    # include paths, and that version skew breaks freestanding guest builds.
    as_root ln -sf /usr/bin/clang-22 /usr/bin/clang

    if ! command -v rustup > /dev/null; then
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none
        . "${CARGO_HOME:-${HOME}/.cargo}/env"
    fi
    rustup toolchain install "${RUST_TOOLCHAIN_VERSION}" --profile minimal --component clippy,rustfmt
    rustup default "${RUST_TOOLCHAIN_VERSION}"

    # Keeps mcl symbols private to each rvr library, because shared ones crash the
    # process when a library unloads. Remove once OpenVM does this itself.
    set_env LDFLAGS "-Wl,--exclude-libs,librvr_openvm_ext_pairing_ffi.a"
    # `OPENVM_RVR_NATIVE_CACHE_DIR` lets rvr reuse a compiled guest artifact across
    # proofs instead of rebuilding it on every call.
    set_env OPENVM_RVR_NATIVE_CACHE_DIR "${HOME}/.openvm/cache"
}

install_sdk() {
    # Add nightly toolchain to provide cargo fallback for openvm toolchain
    rustup toolchain install nightly --profile minimal

    # Install the customized Rust toolchain providing the built-in guest target
    # `riscv64im-unknown-openvm-elf`, and link it into rustup. These are the steps of
    # `cargo openvm toolchain install`, according to
    # https://github.com/openvm-org/openvm/blob/v2.x.0-preview.2/crates/cli/src/commands/toolchain.rs
    local host toolchain_dir
    host="$(rustup show | sed -n 's/^Default host: //p')"
    toolchain_dir="${HOME}/.openvm/toolchains/${OPENVM_TOOLCHAIN_VERSION}"
    if [ ! -d "${toolchain_dir}" ]; then
        mkdir -p "${toolchain_dir}"
        curl -fsSL "https://github.com/openvm-org/rust/releases/download/${OPENVM_TOOLCHAIN_VERSION}/rust-toolchain-${host}.tar.gz" \
            | tar -xzf - --no-same-owner -C "${toolchain_dir}"
    fi
    rustup toolchain link "${OPENVM_TOOLCHAIN_VERSION}" "${toolchain_dir}"
    rustup run "${OPENVM_TOOLCHAIN_VERSION}" rustc --print target-list | grep -q '^riscv64im-unknown-openvm-elf$'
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
