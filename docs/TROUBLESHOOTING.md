# Troubleshooting

Real failures hit while building and using simdrive, and what fixed
them. Ordered by symptom; search for yours.

## Gate and agents

**`simdrive check` exits 10 / MCP tools return `HUMAN_DRIVING`**
A human (you, in the GUI) holds the takeover gate. That is the design:
agents pause until you press **Release** (top bar) or run
`simdrive release`. Read-only tools (status, devices, AX, screenshot,
lock state, pairs) keep working in human mode.

**Agent cursor is gray / ui.* tools refuse**
Same gate: while a human drives, the agent cursor dims and mutating
UI/device tools are refused. Release the gate, or take over yourself
and drive manually.

**MCP says `APP_NOT_RUNNING`**
The desktop app is not reachable on the control socket
(`$XDG_RUNTIME_DIR/simdrive/control.sock`). Launch `simdrive-desktop`
first. If it still fails after launching, a stale socket from a crashed
instance may be in the way:

    rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/simdrive/control.sock"

then relaunch simdrive. Read-only fallbacks (status, gate, device list,
pairs) answer without the desktop app; everything else needs it.

## Stream and viewer

**Black screen or "Attaching to …" forever**
- Is serve running? simdrive auto-starts it on enter, but check
  `simbox native serve status`. If a previous serve died, restart it
  from the System tab or `simbox native serve start`.
- Wrong/stale serve host or token in Settings (remote setups only):
  clear `serve_host`/`serve_token` for local use.
- Auto-retry gives up after 3 attempts; press **Retry stream** in the
  viewer after fixing the cause.

**Stream fell back to JPEG ("H.264 unavailable" toast)**
WebCodecs decoding failed on this webview. The player logs the reason
in the session drawer (`h264 disabled: …`). JPEG is fully supported;
you lose bandwidth efficiency, not functionality. Causes seen in the
wild: duplicate timestamps from static screens (fixed in the player —
timestamps are made strictly increasing), Annex B vs length-prefixed
sample format (the player converts using an avcC description built
from the in-band SPS/PPS), and missing `VideoDecoder` (older WebKit).
There is deliberately no secure-context requirement: Tauri's
`tauri://localhost` origin reports a secure context.

**"1 fps" that never changes / looks stuck**
On a static screen frames are identical, so the counter honestly
drops to idle after ~1.5 s ("idle · 896x1948 · H.264"). Touch/scroll
the device; the number recovers. If it stays on `connecting…` with a
live picture, check the log drawer for stream errors.

**Window hidden/minimized: stream gone when you return**
By design: pause-on-hidden disconnects the stream while hidden and
reconnects on return (keyframe + fresh attach, a few seconds).
If it never reconnects, press **Retry stream**.

## Install and apps

**Install fails — `its executable "X" (CFBundleExecutable) is missing
or not a Mach-O`**
The bundle you dragged has no real executable: a hand-made folder with
only an `Info.plist`, an unextracted `.ipa`, or the wrong directory
level. Install the actual `.app` bundle (for IPAs: unzip and use
`Payload/<App>.app`). The error is simbox rejecting the bundle;
simdrive surfaces it verbatim in the toast and log.

**Drag-and-drop does nothing / "Drop the bundle on a simulator card"**
On Home, the drop target is the card under the pointer; in the viewer
it installs to the open device. Non-`.app` paths are rejected with a
toast. If your file manager cannot start a drag (some setups need a
press-and-hold), use the Apps tab path field or the MCP
`simdrive_install` tool instead.

**First launch after install is slow or misses assets**
AOT translation runs in the background after install; give the first
launch a few seconds and relaunch once. `simbox native aot` shows
queue state.

## Lock screen

**Device auto-locked and the Lock button now says Unlock**
Normal: iOS auto-locks after idle, and the button tracks the real
state from the AX snapshot (`locked` flag). Click **Unlock** (sends
Home, which dismisses the Lock Screen when no passcode is set) or
swipe up from the bottom edge on the canvas. Note the state can lag
until the next snapshot/attach if the device locks itself while you
watch — take an AX snapshot (F5) and the button corrects itself.
Pressing the hardware Lock button while already locked does not
unlock; that is iOS behavior, mirrored here.

## Expo / Metro

See the quick-index table at the end of [EXPO.md](EXPO.md). The short
version: verify Metro listens where you think it does
(`ss -tlnp | grep 8081`), verify the host setting inside the dev
client (loopback in native mode, LAN IP as fallback, explicit
forwards in VM profiles), and clear the Metro cache
(`npx expo start --clear`) for stale bundles.

## AppImage

**Won't start: FUSE / "No such file or directory" mounting**
The machine cannot mount FUSE images. Run with extraction:

    APPIMAGE_EXTRACT_AND_RUN=1 ./simdrive-<version>-x86_64.AppImage

**Blank window from the AppImage**
Usually a second, stale simdrive instance is holding the control
socket (the log line is `Address already in use`). Quit other
simdrive windows first (`pkill -x simdrive-deskto` matches the
15-char truncated comm name), remove the stale socket (see MCP
section above), and relaunch.

## Simulator device

**Device stuck in "starting", snapshot says "no app answers", boot
times out waiting for home**
Usually host load, not a broken device: simbox refuses to boot while
the 1-minute load average is above 8 (`X86SIM_MAX_LOAD`), and a boot
that squeezed through can leave SpringBoard too slow to finish. A
device can also look dead to the AX reader while its screen is
actually fine (`simbox native screenshot <name> --out shot.png`
shows the truth). Recovery:

    simbox native stop <name>
    # wait for load to drop: uptime, or ps aux --sort=-%cpu
    simbox native boot --no-wait-home <name>
    # poll: simbox native devices --json  -> state running, home true
    simbox native snapshot <name> --json

`--no-wait-home` skips the fixed 180 s home deadline that fails on a
loaded host; poll `devices --json` instead. If a launch reports a pid
but `front` stays springboard, the AX tree is transitional: press
Home and take a fresh snapshot before concluding the app did not
open.

**Siri automation walks the wrong screens**
Turning Siri on shows onboarding that must be completed (Continue,
then Not Now on "Improve Siri & Dictation"); turning it off shows a
confirmation dialog with the same button label. When Siri is on,
"Turn Off Siri" sits below the fold in the Siri pane, so it must be
scrolled to. simdrive handles all three, but it matches labels
exactly: a substring match would hit the "get things done" heading
for "Done".

**Changed the icon with `simdrive icon`, but the launcher/taskbar still shows the old one**
Relaunch simdrive (window/taskbar icons are read at startup), and check
`simdrive icon` to confirm the custom file is active. If the file manager or
app menu is stale, log out/in or restart the panel — XFCE/GNOME/KDE cache
icon themes. Run `simdrive --install-desktop` if you installed from a
tarball and changed `icon` by editing `config.toml` directly. A missing or
non-square PNG falls back to the built-in icon.

## Performance and disk

**RAM pressure / swap thrashing**
Run `packaging/doctor.sh`, then: Eco stream preset, lean mode
(`JSC_useJIT=0 simdrive-desktop`), stop unused simulators, close the
browser viewer if you also open it. Details and numbers:
[PERFORMANCE.md](PERFORMANCE.md).

**Builds fail with disk-full errors**
Rust `target/` directories and the AppImage build tree are gigabytes.
`cargo clean` in the crate you are not using, delete old release
tarballs/AppImages you no longer need, and keep 20 GB free. Build
with `-j 2` on small machines to cap memory during linking.

**Thumbnails are blank or stale on Home**
Thumbnails only update while Home is mounted, at most every 12 s per
running device, via backend screenshots. A stopped device shows the
placeholder by design. If a running device stays blank, the
screenshot call is failing — check the log drawer (the first
thumbnail error is logged once).

**No Watch simulator found (Watch tab)**
Pairing needs an actual Apple Watch simulator. Create one with the
New simulator button (watch preset) or
`simbox native create <name> --preset <watch-alias>` from
`simbox native presets`, then pair it with an iPhone simulator.
`simbox native pairs --json` lists existing pairs (empty means none).

## Still stuck?

Open the session log drawer (bottom of the window) and check for the
first red line — install errors, stream disconnects and token-redacted
simbox output land there verbatim. Include that (plus
`packaging/doctor.sh` output and your simbox version) in bug reports.
Never paste serve URLs with tokens attached; simdrive redacts them in
its own logs, but browser/terminal copies are yours to scrub.