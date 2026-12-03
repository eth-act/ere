#!/bin/bash
#
# Build the ere-verifier-c static library for one target. When an archive path
# is given, package the library together with the generated header into that
# tar.gz. Needs cargo-zigbuild and a zig toolchain. Other language bindings
# reuse this script to produce their static library.
#
# The library links the dispatcher of ere-verifier-c and one static library of
# the verifier of each zkVM. Each verifier builds from the workspace of its
# zkVM, so each one has its own copy of std and of its dependencies. Only the
# API of ere_verifier.h stays global.

set -euo pipefail

usage() {
    echo "usage: build.sh <target-triple> [archive-path]" >&2
    exit 1
}

[ $# -ge 1 ] || usage
TARGET="$1"
ARCHIVE="${2:-}"

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
LIB="libere_verifier_c.a"

# The zkVM name of each verifier, as the dispatcher table in bindings/c/src/lib.rs
# names it, and the workspace that builds the verifier.
VERIFIERS=(
    "openvm $REPO/zkvms/openvm"
    "sp1 $REPO/zkvms/sp1"
    "zisk $REPO/zkvms/zisk"
    "lambdavm $REPO/zkvms/lambdavm"
    "pico $REPO/zkvms/pico"
)

WORKSPACE="$(mktemp -d)"
trap 'rm -rf "$WORKSPACE"' EXIT

# The generated header names the API to keep.
api_symbols() {
    grep -oE '\bere_[a-z0-9_]+\(' "$REPO/bindings/c/build/ere_verifier.h" | tr -d '(' | sort -u
}

# The exports that ere_verifier_core::export_c_verifier! gives for one zkVM.
verifier_symbols() {
    printf "ere_verifier_$1_%s\n" new verify free bytes_free
}

# Global symbols as plain C names.
exported_symbols() {
    "$1" --defined-only --extern-only "$2" \
        | awk '$1 ~ /^[0-9a-f]+$/ && $NF !~ /^DW\.ref\./ && $NF != "_ere_verifier_rust_eh_personality" { sub(/^_/, "", $NF); print $NF }' \
        | sort -u
}

assert_exports_match_api() {
    local api
    api="$(api_symbols)"
    if [ "$1" != "$api" ]; then
        echo "$LIB does not export exactly the API of ere_verifier.h" >&2
        diff <(echo "$api") <(echo "$1") >&2 || true
        exit 1
    fi
}

elf_tool() {
    local name="$1"
    local prefix="${TARGET%%-*}-linux-gnu-"

    if command -v "$prefix$name" > /dev/null; then
        echo "$prefix$name"
    elif [ "$(uname -m)" = "${TARGET%%-*}" ]; then
        echo "$name"
    else
        echo "build.sh needs $prefix$name to localize the symbols of $TARGET" >&2
        exit 1
    fi
}

# Links one Rust static library into one object, in which only the given
# symbols stay global. The bundled Rust runtime then cannot collide with another
# copy or with the runtime of a Rust consumer.
localize_elf_library() {
    local name="$1" library="$2" output="$3"
    shift 3
    local ld objcopy
    ld="$(elf_tool ld)"
    objcopy="$(elf_tool objcopy)"

    local -a roots=() keep=()
    for symbol in "$@"; do
        roots+=(-u "$symbol")
        keep+=(--keep-global-symbol="$symbol")
    done
    "$ld" -r --gc-sections "${roots[@]}" --whole-archive "$library" --no-whole-archive -o "$WORKSPACE/$name.merged.o"
    # The archiver cannot read the merged bitcode.
    # --strip-unneeded drops unused imports, which break consumers that import them weakly.
    # Each copy keeps its own personality anchor under its own name. A local anchor
    # under the shared name crashes the first caught panic.
    "$objcopy" "${keep[@]}" \
        --strip-unneeded \
        --remove-section=.llvmbc \
        --remove-section=.llvmcmd \
        --redefine-sym "DW.ref.rust_eh_personality=DW.ref.rust_eh_personality.$name" \
        --localize-symbol "DW.ref.rust_eh_personality.$name" \
        "$WORKSPACE/$name.merged.o" "$output"
}

merge_elf_libraries() {
    local ld objcopy ar nm
    ld="$(elf_tool ld)"
    objcopy="$(elf_tool objcopy)"
    ar="$(elf_tool ar)"
    nm="$(elf_tool nm)"

    local -a objects=() keep=()
    # shellcheck disable=SC2046
    localize_elf_library dispatcher "$WORKSPACE/dispatcher.a" "$WORKSPACE/dispatcher.o" $(api_symbols)
    objects+=("$WORKSPACE/dispatcher.o")
    for verifier in "${VERIFIERS[@]}"; do
        read -r zkvm _ <<< "$verifier"
        # shellcheck disable=SC2046
        localize_elf_library "$zkvm" "$WORKSPACE/$zkvm.a" "$WORKSPACE/$zkvm.o" $(verifier_symbols "$zkvm")
        objects+=("$WORKSPACE/$zkvm.o")
    done

    "$ld" -r "${objects[@]}" -o "$WORKSPACE/all.o"
    while read -r symbol; do keep+=(--keep-global-symbol="$symbol"); done < <(api_symbols)
    "$objcopy" "${keep[@]}" --strip-unneeded "$WORKSPACE/all.o" "$WORKSPACE/final.o"
    "$ar" crs "$WORKSPACE/$LIB" "$WORKSPACE/final.o"

    assert_exports_match_api "$(exported_symbols "$nm" "$WORKSPACE/$LIB")"
}

# Links one Rust static library into one object, in which only the symbols in
# the given list stay global. A partial link loads almost nothing of an archive,
# so pass the members.
localize_macho_library() {
    local name="$1" library="$2" output="$3" exported="$4"
    # The extraction keeps only one of two members that have the same name.
    if [ -n "$(ar t "$library" | sort | uniq -d)" ]; then
        echo "$library has two members with the same name" >&2
        exit 1
    fi
    mkdir -p "$WORKSPACE/$name.objects"
    (cd "$WORKSPACE/$name.objects" && ar x "$library")
    ld -arch arm64 -platform_version macos "$MACOSX_DEPLOYMENT_TARGET" "$(xcrun --show-sdk-version)" \
        -r "$WORKSPACE/$name.objects"/*.o \
        -exported_symbols_list "$exported" -o "$output"
}

merge_macho_libraries() {
    local nm objcopy
    # The LLVM of Xcode is too old to read the bitcode that rust embeds.
    nm="$(find "$(rustc --print sysroot)" -name llvm-nm -type f | head -1)"
    if [ -z "$nm" ]; then
        echo "build.sh needs the llvm-tools component of the rust toolchain" >&2
        exit 1
    fi
    objcopy="$(dirname "$nm")/llvm-objcopy"

    local -a objects=()
    api_symbols | sed 's/^/_/' > "$WORKSPACE/api.txt"
    # The unwind tables reach the personality only through an external symbol, and one
    # Mach-O image can name at most three personalities. All copies come from one
    # toolchain, so they use the personality of the dispatcher.
    { cat "$WORKSPACE/api.txt"; echo _rust_eh_personality; } > "$WORKSPACE/final.txt"
    localize_macho_library dispatcher "$WORKSPACE/dispatcher.a" "$WORKSPACE/dispatcher.o" "$WORKSPACE/final.txt"
    objects+=("$WORKSPACE/dispatcher.o")
    for verifier in "${VERIFIERS[@]}"; do
        read -r zkvm _ <<< "$verifier"
        verifier_symbols "$zkvm" | sed 's/^/_/' > "$WORKSPACE/$zkvm.txt"
        localize_macho_library "$zkvm" "$WORKSPACE/$zkvm.a" "$WORKSPACE/$zkvm.o" "$WORKSPACE/$zkvm.txt"
        objects+=("$WORKSPACE/$zkvm.o")
    done

    ld -arch arm64 -platform_version macos "$MACOSX_DEPLOYMENT_TARGET" "$(xcrun --show-sdk-version)" \
        -r "${objects[@]}" \
        -exported_symbols_list "$WORKSPACE/final.txt" -o "$WORKSPACE/merged.o"
    # The std of a Rust consumer defines the same symbol.
    "$objcopy" --redefine-sym _rust_eh_personality=_ere_verifier_rust_eh_personality \
        "$WORKSPACE/merged.o" "$WORKSPACE/final.o"
    libtool -static -o "$WORKSPACE/$LIB" "$WORKSPACE/final.o"

    assert_exports_match_api "$(exported_symbols "$nm" "$WORKSPACE/$LIB")"
    if "$nm" --undefined-only "$WORKSPACE/$LIB" | grep -q rust_eh_personality; then
        echo "$LIB has a personality reference that no copy resolves" >&2
        exit 1
    fi
}

# Linux gnu targets pin a glibc 2.17 floor so the archive references widely
# available symbols. macOS targets pin the macOS version of the Rust target,
# because zig compiles C code for a later version by default. Other targets
# build as given.
case "$TARGET" in
    *-unknown-linux-gnu) ZIGBUILD_TARGET="$TARGET.2.17" ;;
    *-apple-darwin)      ZIGBUILD_TARGET="$TARGET"; export MACOSX_DEPLOYMENT_TARGET=11.0 ;;
    *)                   ZIGBUILD_TARGET="$TARGET" ;;
esac

rustup target add "$TARGET" >/dev/null 2>&1 || true

# The work happens on copies, so a failed run leaves the build output untouched.
cargo zigbuild --release --locked --manifest-path "$REPO/Cargo.toml" --target "$ZIGBUILD_TARGET" -p ere-verifier-c
cp "$REPO/target/$TARGET/release/$LIB" "$WORKSPACE/dispatcher.a"
for verifier in "${VERIFIERS[@]}"; do
    read -r zkvm workspace <<< "$verifier"
    cargo-zigbuild rustc --release --locked --manifest-path "$workspace/Cargo.toml" --target "$ZIGBUILD_TARGET" \
        -p "ere-verifier-$zkvm" --crate-type staticlib
    cp "$workspace/target/$TARGET/release/libere_verifier_$zkvm.a" "$WORKSPACE/$zkvm.a"
done

case "$TARGET" in
    aarch64-apple-darwin) merge_macho_libraries ;;
    *-apple-darwin)       echo "build.sh merges arm64 macOS only, not $TARGET" >&2; exit 1 ;;
    *)                    merge_elf_libraries ;;
esac
# Cargo makes this path a hard link to its own output. A copy onto the link
# changes that output, and the next run then merges each verifier again.
rm -f "$REPO/target/$TARGET/release/$LIB"
cp "$WORKSPACE/$LIB" "$REPO/target/$TARGET/release/$LIB"

if [ -n "$ARCHIVE" ]; then
    mkdir -p "$(dirname "$ARCHIVE")"
    tar -czf "$ARCHIVE" \
        -C "$REPO/target/$TARGET/release" "$LIB" \
        -C "$REPO/bindings/c/build" ere_verifier.h
fi
