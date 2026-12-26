#!/usr/bin/env bash
set -euo pipefail

SCRIPTS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPTS_DIR/.." && pwd)"
DIST_DIR="$REPO_DIR/dist"

# Optional version from package.json, falls back to "1.0.0"
VERSION="$(node -p "require('$REPO_DIR/package.json').version" 2>/dev/null || echo "1.0.0")"
PKG_NAME="voxa-${VERSION}-linux-x64"
TARBALL="$REPO_DIR/${PKG_NAME}.tar.gz"
STAGE_DIR="$(mktemp -d)"
BUNDLE_DIR="$STAGE_DIR/$PKG_NAME"

# Clean up temp staging dir on exit
trap 'rm -rf "$STAGE_DIR"' EXIT

# Verify required files exist
APPIMAGE="$(find "$DIST_DIR" -maxdepth 1 -type f -name '*.AppImage' | head -n 1 || true)"

for req in "$SCRIPTS_DIR/install.sh" "$SCRIPTS_DIR/uninstall.sh"; do
  if [[ ! -f "$req" ]]; then
    echo "ERROR: Missing $req."
    exit 1
  fi
done

if [[ -z "$APPIMAGE" || ! -f "$APPIMAGE" ]]; then
  echo "ERROR: No .AppImage found in $DIST_DIR. Run 'npm run dist:linux' first."
  exit 1
fi

if [[ ! -d "$DIST_DIR/linux-unpacked" ]]; then
  echo "ERROR: $DIST_DIR/linux-unpacked not found. Run 'npm run dist:linux' first."
  exit 1
fi

# Stage release contents (places scripts at the top level of the release folder)
mkdir -p "$BUNDLE_DIR"
cp -f "$SCRIPTS_DIR/install.sh" "$SCRIPTS_DIR/uninstall.sh" "$BUNDLE_DIR/"
cp -f "$APPIMAGE" "$BUNDLE_DIR/"
cp -a "$DIST_DIR/linux-unpacked" "$BUNDLE_DIR/"

# Ensure scripts and AppImage are executable
chmod +x "$BUNDLE_DIR/install.sh" "$BUNDLE_DIR/uninstall.sh" "$BUNDLE_DIR/$(basename "$APPIMAGE")"

# Create tarball in the repo root
tar -czf "$TARBALL" -C "$STAGE_DIR" "$PKG_NAME"

echo "Packaged release: $TARBALL"
echo "Contents:"
tar -tzf "$TARBALL" | head -n 10