#!/usr/bin/env bash
set -euo pipefail

APPS_DIR="$HOME/.local/share/applications"
APPIMAGE_DEST_DIR="$HOME/Appimage"
UNPACKED_DEST_DIR="$HOME/.local/share/voxa"
DATA_DIR="$HOME/.voxa"

remove_appimage() {
  local removed=false
  if [[ -d "$APPIMAGE_DEST_DIR" ]]; then
    while IFS= read -r -d '' f; do
      rm -f "$f"
      echo "Removed AppImage: $f"
      removed=true
    done < <(find "$APPIMAGE_DEST_DIR" -maxdepth 1 -type f -iname 'voxa*.AppImage' -print0)
  fi

  if [[ -f "$APPS_DIR/voxa-appimage.desktop" ]]; then
    rm -f "$APPS_DIR/voxa-appimage.desktop"
    echo "Removed launcher: $APPS_DIR/voxa-appimage.desktop"
    removed=true
  fi

  $removed || echo "No Voxa AppImage installation found."
}

remove_native() {
  local removed=false
  if [[ -d "$UNPACKED_DEST_DIR" ]]; then
    rm -rf "$UNPACKED_DEST_DIR"
    echo "Removed native app: $UNPACKED_DEST_DIR"
    removed=true
  fi

  if [[ -f "$APPS_DIR/voxa-native.desktop" ]]; then
    rm -f "$APPS_DIR/voxa-native.desktop"
    echo "Removed launcher:   $APPS_DIR/voxa-native.desktop"
    removed=true
  fi

  $removed || echo "No Voxa native installation found."
}

echo "Which version of Voxa do you want to uninstall?"
echo "  1) AppImage"
echo "  2) Native app (linux-unpacked)"
echo "  3) Both"
read -rp "Choose [1-3]: " choice

case "$choice" in
  1) remove_appimage ;;
  2) remove_native ;;
  3) remove_appimage; remove_native ;;
  *) echo "Invalid choice. Exiting."; exit 1 ;;
esac

if [[ -d "$DATA_DIR" ]]; then
  read -rp "Also delete user data and settings ($DATA_DIR)? [y/N]: " del_data
  if [[ "${del_data,,}" == "y" ]]; then
    rm -rf "$DATA_DIR"
    echo "Removed data directory: $DATA_DIR"
  else
    echo "Kept user data in $DATA_DIR"
  fi
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APPS_DIR" || true
fi

echo "Done!"