#!/bin/sh
# simdrive environment check. Informational: prints PASS/WARN/FAIL lines
# and exits non-zero only when simbox (the hard dependency) is missing.
set -u

FAILS=0
WARNS=0
pass() { printf 'PASS  %s\n' "$1"; }
warn() { printf 'WARN  %s\n' "$1"; WARNS=$((WARNS + 1)); }
fail() { printf 'FAIL  %s\n' "$1"; FAILS=$((FAILS + 1)); }

echo "simdrive doctor"
echo "--------------"

OS=$(uname -s 2>/dev/null || echo unknown)
ARCH=$(uname -m 2>/dev/null || echo unknown)
if [ "$OS" = "Linux" ] && [ "$ARCH" = "x86_64" ]; then
    pass "Linux x86_64 ($OS $ARCH)"
else
    warn "expected Linux x86_64, got $OS $ARCH (release binaries target Linux x86_64)"
fi

if [ -r /proc/meminfo ]; then
    KB=$(awk '/^MemTotal:/ {print $2}' /proc/meminfo)
    GB=$((KB / 1024 / 1024))
    if [ "$GB" -ge 6 ]; then
        pass "RAM ${GB} GiB"
    else
        warn "RAM ${GB} GiB is below the comfortable 8 GB target; see docs/PERFORMANCE.md"
    fi
fi

FREE_KB=$(df -Pk "$HOME" 2>/dev/null | awk 'NR==2 {print $4}')
if [ -n "$FREE_KB" ]; then
    FREE_GB=$(awk -v kb="$FREE_KB" 'BEGIN {printf "%.1f", kb/1024/1024}')
    if [ "$FREE_KB" -ge 20971520 ]; then
        pass "disk free ${FREE_GB} GiB in $HOME"
    else
        warn "disk free ${FREE_GB} GiB in $HOME is low; keep 20+ GiB for sims and builds"
    fi
fi

if command -v simbox >/dev/null 2>&1; then
    pass "simbox found: $(command -v simbox)"
else
    fail "simbox not on PATH - install it first: https://github.com/anshpay/simbox (see docs/GETTING-STARTED.md)"
fi

if [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then
    pass "display server present (DISPLAY/WAYLAND_DISPLAY set)"
else
    warn "no DISPLAY or WAYLAND_DISPLAY set; the GUI needs a graphical session"
fi

if ldconfig -p 2>/dev/null | grep -q "libwebkit2gtk-4.1"; then
    pass "WebKitGTK 4.1 runtime present"
else
    warn "libwebkit2gtk-4.1 not found in ldconfig cache (needed unless you use the AppImage)"
fi

MISSING=""
command -v cargo >/dev/null 2>&1 || MISSING="$MISSING cargo/rustc"
command -v bun >/dev/null 2>&1 || command -v node >/dev/null 2>&1 || MISSING="$MISSING bun-or-node"
if [ -z "$MISSING" ]; then
    pass "source toolchain present (cargo + bun/node)"
else
    warn "source build tools missing:$MISSING (only needed to build from source)"
fi

if command -v ss >/dev/null 2>&1; then
    if ss -tln 2>/dev/null | grep -q ":8081 "; then
        pass "port 8081 is listening (Metro?)"
    else
        warn "nothing on port 8081 (fine unless you are running Expo/Metro; see docs/EXPO.md)"
    fi
fi

echo "--------------"
if [ "$FAILS" -gt 0 ]; then
    echo "result: $FAILS failure(s), $WARNS warning(s) - fix FAIL lines first (docs/GETTING-STARTED.md)"
    exit 1
fi
echo "result: no failures, $WARNS warning(s) - see docs/ for next steps"
exit 0