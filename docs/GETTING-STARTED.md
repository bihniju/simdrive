# Getting started

From a bare Linux x86_64 machine to a live, drivable iOS simulator window.
Everything here was verified on an 8 GB RAM laptop (Intel HD 620, XFCE);
notes call out where that matters.

## What you need

| Requirement | Notes |
| --- | --- |
| Linux x86_64 | X11 or Wayland session |
| RAM | 8 GB works; simbox/x86sim uses roughly 1.4–2.8 GiB per device depending on preset, simdrive about 265 MB PSS. See [PERFORMANCE.md](PERFORMANCE.md). |
| Disk | At least 20 GB free recommended: sims/runtimes are large, and Rust build artifacts add several GB. Check with `packaging/doctor.sh`. |
| simbox | simdrive does not bundle it. Install from https://github.com/anshpay/simbox and follow its setup docs. |
| (Source builds only) | Rust stable, Bun (or Node 20+), WebKitGTK/GTK dev packages. |

## 1. Install simbox and verify it

    # upstream instructions: https://github.com/anshpay/simbox
    simbox doctor                # host readiness: disk, RAM, tools (add --json if you like)
    simbox native devices        # should run and list devices (possibly none yet)
    simbox native presets        # device presets you can create from

If `simbox` is not found, fix that first — simdrive is only a window and
control surface on top of it.

## 2. Install simdrive

Pick one:

**Release tarball (recommended)**

    tar xzf simdrive-<version>-linux-x86_64.tar.gz
    cd simdrive-<version>-linux-x86_64
    packaging/install.sh

This puts `simdrive-desktop` and the `simdrive` CLI in `~/.local/bin`,
plus the icon and Desktop/app-menu entries. Verify the download first with
`sha256sum -c simdrive-<version>-linux-x86_64.tar.gz.sha256`.

**AppImage (no system install)**

    ./simdrive-<version>-x86_64.AppImage            # GUI
    ./simdrive-<version>-x86_64.AppImage check      # CLI gate (exit 0/10)
    ./simdrive-<version>-x86_64.AppImage mcp        # MCP server for agents

If the AppImage refuses to run with a FUSE error, use
`APPIMAGE_EXTRACT_AND_RUN=1 ./simdrive-<version>-x86_64.AppImage`.

**From source**

    bun install --cwd apps/desktop
    bun run --cwd apps/desktop build
    cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml
    cargo build --release        # the CLI in target/release/simdrive

The frontend is embedded at compile time: rebuild it before every
`cargo build` if you changed anything under `apps/desktop/src`.

Then run the environment check (works from a source checkout or a release
tarball):

    packaging/doctor.sh

## 3. Create and boot a simulator

    simbox native create iphone18pro --preset <alias from presets>
    simbox native boot iphone18pro

Or skip the CLI: open simdrive and use **New simulator** on the home
screen — pick a preset/model/GPU and it boots for you.

## 4. Open simdrive and enter the device

    simdrive-desktop

The home screen lists the device with a live thumbnail. Press **Enter**
(or click the device in the rail). simdrive starts the x86sim serve if
needed, attaches the live stream, and you can drive it with mouse and
keyboard. The first human input flips the takeover gate to human
("YOU ARE DRIVING"); press **Release** to hand control back.

Sanity-check the gate from a terminal (this is what agents run):

    simdrive check    # exit 0 = agent may drive, exit 10 = human is driving
    simdrive status   # arbiter state as JSON

## 5. Next steps

- **Expo / React Native apps:** [EXPO.md](EXPO.md) — dev-client builds,
  Metro networking, installing `.app`/`.ipa` builds, troubleshooting.
- **Agents:** [MCP.md](MCP.md) — `simdrive mcp` exposes the device and the
  simdrive window itself (with a visible agent cursor) to MCP clients.
- **Something looks wrong:** [TROUBLESHOOTING.md](TROUBLESHOOTING.md).
- **Low RAM / weak GPU:** [PERFORMANCE.md](PERFORMANCE.md) — stream
  presets, lean mode, pause-on-hidden, and the measured footprint.
- **Every setting explained:** [SETTINGS.md](SETTINGS.md) — simdrive
  config file, simbox presets/GPU/fidelity/serve/turbo, environment
  variables, and where every file lives.

## Updating and uninstalling

- Tarball installs: download the new tarball and re-run
  `packaging/install.sh` (it overwrites the binaries in `~/.local/bin`).
- AppImage: delete the old file, keep the new one.
- Replace the app icon with any square PNG (64–4096 px): `simdrive icon my-icon.png`;
  `simdrive icon` shows the active one, `simdrive icon --reset` restores the
  built-in one. Relaunch simdrive to pick it up (see [SETTINGS.md](SETTINGS.md)).
- Remove desktop entries any time with `simdrive --uninstall-desktop`.
- User state lives in `~/.local/share/simdrive/` (gate file, logs) and
  config in `~/.config/simdrive/config.toml`; deleting those resets
  simdrive completely. Simulator data belongs to simbox/x86sim — manage
  it with `simbox native delete <name>`, not by hand.