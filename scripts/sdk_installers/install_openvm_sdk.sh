#!/bin/bash
set -eo pipefail

# --- Utility functions (duplicated) ---
# Checks if a tool is installed and available in PATH.
is_tool_installed() {
    command -v "$1" &> /dev/null
}

# Ensures a tool is installed. Exits with an error if not.
ensure_tool_installed() {
    local tool_name="$1"
    local purpose_message="$2"
    if ! is_tool_installed "${tool_name}"; then
        echo "Error: Required tool '${tool_name}' could not be found." >&2
        if [ -n "${purpose_message}" ]; then
            echo "       It is needed ${purpose_message}." >&2
        fi
        echo "       Please install it first and ensure it is in your PATH." >&2
        exit 1
    fi
}
# --- End of Utility functions ---

echo "Installing OpenVM Toolchain..."

ensure_tool_installed "rustup" "to manage Rust toolchains"
ensure_tool_installed "curl" "to download the OpenVM Rust toolchain"

# `openvm-build` defaults to `openvm-1.94.1`, which is too old for guests that
# need Rust 1.96. Keep in sync with `DEFAULT_TOOLCHAIN` in
# `zkvms/openvm/compiler/src/rust_rv64ima_customized.rs`.
OPENVM_TOOLCHAIN_VERSION="openvm-1.97.1"

# Install the customized Rust toolchain providing the built-in guest target
# `riscv64im-unknown-openvm-elf`, and link it into rustup. These are the steps of
# `cargo openvm toolchain install`, according to
# https://github.com/openvm-org/openvm/blob/v2.x.0-preview.2/crates/cli/src/commands/toolchain.rs
echo "Installing OpenVM Rust toolchain (${OPENVM_TOOLCHAIN_VERSION})..."
HOST="$(rustup show | sed -n 's/^Default host: //p')"
TOOLCHAIN_DIR="${HOME}/.openvm/toolchains/${OPENVM_TOOLCHAIN_VERSION}"
if [ ! -d "${TOOLCHAIN_DIR}" ]; then
    mkdir -p "${TOOLCHAIN_DIR}"
    curl -fsSL "https://github.com/openvm-org/rust/releases/download/${OPENVM_TOOLCHAIN_VERSION}/rust-toolchain-${HOST}.tar.gz" \
        | tar -xzf - --no-same-owner -C "${TOOLCHAIN_DIR}"
fi
rustup toolchain link "${OPENVM_TOOLCHAIN_VERSION}" "${TOOLCHAIN_DIR}"

# Verify the guest toolchain installation
echo "Verifying OpenVM Rust toolchain installation..."
if rustup run "${OPENVM_TOOLCHAIN_VERSION}" rustc --print target-list | grep -q '^riscv64im-unknown-openvm-elf$'; then
    echo "OpenVM Rust toolchain installation verified successfully."
else
    echo "Error: the '${OPENVM_TOOLCHAIN_VERSION}' toolchain does not provide target 'riscv64im-unknown-openvm-elf'." >&2
    exit 1
fi
