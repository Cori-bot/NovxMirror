#!/usr/bin/env bash
# Compile uxplay-core.dylib on macOS (arm64, x86_64, or universal2) with
# Release optimization and NO_MARCH_NATIVE=ON.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SRC="$REPO/third_party/uxplay"
ARCH="${ARCH:-$(uname -m)}"
BUILD="$SRC/build-$ARCH"
OUT_DIR="$REPO/src-tauri/resources/bin"

FRAMEWORK="/Library/Frameworks/GStreamer.framework"
if [ -d "$FRAMEWORK/Versions/1.0/lib/pkgconfig" ]; then
  export PKG_CONFIG_PATH="$FRAMEWORK/Versions/1.0/lib/pkgconfig:/opt/homebrew/lib/pkgconfig:/opt/homebrew/opt/openssl@3/lib/pkgconfig:/usr/local/lib/pkgconfig:${PKG_CONFIG_PATH:-}"
else
  export PKG_CONFIG_PATH="/opt/homebrew/lib/pkgconfig:/opt/homebrew/opt/openssl@3/lib/pkgconfig:/usr/local/lib/pkgconfig:${PKG_CONFIG_PATH:-}"
fi

echo "==> Building uxplay-core.dylib ($ARCH, Release, NO_MARCH_NATIVE=ON)"
cmake -S "$SRC" -B "$BUILD" -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DBUILD_CORE_DLL=ON \
  -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
  -DCMAKE_OSX_ARCHITECTURES="$ARCH" \
  -DGST_MACOS=OFF \
  -DNO_MARCH_NATIVE=ON \
  -DCMAKE_C_FLAGS_RELEASE="-O2 -DNDEBUG" \
  -DCMAKE_CXX_FLAGS_RELEASE="-O2 -DNDEBUG"

ninja -C "$BUILD" uxplay-core

mkdir -p "$OUT_DIR"
cp -f "$BUILD/uxplay-core.dylib" "$OUT_DIR/uxplay-core.dylib"
# tauri.conf.json exige que ces globs matchent au moins un fichier (sous Windows
# bundle-runtime.ps1 les remplit ; sous macOS le vrai GStreamer est injecté plus
# tard par bundle-macos.sh depuis GStreamer.framework).
mkdir -p "$OUT_DIR/gstreamer-1.0" "$OUT_DIR/gio/modules"
: > "$OUT_DIR/gstreamer-1.0/.keep"
: > "$OUT_DIR/gio/modules/.keep"
ls -lh "$OUT_DIR/uxplay-core.dylib"
lipo -archs "$OUT_DIR/uxplay-core.dylib"
