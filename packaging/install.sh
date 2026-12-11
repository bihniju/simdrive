#!/bin/sh
# Install simdrive (binary + icon + desktop entries) for the current user.
# Usage: packaging/install.sh [path-to-simdrive-binary]
set -eu
BIN=./target/release/simdrive
if [ $# -ge 1 ]; then BIN=$1; fi
ROOT=$(dirname "$0")/..
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/512x512/apps" "$HOME/.local/share/icons/hicolor/scalable/apps" "$HOME/Desktop"
install -m 0755 "$BIN" "$HOME/.local/bin/simdrive"
install -m 0644 "$ROOT/assets/icons/simdrive.png" "$HOME/.local/share/icons/hicolor/512x512/apps/simdrive.png"
install -m 0644 "$ROOT/assets/icons/simdrive.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/simdrive.svg"
sed "s|^Exec=simdrive|Exec=$HOME/.local/bin/simdrive|" "$ROOT/packaging/simdrive.desktop" > "$HOME/.local/share/applications/simdrive.desktop"
cp "$HOME/.local/share/applications/simdrive.desktop" "$HOME/Desktop/simdrive.desktop"
chmod 0755 "$HOME/Desktop/simdrive.desktop"
echo "simdrive installed: launch it from your Desktop icon or app menu"
