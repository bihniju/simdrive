#!/bin/sh
# Install simdrive (desktop app + CLI, icon, desktop entries) for the current user.
# Usage: packaging/install.sh [simdrive-desktop] [simdrive]
set -eu
GUI=${1:-./simdrive-desktop}
CLI=${2:-./simdrive}
ROOT=$(dirname "$0")/..
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/512x512/apps" "$HOME/.local/share/icons/hicolor/scalable/apps" "$HOME/Desktop"
if [ -f "$GUI" ]; then
  install -m 0755 "$GUI" "$HOME/.local/bin/simdrive-desktop"
else
  echo "warning: $GUI not found; the desktop icon will not start" >&2
fi
if [ -f "$CLI" ]; then
  install -m 0755 "$CLI" "$HOME/.local/bin/simdrive"
else
  echo "warning: $CLI not found; 'simdrive check' will not work for agents" >&2
fi
install -m 0644 "$ROOT/assets/icons/simdrive.png" "$HOME/.local/share/icons/hicolor/512x512/apps/simdrive.png"
install -m 0644 "$ROOT/assets/icons/simdrive.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/simdrive.svg"
sed "s|^Exec=simdrive-desktop|Exec=$HOME/.local/bin/simdrive-desktop|" "$ROOT/packaging/simdrive.desktop" > "$HOME/.local/share/applications/simdrive.desktop"
cp "$HOME/.local/share/applications/simdrive.desktop" "$HOME/Desktop/simdrive.desktop"
chmod 0755 "$HOME/Desktop/simdrive.desktop"
echo "simdrive installed: launch it from your Desktop icon or app menu"