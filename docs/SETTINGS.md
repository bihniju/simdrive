# Settings reference: simdrive + simbox, down to the knobs

Every meaningful setting in the stack, where it lives, what it does, and
what we recommend on an 8 GB laptop. simdrive settings can be changed in
the GUI (Settings dialog, System/Controls tabs) or by editing files;
simbox settings are CLI-first (simdrive's Inspector mirrors the common
ones). Defaults below are the shipped defaults.

## 1. simdrive configuration file

`~/.config/simdrive/config.toml` (`$XDG_CONFIG_HOME/simdrive/config.toml`
when set). All fields are optional; missing or invalid values fall back
to defaults. A ready-to-copy annotated version is
[`packaging/config.example.toml`](../packaging/config.example.toml).

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `last_device` | string | — | Device to re-attach to when `attach_on_start` is on. Written automatically when you enter a device. |
| `stream_width` | int (240–2000 in UI) | `900` | Requested stream width in px. The top-bar gauge presets set this + fps together (Eco 540/10, Balanced 900/20, High 1200/30). |
| `stream_fps` | int (1–60 in UI) | `20` | Requested stream frame rate. |
| `theme` | `dark`/`light`/`system` | `dark` | UI theme; `system` follows the OS color scheme. |
| `screenshot_dir` | string | — | Where screenshots and session recordings are saved. Empty = screenshots use the OS default flow and recordings go to `~/Videos/simdrive`. |
| `serve_host` | string | — | Remote x86sim serve endpoint (`host:port`). Overrides local serve discovery. Leave unset for local simbox. |
| `serve_token` | string | — | Bearer token for `serve_host` when it requires one. Stored only in this file; never logged. |
| `attach_on_start` | bool | `false` | Open the last device directly in the viewer at launch instead of Home. |
| `reduce_motion` | bool | `false` | Disable UI animations/transitions. The OS-level `prefers-reduced-motion` setting is honoured automatically too. |
| `icon` | string | — | Path to a custom app icon: square PNG, 64–4096 px (512×512 recommended). Unset/empty = built-in icon. Set it with `simdrive icon FILE.png`. |

### Changing the app icon

The built-in icon is the glowing phone + racing-loop mark. You can replace it
with any square PNG:

    simdrive icon ~/Pictures/my-icon.png   # set a custom icon
    simdrive icon                          # show which icon is active
    simdrive icon --reset                  # back to the built-in icon

`simdrive icon FILE.png` validates the image, copies it to
`~/.local/share/simdrive/icon.png`, writes `icon = "..."` into
`config.toml`, and refreshes the installed hicolor theme icons (and the
Desktop copy of the launcher) when the desktop entry exists. Relaunch the app
to see it in the window title bar and taskbar; if a launcher still shows the
old icon, log out/in or restart the panel (icon caches are per desktop
environment).

You can also set `icon = "/path/to/icon.png"` by hand (a leading `~/` is
expanded) and run `simdrive --install-desktop` (or `packaging/install.sh`)
to update the Desktop/app-menu entries. If the configured file is missing or
invalid, simdrive falls back to the built-in icon. The AppImage's own
launcher icon is fixed when the AppImage is built; its window/taskbar icon
still follows `config.toml`.

Notes:

- Width/fps changes apply on next stream attach; the quality popover
  reconnects immediately for you.
- Theme changes apply instantly.
- Editing the file while simdrive runs is safe; the app re-reads config
  on Settings save and on launch. Simplest: edit, then relaunch.

### simdrive environment variables

| Variable | Effect |
| --- | --- |
| `JSC_useJIT=0` | Lean mode: disables JavaScriptCore's JIT, ~215–240 MB PSS instead of ~265 MB. Set it in the `.desktop` file's `Exec=` line to make it permanent. |
| `XDG_CONFIG_HOME` | Moves `config.toml` (see above). |
| `XDG_DATA_HOME` | Moves the gate state file (`simdrive/state.json` under it). |
| `XDG_RUNTIME_DIR` | Where the MCP control socket lives: `$XDG_RUNTIME_DIR/simdrive/control.sock`. Falls back to a per-user temp file when unset. |
| `DISPLAY` / `WAYLAND_DISPLAY` | Graphical session; required for the GUI. |

## 2. simbox: creating devices

    simbox native presets                                   # list everything below
    simbox native create NAME [--preset ALIAS | --model MODEL] [--gpu SELECTOR]
    simbox native boot NAME [--gpu SELECTOR] [--no-wait-home] [--timeout S] [--wait-slot N]
    simbox native stop NAME
    simbox native delete [--stop] NAME
    simbox native devices                                   # list all your devices

NAME is your own label (`iphone18pro`, `myphone`, …); `--preset` and
`--model` are alternatives — preset picks a tuned bundle, model picks a
bare device model. GPU selector: `auto`, `cpu`, `nvidia`, `amd`,
`intel`, or a specific GPU id from `simbox native gpus`.

Built-in presets in the version this was written against (run
`simbox native presets` for the current list):

| Platform | Presets |
| --- | --- |
| iPhone | `iphone-18-pro`, `iphone-18-pro-max`, `iphone-duo` (foldable, dual display) |
| iPad | `ipad-pro-13`, `ipad-pro-11`, `ipad-air`, `ipad-air-11`, `ipad-mini` |
| Watch | `watch-ultra-4`, `watch-12-46`, `watch-12-42` |
| TV | `apple-tv-4k`, `apple-tv-4k-1080p` (low VRAM), `apple-tv-4k-3rd` |
| Vision | `vision-pro`, `vision-pro-1080p` (lower GPU load) |

Presets sharing a runtime (e.g. iOS 24B8117) share its AOT image — first
boot per runtime is the slow one, later devices on the same runtime are
fast. On an 8 GB machine stick to one or two devices from the same
runtime family.

## 3. simbox: per-device runtime settings

All of these are in simdrive's Inspector (Controls/System tabs) or one
CLI call away. Query form = omit the value where shown.

| Setting | Values | CLI | Notes |
| --- | --- | --- | --- |
| Fidelity | `fast` \| `high` | `simbox native fidelity NAME [fast\|high]` | Render quality vs host load. `fast` is the 8 GB-friendly default; `high` for screenshots/visual checks. |
| Trackpad mode | `on` \| `off` | `simbox native trackpad NAME on\|off` | Pointer/trackpad semantics for iPad-style input. |
| GPU assignment | `auto`\|`cpu`\|`nvidia`\|`amd`\|`intel`\|id | `simbox native gpus --device NAME --set SELECTOR` | Also settable at create/boot with `--gpu`. `auto` is right almost everywhere; pin `cpu` only to diagnose GPU trouble. |
| Orientation | portrait/landscape | Inspector Controls | Rotation state of the device. |
| Fold posture/angle (Duo) | posture + 0–180° | Inspector Controls | Only meaningful for `iphone-duo`. |
| Biometric | match/fail | `simbox native biometric` | Face ID pass/fail simulation. |
| Crown/gestures (Watch) | — | Inspector Controls/Watch | Digital Crown and watch gestures. |

### Lean profile, Siri and freeze/thaw (System tab → Services & power)

Slimming the device itself, not just the viewer:

- **Disable Siri / Enable Siri** — there is no simbox API for this, so simdrive automates Settings → Siri → Turn Off/Turn On Siri (including its confirmation dialog) over the AX tree. Can be done any time after first boot (before first boot there is no Settings UI to automate); the result persists across reboots in the device's data — deleting and recreating the device resets it. Best effort across iOS versions: if a layout changes, the action reports "button not found" in the log instead of guessing.
- **Apply lean profile** — Siri off + Background App Refresh off (Settings → General → Background App Refresh) + Location Services off (Settings → Privacy & Security → Location Services). Per-item results are toasted and logged; anything not found is reported as skipped, never silent. Not automated (nothing sensible to automate): widget removal (per-wallpaper editing), iCloud sign-out (fresh sims are not signed in), per-app notification toggles.
- **Freeze / Thaw** — `simbox turbo freeze` parks the device at 0% CPU (stream pauses, frame holds); `thaw` wakes it in under a second. Prefer freeze over stop when you will come back to the same device soon.

## 4. simbox serve (the streaming server simdrive talks to)

    simbox native serve status          # pid, listen address, control/view links
    simbox native serve start           # flags below apply
    simbox native serve stop
    simbox native serve link [--control]  # print the web control link

| Flag | Default | Effect |
| --- | --- | --- |
| `--listen` | `127.0.0.1:7380` | Bind address for serve (WebSocket stream + web UI + HTTP MCP endpoint). |
| `--phone NAME` | — | Restrict serve to a single device. |
| `--ttl` | — | Link/server lifetime (`1h`, `1d`, …). |
| `--control` | off | Include the interactive control link (vs view-only). |
| `--open` | off | Open the web UI in your browser. |
| `--tunnel` | — | Expose via `tailscale`, `funnel`, or `cloudflared` HTTPS tunnel. For remote viewing only; simdrive's tokens stay redacted in its logs either way. |
| `--foreground` | off | Run in foreground (default: background daemon). |

simdrive needs none of this day-to-day: entering a device auto-starts
serve locally if it is not running. Use these flags when serving a
remote machine (then set `serve_host`/`serve_token` in simdrive's
config) or when sharing a view-only link.

Tokens are stored by x86sim in `~/.config/x86sim/serve-tokens.json`.
Treat that file like a password: never commit or share it.

## 5. Runtimes and AOT

    simbox native runtime list     # installed Apple simulator runtimes
    simbox native runtime fetch    # download/unpack a runtime (no Apple ID)
    simbox native runtime delete   # remove runtime (+ optionally its caches)
    simbox native aot status       # AOT translation image state
    simbox native aot update       # build/refresh the AOT image

Installing an `.app` queues background AOT translation; first launch
after install can be slow until it catches up. Deleting a runtime also
deletes its AOT/JIT caches unless you say otherwise — that is the
biggest single disk reclaim on a small machine.

## 6. Host-level simbox tooling

These live on the top-level `simbox` command (not `simbox native`):

    simbox doctor [--profile NAME] [--json]   # host readiness: disk, RAM, tools
    simbox host tune                          # audit KVM/KSM/zram/THP/io_uring/GPU cache
    simbox turbo freeze NAME                  # freeze a device at 0% CPU
    simbox turbo thaw NAME                    # wake it (<300 ms)
    simbox turbo limits                       # inspect/tune cgroup limits
    simbox turbo pool                         # warm device pools (many-device setups)

`simbox doctor` is the first thing to run on a new machine (pass
`--profile` to validate against a VM profile's minimums). `host tune`
audits the classic small-machine wins (zram, KSM, THP) — apply
judiciously and re-measure; not every suggestion helps every workload.

For Mac-free local app builds (the alternative to EAS cloud builds):

    simbox dev status     # Swift/xtool/iOS SDK/CocoaPods inventory
    simbox dev setup      # install/repair the toolchain
    simbox dev build      # build SwiftUI/RN/Expo apps on Linux
    simbox dev run        # build + install + launch on a simulator
    simbox dev metro      # start/stop Metro for Fast Refresh
    simbox dev ship       # build/sign/validate/upload releases

See [EXPO.md](EXPO.md) for the EAS path; `simbox dev` is the fully
local xtool path. `simbox dev --help` lists the rest (tests, flutter,
pod, real-device deploy via `simbox dev device`).

## 7. Environment variables (simbox/x86sim)

Observed in simbox/x86sim of this vintage — check upstream for the
current list before relying on obscure ones:

| Variable | What it steers |
| --- | --- |
| `SIMBOX_HOME` | simbox engine/data home (doctor hint: needs >= profile minimum free space). |
| `SIMBOX_PROFILE` | Default VM profile selection. |
| `SIMBOX_X86SIM_BIN` | Path to the x86sim binary. |
| `SIMBOX_SIMCTL_BIN` | Path to a simctl-compatible binary. |
| `SIMBOX_DISABLE_DIRECT_SIMCTL` | Disable direct simctl usage. |
| `X86SIM_DATA` | x86sim data directory override. |
| `X86SIM_MAX_DEVICES` | Cap on simultaneous devices. |
| `X86SIM_MIN_FREE_MEM` | Refuse boots below this free memory. |
| `X86SIM_MIN_RUNTIME_FREE_GB` | Disk preflight for runtime installs. |
| `X86SIM_BOOT_TIMEOUT` / `X86SIM_TIMEOUT` / `X86SIM_FETCH_TIMEOUT` | Boot/command/download timeouts. |

## 8. Where everything lives

| Path | What |
| --- | --- |
| `~/.config/simdrive/config.toml` | simdrive config (section 1). |
| `~/.local/share/simdrive/state.json` | Takeover gate state (`simdrive status` prints it). |
| `~/.local/share/simdrive/simdrive.log` | simdrive file log. |
| `~/.local/share/simdrive/icon.png` | Custom app icon copied by `simdrive icon FILE.png` (when set). |
| `$XDG_RUNTIME_DIR/simdrive/control.sock` | MCP control socket (desktop app ↔ `simdrive mcp`). |
| `~/.config/x86sim/serve-tokens.json` | x86sim serve tokens. **Secret.** |
| `~/.local/share/x86sim/var/device-<id>/` | Per-device simulator data (the big one). |
| `~/.local/share/x86sim/runtimes/` | Installed Apple simulator runtimes. |
| `~/.cache/x86sim/` | AOT/JIT caches. Reclaimable via `simbox native runtime delete`. |
| `~/Videos/simdrive/` | Session recordings (or your `screenshot_dir`). |

## 9. Recommended profile: 8 GB laptop

- One device at a time, from a shared-runtime iphone preset
  (`iphone-18-pro`); stop it when done (`simbox native stop`).
- Stream: Eco preset (540px/10fps) while iterating; Balanced
  (900/20) when checking detail. `stream_width=900, stream_fps=20`
  is the shipped default and the config we run daily.
- Fidelity: `fast` for iteration, `high` for screenshots.
- GPU: `auto` (see `simbox native gpus`); pin only to diagnose.
- simdrive: lean mode (`JSC_useJIT=0`) if RAM is the binding
  constraint; pause-on-hidden is on by default — minimize when not
  looking.
- Host: run `simbox doctor`; keep 20+ GiB free; consider
  `simbox host tune` suggestions one at a time, measuring after each.
- Freeze idle-but-wanted devices with `simbox turbo freeze` instead
  of stopping them, when reboot time matters more than the RAM.