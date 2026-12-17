#!/bin/sh
# Build a self-contained AppImage for simdrive (Linux x86_64).
#
# Usage: packaging/build-appimage.sh [output-dir]
# Output: <output-dir>/simdrive-<version>-x86_64.AppImage
#
# The release binaries must already be built:
#   cargo build --release                                            (CLI)
#   cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml
#
# linuxdeploy and appimagetool are downloaded once into
# $XDG_CACHE_HOME/simdrive-appimage-tools (or ~/.cache/...) if missing.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
OUT=${1:-"$ROOT/dist"}
VERSION=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n 1)
DESKTOP_BIN="$ROOT/apps/desktop/src-tauri/target/release/simdrive-desktop"
CLI_BIN="$ROOT/target/release/simdrive"

if [ ! -x "$DESKTOP_BIN" ]; then
    echo "missing desktop binary: $DESKTOP_BIN" >&2
    echo "build it with: cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml" >&2
    exit 1
fi
if [ ! -x "$CLI_BIN" ]; then
    echo "missing CLI binary: $CLI_BIN" >&2
    echo "build it with: cargo build --release" >&2
    exit 1
fi
command -v curl >/dev/null 2>&1 || { echo "curl is required" >&2; exit 1; }

WORK=${TMPDIR:-/tmp}/simdrive-appimage-build
APPDIR="$WORK/AppDir"
rm -rf "$WORK"
mkdir -p "$APPDIR/usr/bin" "$OUT"

cp "$DESKTOP_BIN" "$APPDIR/usr/bin/simdrive-desktop"
cp "$CLI_BIN" "$APPDIR/usr/bin/simdrive"
chmod +x "$APPDIR/usr/bin/simdrive-desktop" "$APPDIR/usr/bin/simdrive"

cp "$ROOT/packaging/simdrive.desktop" "$APPDIR/simdrive.desktop"
cp "$ROOT/assets/icons/simdrive.png" "$APPDIR/simdrive.png"
ln -sf simdrive.png "$APPDIR/.DirIcon"

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
HERE=$(dirname "$(readlink -f "$0")")
case "${1:-}" in
  mcp|check|status|takeover|release|icon|--help|-h|--install-desktop|--uninstall-desktop|--device|--home)
    exec "$HERE/usr/bin/simdrive" "$@"
    ;;
  *)
    exec "$HERE/usr/bin/simdrive-desktop" "$@"
    ;;
esac
APPRUN
chmod +x "$APPDIR/AppRun"

TOOLS=${XDG_CACHE_HOME:-$HOME/.cache}/simdrive-appimage-tools
mkdir -p "$TOOLS"

get_tool() {
    _name=$1
    _url=$2
    _file="$TOOLS/$_name"
    if [ ! -x "$_file" ]; then
        echo "downloading $_name ..." >&2
        curl -fL -o "$_file" "$_url"
        chmod +x "$_file"
    fi
    printf '%s\n' "$_file"
}

LINUXDEPLOY=$(get_tool linuxdeploy-x86_64.AppImage \
    "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage")
APPIMAGETOOL=$(get_tool appimagetool-x86_64.AppImage \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage")

export APPIMAGE_EXTRACT_AND_RUN=1
export ARCH=x86_64

echo "bundling libraries with linuxdeploy..."
"$LINUXDEPLOY" --appimage-extract-and-run \
    --appdir "$APPDIR" \
    --executable "$APPDIR/usr/bin/simdrive-desktop" \
    --executable "$APPDIR/usr/bin/simdrive"

OUT_FILE="$OUT/simdrive-$VERSION-x86_64.AppImage"
echo "building $OUT_FILE ..."
"$APPIMAGETOOL" --appimage-extract-and-run "$APPDIR" "$OUT_FILE"
chmod +x "$OUT_FILE"
echo "built: $OUT_FILE"