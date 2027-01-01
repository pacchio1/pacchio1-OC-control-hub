#!/usr/bin/env bash
set -euo pipefail
# Build the release binary and its AppImage. Requires Rust/Rune system deps,
# rsvg-convert, appimagetool and mksquashfs.
cd "$(dirname "$0")"
cargo build --release --locked
install -D -m 755 target/release/routing-ui AppDir/usr/bin/routing-ui
install -D -m 644 AppDir/routing-ui.svg AppDir/usr/share/icons/hicolor/scalable/apps/routing-ui.svg
rsvg-convert -w 256 -h 256 AppDir/routing-ui.svg -o AppDir/routing-ui.png
install -D -m 644 AppDir/routing-ui.png AppDir/usr/share/icons/hicolor/256x256/apps/routing-ui.png
install -m 644 AppDir/routing-ui.png AppDir/.DirIcon

appimage_offset="$(appimagetool --appimage-offset)"
runtime_file="target/appimage-runtime-x86_64"
head -c "$appimage_offset" "$(command -v appimagetool)" > "$runtime_file"
chmod 755 "$runtime_file"
stage=$(mktemp -d ./.routing-build.XXXXXXXX)
trap 'rm -f "$stage/Routing-UI-x86_64.AppImage"; rmdir "$stage"' EXIT
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 appimagetool \
  --no-appstream --runtime-file "$runtime_file" \
  AppDir "$stage/Routing-UI-x86_64.AppImage"
mv -f "$stage/Routing-UI-x86_64.AppImage" Routing-UI-x86_64.AppImage
echo "AppImage: Routing-UI-x86_64.AppImage"
