#!/usr/bin/env bash
set -euo pipefail
# Build Linux binary (release). Requires: rust toolchain + rune system deps (see rune repo).
cd "$(dirname "$0")"
cargo build --release
echo "Binary: target/release/routing-ui"

# AppImage packaging (optional). Requires: linuxdeploy or appimagetool on PATH.
# Minimal manual flow:
#   mkdir -p AppDir/usr/bin
#   cp target/release/routing-ui AppDir/usr/bin/
#   # add desktop file + icon, then:
#   linuxdeploy --appdir AppDir --executable AppDir/usr/bin/routing-ui --output appimage
