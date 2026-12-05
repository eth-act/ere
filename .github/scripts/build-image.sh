#!/bin/bash

set -euo pipefail

# Default values
ZKVM=""
IMAGE_TAG=""
IMAGE_REGISTRY=""
BUILD_SDK=false
BUILD_COMPILER=false
BUILD_SERVER=false
CUDA=false
CUDA_ARCHS=""
RUSTFLAGS=""
GITHUB_TOKEN="${GITHUB_TOKEN:-}"

usage() {
    echo "Usage: $0 --zkvm <zkvm> --tag <tag> [--sdk] [--compiler] [--server] [--registry <registry>] [--cuda] [--cuda-archs <archs>] [--rustflags <flags>]"
    echo ""
    echo "Required:"
    echo "  --zkvm <zkvm>            zkVM to build for (e.g., zisk, sp1, openvm)"
    echo "  --tag <tag>              Image tag (e.g., 0.1.3, a8d7bc0, local, local-cuda)"
    echo ""
    echo "Image types (at least one required):"
    echo "  --sdk                    Build the SDK image, where the tests of the zkVM crates run"
    echo "  --compiler               Build the compiler image"
    echo "  --server                 Build the server image"
    echo ""
    echo "Optional:"
    echo "  --registry <registry>    Registry prefix (e.g., ghcr.io/eth-act/ere)"
    echo "  --cuda                   Enable CUDA support"
    echo "  --cuda-archs <archs>     Set CUDA architectures (comma-separated, e.g., 89,120). Implies --cuda."
    echo "  --rustflags <flags>      Pass RUSTFLAGS to build"
    exit 1
}

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --zkvm)
            ZKVM="$2"
            shift 2
            ;;
        --tag)
            IMAGE_TAG="$2"
            shift 2
            ;;
        --registry)
            IMAGE_REGISTRY="$2"
            shift 2
            ;;
        --sdk)
            BUILD_SDK=true
            shift
            ;;
        --compiler)
            BUILD_COMPILER=true
            shift
            ;;
        --server)
            BUILD_SERVER=true
            shift
            ;;
        --cuda)
            CUDA=true
            shift
            ;;
        --cuda-archs)
            CUDA_ARCHS="$2"
            CUDA=true
            shift 2
            ;;
        --rustflags)
            RUSTFLAGS="$2"
            shift 2
            ;;
        --help|-h)
            usage
            ;;
        *)
            echo "Unknown option: $1"
            usage
            ;;
    esac
done

# Validate required arguments
if [ -z "$ZKVM" ]; then
    echo "Error: --zkvm is required"
    usage
fi

if [ -z "$IMAGE_TAG" ]; then
    echo "Error: --tag is required"
    usage
fi

if [ "$BUILD_SDK" = false ] && [ "$BUILD_COMPILER" = false ] && [ "$BUILD_SERVER" = false ]; then
    echo "Error: At least one of --sdk, --compiler, --server is required"
    usage
fi

# Format image prefix
if [ -n "$IMAGE_REGISTRY" ]; then
    # Remove trailing slash if present
    IMAGE_REGISTRY="${IMAGE_REGISTRY%/}"
    IMAGE_PREFIX="${IMAGE_REGISTRY}/"
else
    IMAGE_PREFIX=""
fi

# Format image

SDK_ZKVM_IMAGE="${IMAGE_PREFIX}ere-sdk-${ZKVM}:${IMAGE_TAG}"
COMPILER_ZKVM_IMAGE="${IMAGE_PREFIX}ere-compiler-${ZKVM}:${IMAGE_TAG}"
SERVER_ZKVM_IMAGE="${IMAGE_PREFIX}ere-server-${ZKVM}:${IMAGE_TAG}"

# Prepare build arguments

COMPILER_ZKVM_BUILD_ARGS=()
SERVER_ZKVM_BUILD_ARGS=()

if [ "$CUDA" = true ]; then
    SERVER_ZKVM_BUILD_ARGS+=(--build-arg "CUDA=1")
fi

# Default CUDA_ARCHS when --cuda is set but --cuda-archs not specified
if [ "$CUDA" = true ] && [ -z "$CUDA_ARCHS" ]; then
    CUDA_ARCHS="80,86,89,90,100,120" # Default: RTX 30/40/50, Ampere/Hopper/Blackwell Datacenter
fi

# Per-zkVM CUDA architecture translation
if [ "$CUDA" = true ] && [ -n "$CUDA_ARCHS" ]; then
    case "$ZKVM" in
        openvm|pico)
            SERVER_ZKVM_BUILD_ARGS+=(--build-arg "CUDA_ARCH=$CUDA_ARCHS")
            ;;
        zisk)
            SERVER_ZKVM_BUILD_ARGS+=(--build-arg "CUDA_ARCHS=$CUDA_ARCHS")
            ;;
        *)
            ;;
    esac
fi

if [ -n "$RUSTFLAGS" ]; then
    SERVER_ZKVM_BUILD_ARGS+=(--build-arg "RUSTFLAGS=$RUSTFLAGS")
fi

# Pass GITHUB_TOKEN to prevent sp1up hit github rate limits
if [ -n "$GITHUB_TOKEN" ] && [ "$ZKVM" = "sp1" ]; then
    COMPILER_ZKVM_BUILD_ARGS+=(--secret id=github_token,env=GITHUB_TOKEN)
    SERVER_ZKVM_BUILD_ARGS+=(--secret id=github_token,env=GITHUB_TOKEN)
fi

# Build images

if [ "$BUILD_SDK" = true ]; then
    echo "Building zkvm sdk image: $SDK_ZKVM_IMAGE"
    docker build \
        --file "docker/${ZKVM}/Dockerfile.server" \
        --target sdk_stage \
        --tag "$SDK_ZKVM_IMAGE" \
        "${SERVER_ZKVM_BUILD_ARGS[@]}" \
        .
fi

if [ "$BUILD_COMPILER" = true ]; then
    echo "Building zkvm compiler image: $COMPILER_ZKVM_IMAGE"
    docker build \
        --file "docker/${ZKVM}/Dockerfile.compiler" \
        --tag "$COMPILER_ZKVM_IMAGE" \
        "${COMPILER_ZKVM_BUILD_ARGS[@]}" \
        .
fi

if [ "$BUILD_SERVER" = true ]; then
    echo "Building zkvm server image: $SERVER_ZKVM_IMAGE"
    docker build \
        --file "docker/${ZKVM}/Dockerfile.server" \
        --tag "$SERVER_ZKVM_IMAGE" \
        "${SERVER_ZKVM_BUILD_ARGS[@]}" \
        .
fi

echo "Build complete!"
