#!/bin/bash
# Builds llama.cpp's llama-server as one self-contained binary (Metal shaders
# built in, no Homebrew libraries) for Utter's smart formatting. Tauri ships it
# inside Utter.app next to the main binary. build.rs runs this when the binary
# is missing; run it by hand to update llama.cpp (change TAG, delete the old binary).
set -euo pipefail

TAG=b12399
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ARCH="$(uname -m)"; [ "$ARCH" = arm64 ] && ARCH=aarch64
OUT="$ROOT/src-tauri/binaries/llama-server-$ARCH-apple-darwin"
WORK="$ROOT/src-tauri/target/llama.cpp-$TAG"

if [ ! -d "$WORK" ]; then
  git clone --quiet --depth 1 --branch "$TAG" https://github.com/ggml-org/llama.cpp.git "$WORK"
fi

# Same SDK as the rest of the build (see "Build notes" in the README).
SYSROOT=()
[ -n "${SDKROOT:-}" ] && SYSROOT=(-DCMAKE_OSX_SYSROOT="$SDKROOT")

cmake -S "$WORK" -B "$WORK/build" "${SYSROOT[@]}" \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_OSX_DEPLOYMENT_TARGET=14.0 \
  -DBUILD_SHARED_LIBS=OFF \
  -DGGML_METAL=ON -DGGML_METAL_EMBED_LIBRARY=ON \
  -DGGML_NATIVE=OFF \
  -DLLAMA_CURL=OFF -DLLAMA_OPENSSL=OFF \
  -DLLAMA_BUILD_UI=OFF -DLLAMA_USE_PREBUILT_UI=OFF \
  -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_SERVER=ON \
  > "$WORK/cmake.log"
cmake --build "$WORK/build" --target llama-server -j "$(sysctl -n hw.ncpu)" > "$WORK/build.log"

mkdir -p "$(dirname "$OUT")"
cp "$WORK/build/bin/llama-server" "$OUT"
strip -x "$OUT"
echo "Built $OUT"
