#!/usr/bin/env bash
set -euo pipefail

APPS_DIR="$HOME/.local/share/applications"
APPIMAGE_DEST_DIR="$HOME/Appimage"
UNPACKED_DEST_DIR="$HOME/.local/share/voxa"

mkdir -p "$APPS_DIR"

install_appimage() {
  local src
  src="$(find . -maxdepth 1 -type f -name '*.AppImage' | head -n 1 || true)"
  if [[ -z "${src:-}" || ! -f "$src" ]]; then
    echo "ERROR: No .AppImage found in the current folder."
    exit 1
  fi

  local dest="$APPIMAGE_DEST_DIR/$(basename "$src")"
  mkdir -p "$APPIMAGE_DEST_DIR"
  cp -f "$src" "$dest"
  chmod +x "$dest"

  cat > "$APPS_DIR/voxa-appimage.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Voxa (AppImage)
Comment=Push-to-talk voice dictation
Exec="$dest" %U
Path=$HOME
Terminal=false
Categories=AudioVideo;Utility;
StartupWMClass=voxa
EOF
  chmod +x "$APPS_DIR/voxa-appimage.desktop"

  echo "Installed AppImage: $dest"
  echo "Created launcher:   $APPS_DIR/voxa-appimage.desktop"
}

install_native() {
  local src="./linux-unpacked"
  if [[ ! -d "$src" ]]; then
    echo "ERROR: $src not found in the current folder."
    exit 1
  fi

  mkdir -p "$UNPACKED_DEST_DIR"
  rm -rf "$UNPACKED_DEST_DIR"/*
  cp -a "$src"/. "$UNPACKED_DEST_DIR/"

  local bin
  bin="$(find "$UNPACKED_DEST_DIR" -maxdepth 1 -type f -executable -iname 'voxa' | head -n 1 || true)"
  if [[ -z "$bin" ]]; then
    bin="$(find "$UNPACKED_DEST_DIR" -maxdepth 1 -type f -executable | head -n 1 || true)"
  fi

  if [[ -z "$bin" ]]; then
    echo "ERROR: Could not find executable inside $UNPACKED_DEST_DIR"
    exit 1
  fi

  chmod +x "$bin"

  cat > "$APPS_DIR/voxa-native.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Voxa (Native)
Comment=Push-to-talk voice dictation (native build)
Exec="$bin" %U
Path=$HOME
Terminal=false
Categories=AudioVideo;Utility;
StartupWMClass=voxa
EOF
  chmod +x "$APPS_DIR/voxa-native.desktop"

  echo "Installed Native: $UNPACKED_DEST_DIR"
  echo "Created launcher: $APPS_DIR/voxa-native.desktop"
}

echo "Which version of Voxa do you want to install?"
echo "  1) AppImage"
echo "  2) Native app (linux-unpacked)"
read -rp "Choose [1 or 2]: " choice

case "$choice" in
  1) install_appimage ;;
  2) install_native ;;
  *) echo "Invalid choice. Exiting."; exit 1 ;;
esac

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APPS_DIR" || true
fi

echo "Done!"