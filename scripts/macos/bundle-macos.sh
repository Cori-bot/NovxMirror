#!/usr/bin/env bash
# Relocate GStreamer plugins + dylibs + uxplay-core.dylib inside the Tauri-built
# "NOVX Mirror.app" bundle and package a compressed macOS DMG.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
APP_BUNDLE="${1:-$REPO/target/release/bundle/macos/NOVX Mirror.app}"
DYLIB="${DYLIB:-$REPO/src-tauri/resources/bin/uxplay-core.dylib}"
FRAMEWORK="/Library/Frameworks/GStreamer.framework"
GST_LIB="$FRAMEWORK/Versions/1.0/lib"
GST_PLUGINS="$GST_LIB/gstreamer-1.0"
GST_SCANNER="$FRAMEWORK/Versions/1.0/libexec/gstreamer-1.0/gst-plugin-scanner"

[ -d "$APP_BUNDLE" ] || { echo "App bundle not found: $APP_BUNDLE"; exit 1; }
[ -f "$DYLIB" ] || { echo "Missing uxplay-core.dylib: $DYLIB"; exit 1; }
[ -d "$FRAMEWORK" ] || { echo "Missing official GStreamer.framework at $FRAMEWORK"; exit 1; }

CONTENTS="$APP_BUNDLE/Contents"
GST_ROOT="$CONTENTS/Resources/GStreamer"
DEST_LIB="$GST_ROOT/lib"
DEST_PLUGINS="$DEST_LIB/gstreamer-1.0"
DEST_LIBEXEC="$GST_ROOT/libexec/gstreamer-1.0"
mkdir -p "$CONTENTS/Frameworks" "$DEST_PLUGINS" "$DEST_LIBEXEC"

cp -f "$DYLIB" "$CONTENTS/Frameworks/uxplay-core.dylib"

PLUGINS=(
  app applemedia audioconvert audioresample audioparsers autodetect
  coreelements libav videoconvertscale videofilter videoparsersbad
  volume osxaudio typefindfunctions playback
  adaptivedemux2 soup mpegtsdemux isomp4
)

echo "==> Copying trimmed GStreamer plugins into $DEST_PLUGINS"
for p in "${PLUGINS[@]}"; do
  src="$GST_PLUGINS/libgst${p}.dylib"
  if [ -f "$src" ]; then
    cp -f "$src" "$DEST_PLUGINS/"
  else
    echo "   warn: plugin missing: $src"
  fi
done

if [ -f "$GST_SCANNER" ]; then
  cp -f "$GST_SCANNER" "$DEST_LIBEXEC/"
fi

# Copy GIO TLS modules for HTTPS HLS streaming
if [ -d "$GST_LIB/gio/modules" ]; then
  mkdir -p "$DEST_LIB/gio/modules"
  cp -f "$GST_LIB"/gio/modules/libgio*.dylib "$DEST_LIB/gio/modules/" 2>/dev/null || true
fi

# Recursive dylib closure from uxplay-core + plugins
echo "==> Collecting GStreamer dylib dependencies"
SEEN_FILE="$(mktemp)"
QUEUE_FILE="$(mktemp)"
find "$CONTENTS/Frameworks/uxplay-core.dylib" "$DEST_PLUGINS" "$DEST_LIBEXEC" "$DEST_LIB/gio/modules" -type f 2>/dev/null > "$QUEUE_FILE"

while [ -s "$QUEUE_FILE" ]; do
  cur="$(head -n 1 "$QUEUE_FILE")"
  tail -n +2 "$QUEUE_FILE" > "${QUEUE_FILE}.next" && mv "${QUEUE_FILE}.next" "$QUEUE_FILE"
  while IFS= read -r dep; do
    case "$dep" in
      /Library/Frameworks/GStreamer.framework/*|/opt/homebrew/*|/usr/local/*)
        base="$(basename "$dep")"
        if ! grep -Fxq "$base" "$SEEN_FILE"; then
          echo "$base" >> "$SEEN_FILE"
          if [ -f "$dep" ]; then
            cp -fL "$dep" "$DEST_LIB/$base"
            chmod u+w "$DEST_LIB/$base"
            echo "$DEST_LIB/$base" >> "$QUEUE_FILE"
          fi
        fi
        ;;
    esac
  done < <(otool -L "$cur" 2>/dev/null | tail -n +2 | awk '{print $1}')
done
rm -f "$SEEN_FILE" "$QUEUE_FILE"

# Rewrite install names to @loader_path / @rpath
echo "==> Relocating Mach-O install names"
ALL_BINARIES=()
while IFS= read -r f; do ALL_BINARIES+=("$f"); done < <(
  find "$CONTENTS/Frameworks/uxplay-core.dylib" "$DEST_LIB" "$DEST_LIBEXEC" -type f \( -name "*.dylib" -o -name "gst-plugin-scanner" \)
)

for bin in "${ALL_BINARIES[@]}"; do
  chmod u+w "$bin"
  install_name_tool -id "@rpath/$(basename "$bin")" "$bin" 2>/dev/null || true
  while IFS= read -r dep; do
    case "$dep" in
      /Library/Frameworks/GStreamer.framework/*|/opt/homebrew/*|/usr/local/*)
        base="$(basename "$dep")"
        if [ -f "$DEST_LIB/$base" ]; then
          install_name_tool -change "$dep" "@rpath/$base" "$bin" 2>/dev/null || true
        fi
        ;;
    esac
  done < <(otool -L "$bin" 2>/dev/null | tail -n +2 | awk '{print $1}')
done

install_name_tool -add_rpath "@loader_path/../Resources/GStreamer/lib" "$CONTENTS/Frameworks/uxplay-core.dylib" 2>/dev/null || true
for p in "$DEST_PLUGINS"/*.dylib; do
  install_name_tool -add_rpath "@loader_path/.." "$p" 2>/dev/null || true
done
for lib in "$DEST_LIB"/*.dylib; do
  install_name_tool -add_rpath "@loader_path" "$lib" 2>/dev/null || true
done

echo "==> Ad-hoc codesigning self-contained app bundle"
codesign --force --deep --sign - "$APP_BUNDLE"

OUT_DMG="$REPO/target/release/bundle/dmg/NOVX-Mirror-macOS.dmg"
mkdir -p "$(dirname "$OUT_DMG")"
STAGE="$(mktemp -d)"
cp -R "$APP_BUNDLE" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$OUT_DMG"
hdiutil create -volname "NOVX Mirror" -srcfolder "$STAGE" -ov -format UDZO "$OUT_DMG"
rm -rf "$STAGE"
echo "==> Packaged DMG: $OUT_DMG"
ls -lh "$OUT_DMG"
