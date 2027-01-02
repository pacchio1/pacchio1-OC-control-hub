#!/usr/bin/env bash
set -euo pipefail
# Confezionamento locale facoltativo per lo sviluppo. Copia solo le risorse
# pubbliche ed evita di includere file .env o vecchie build presenti in AppDir.
cd "$(dirname "$0")"
cargo build --release --locked
stage=$(mktemp -d target/routing-build.XXXXXXXX)
trap 'rm -rf "$stage"' EXIT
app="$stage/AppDir"
mkdir -p "$app/usr/bin"
cp -a AppDir/{AppRun,.DirIcon,routing-ui.desktop,routing-ui.svg,routing-ui.png} "$app/"
cp -a AppDir/usr/share "$app/usr/"
install -m 755 target/release/routing-ui "$app/usr/bin/routing-ui"

head -c "$(appimagetool --appimage-offset)" "$(command -v appimagetool)" > "$stage/runtime"
chmod 755 "$stage/runtime"
image=Routing-UI-x86_64.AppImage
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 appimagetool \
  --no-appstream --runtime-file "$stage/runtime" "$app" "$stage/$image"
mv -f "$stage/$image" "$image"
echo "AppImage: $image"
