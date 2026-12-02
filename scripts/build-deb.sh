#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TAURI_DIR="$ROOT_DIR/src-tauri"
PKG_NAME="mimo"
VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$TAURI_DIR/Cargo.toml" | head -n 1)"
ARCH="$(dpkg --print-architecture)"
OUT_DIR="$TAURI_DIR/target/release/bundle/deb"
STAGE_DIR="$(mktemp -d "/tmp/${PKG_NAME}_deb.XXXXXX")"
DEB_FILE="$OUT_DIR/${PKG_NAME}_${VERSION}_${ARCH}.deb"
mkdir -p "$OUT_DIR"

echo "Building release binary (${PKG_NAME} v${VERSION})..."
cargo build --release --offline --manifest-path "$TAURI_DIR/Cargo.toml"

BIN_PATH="$TAURI_DIR/target/release/$PKG_NAME"
ICON_PATH="$TAURI_DIR/icons/icon.png"

mkdir -p \
  "$STAGE_DIR/DEBIAN" \
  "$STAGE_DIR/usr/bin" \
  "$STAGE_DIR/usr/share/applications" \
  "$STAGE_DIR/usr/share/icons/hicolor/128x128/apps"
find "$STAGE_DIR" -type d -exec chmod 0755 {} +

install -m 0755 "$BIN_PATH" "$STAGE_DIR/usr/bin/$PKG_NAME"
install -m 0644 "$ICON_PATH" "$STAGE_DIR/usr/share/icons/hicolor/128x128/apps/${PKG_NAME}.png"

cat > "$STAGE_DIR/usr/share/applications/${PKG_NAME}.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Mimo
GenericName=AI Desktop Companion
Comment=Your Little AI Companion
Exec=/usr/bin/${PKG_NAME}
Icon=${PKG_NAME}
Terminal=false
Categories=Utility;
StartupNotify=false
EOF
chmod 0644 "$STAGE_DIR/usr/share/applications/${PKG_NAME}.desktop"

if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$STAGE_DIR/usr/share/applications/${PKG_NAME}.desktop"
fi

INSTALLED_KB="$(du -sk "$STAGE_DIR" | awk '{print $1}')"

cat > "$STAGE_DIR/DEBIAN/control" <<EOF
Package: ${PKG_NAME}
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_KB}
Maintainer: IceSoft <dev@icesoft.local>
Depends: libwebkit2gtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, libssl3t64 | libssl3, pipewire-bin | alsa-utils, xdg-utils, gnome-screenshot | grim | scrot
Description: Mimo — Your Little AI Companion
 Lightweight animated desktop AI companion for Ubuntu built with Rust and Tauri 2.
 Supports UzbekVoice STT/TTS, Groq intent analysis, browser tab control,
 cursor dictation, and Telegram Desktop messaging.
EOF
chmod 0644 "$STAGE_DIR/DEBIAN/control"

dpkg-deb --root-owner-group --build "$STAGE_DIR" "$DEB_FILE"
rm -rf "$STAGE_DIR"

echo "Created Debian package: $DEB_FILE"
