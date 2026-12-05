#!/bin/bash
# Sets up Ubuntu 24.04 for the OpenVM crates of Ere.
#
# `openvm.sh deps` installs the system packages and the Rust toolchain that build the crates.
# `openvm.sh sdk` installs the SDK that builds guest programs.
set -eo pipefail

RUST_TOOLCHAIN_VERSION="1.91.1"
# `openvm-build` defaults to `openvm-1.94.1`, which is too old for guests that
# need Rust 1.96. Keep in sync with `OPENVM_RUST_TOOLCHAIN` in
# `docker/openvm/Dockerfile.compiler`.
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
    # The OpenVM build scripts start `cargo build` in the OpenVM checkout. The cargo
    # configuration of that checkout makes cargo fetch with the `git` command.
    as_root apt-get update
    as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        build-essential \
        cmake \
        curl \
        git \
        ca-certificates

    # `rvr` compiles guest programs with clang and lld. Ubuntu 24.04 ships
    # clang-18 while rvr requires 19 or newer, so clang-22, rvr's own default,
    # comes from apt.llvm.org.
    as_root curl -fsSL https://apt.llvm.org/llvm-snapshot.gpg.key -o /etc/apt/trusted.gpg.d/apt.llvm.org.asc
    echo "deb https://apt.llvm.org/noble/ llvm-toolchain-noble-22 main" | as_root tee /etc/apt/sources.list.d/llvm-22.list > /dev/null
    for attempt in $(seq 10); do
        as_root apt-get update \
            && as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends clang-22 lld-22 \
            && break
        [ "${attempt}" -lt 10 ] || exit 1
        sleep 15
    done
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
    rustup toolchain install "${RUST_TOOLCHAIN_VERSION}" --profile minimal --component clippy
    rustup default "${RUST_TOOLCHAIN_VERSION}"

    # Lets rvr reuse a compiled guest artifact across proofs instead of rebuilding
    # it on every call.
    set_env OPENVM_RVR_NATIVE_CACHE_DIR "${HOME}/.openvm/cache"
}

install_sdk() {
    # Add nightly toolchain to provide cargo fallback for openvm toolchain
    rustup toolchain install nightly --profile minimal

    # These are the steps of `cargo openvm toolchain install`, according to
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

    # Makes `openvm-build` compile guest programs with this toolchain.
    set_env OPENVM_RUST_TOOLCHAIN "${OPENVM_TOOLCHAIN_VERSION}"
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
