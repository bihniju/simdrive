# simdrive UI redesign

Goal: a desktop UI in the class of the OpenCode desktop and Expo Orbit:
device-first, live previews, one obvious primary action per screen, and a
consistent design-token system. Reference patterns only — no code is copied
from those projects.

## Evidence gathered

- Upstream OpenCode Desktop is Electron + SolidJS; the Rune build on the
  maintainer machine is a Tauri (Rust) shell and measured about 250 MB PSS
  (WebKitGTK's blank-window floor there is about 160 MB).
- Expo Orbit is a simulator manager: device list, live preview, instant
  app launch via file picker or drag-and-drop. Linux is not supported there;
  simdrive adopts the interaction pattern, not the code.
- The x86sim serve web UI already proves a browser can decode the JPEG
  stream and send touch at full speed.

## Stack decision (gated)

Tauri 2 shell + Solid frontend, reusing simdrive-core for all simbox,
stream, arbiter and config logic. Gate: the spike must measure at most
300 MB PSS on the maintainer machine (the original gate was 200 MB, revised
  after measuring WebKit's ~160 MB blank-window floor); otherwise the egui shell (about
70 MB) remains the shipped UI and gets the same token-driven redesign.
  Measured PSS for the final Tauri build is ~265 MB. The gate was revised to
  300 MB by explicit choice after the measurement. See the Status section.

## Layout (Orbit-inspired, one window)

    +--------+-----------------------------------+------------------+
    | rail   |  canvas / home grid               | inspector tabs   |
    | logo   |  (live device, aspect preserved)  | Controls | Apps  |
    | Home   |                                   | AX | System      |
    | devices|  takeover banner when human       | Console          |
    | cards  |                                   |                  |
    | + New  +-----------------------------------+------------------+
    | host   |  bottom drawer (log/console)      |                  |
    +--------+-----------------------------------+------------------+

- Left rail: navigation (Home, Viewer), device cards with state dot,
  model, and a low-rate screenshot thumbnail while Home is visible;
  New Device button; host footer (serve pid, free RAM/disk).
- Center: the entered device. Home replaces it with a device grid:
  big Enter card per device, create-device form, host health cards.
- Right inspector: tabbed sections mirroring the egui panel groups
  (Controls, Apps, AX tree with overlay toggle, System, Console).
- Bottom drawer: session log and console output, collapsible to zero
  height; collapsed by default in the viewer.
- Top bar: device selector, agent/human pill, Release button, stream
  stats (fps, frame size), settings. Human takeover shows an amber
  banner over the canvas and flips the pill.

## Design tokens (single source, adapted from expo-design-system)

Every repeated visual value is a token; components import tokens, screens
import components. No hardcoded hex, font sizes or spacing outside the
token file (one-off optical nudges allowed with a comment).

    colors:  bg        #14161c (window)   panel    #1b1e26
             canvasbg  #1c1e24            border   #262a35 / #363c4d
             label     #e8eaf0            muted    #8b93a7
             accent    #ff8a2a (brand)    ok       #50c878
             warn      #ffaa3c            danger   #e0564b
    spacing: 4pt grid — xs 4, sm 8, md 12, lg 16, xl 24, xxl 32
    radius:  sm 6, md 10, lg 14, pill 999
    type:    Inter (bundled); title 20/600, heading 15/600,
             body 13/400, small 12/400, mono 11/400 for logs
    motion:  fast 120ms (press), base 220ms (panels/drawer), slow 360ms

Light theme mirrors the same token names with light values; components
never reference raw colors.

## Component contract

Primitives (each: variants, sizes sm/md, states default/hover/disabled/
busy, last-merged style override, accessible label):

- Button (primary / secondary / ghost / destructive)
- IconButton (icon-only always carries an aria-label)
- Card, Badge (state dot + label), Pill (agent/human gate)
- SegmentedControl (stream quality, fidelity, tabs)
- Toggle, SliderRow (fold angle), TextField, SearchField
- DeviceCard (thumbnail, state, primary Enter action, overflow menu)
- Toast stack (errors also land in the log; never toast-only)
- ConfirmDialog (destructive actions only: delete device, unenroll)

A view earns promotion into the shared set when it appears in two or more
screens with a nameable role; one-off screen fragments stay colocated.

## Anti-patterns to avoid (from the expo-design-system audit list)

- Everything-as-cards: group with background and hairlines, not boxes
  inside boxes inside boxes.
- Emoji iconography: use an icon set (Lucide) consistently.
- Spinner-everywhere: every screen has loaded/empty/error states; the
  viewer keeps showing the last frame instead of blanking.
- Decorative hero headers pushing the primary task below the fold: the
  device IS the hero on the viewer screen.

## Interaction requirements

- Primary viewer action: click/tap the canvas — first touch takes over
  from the agent (gate flips, banner appears), drags become swipes,
  wheel scrolls, typing goes to the focused device field.
- Keyboard: Ctrl+1 Home, Ctrl+2 Viewer, F5 AX snapshot; canvas keys only
  while driving and not typing in a form field.
- Every destructive or hard-to-reverse control (delete, stop, unenroll,
  serve stop) confirms; every long action (boot, install, create) shows
  progress in the log drawer and can be followed there.
- Tokens never render: serve URLs in the UI are shown redacted.

## Status (v0.2.0)

Shipped as specified, except for the RAM gate. The spike first measured
~396 MB, but that was a Vite dev-server artifact; the "109 MB" reading that
justified overriding the gate was not reproducible — it did not account for
WebKit's PSS. The same window measures ~265 MB PSS
(87 MB Rust/UI process + 150 MB WebKit web + 28 MB network). The original
200 MB gate is not reachable with a webview: a blank WebKitGTK window
already costs ~160 MB here. The gate was revised to 300 MB by explicit
choice, Tauri 2 + Solid is the shipped UI, and the egui shell is retired.

Implemented from this spec:

- Rail with device list, state dots, New simulator, serve footer.
- Home grid with Enter / Boot & enter, Stop, confirmed Delete, and a
  host card (serve status, memory, start/stop, control link).
- Viewer: canvas touch/move/up, wheel, HID keys, text, AX overlay drawn
  on the canvas, amber takeover banner, `idle` FPS when frames stop.
- Inspector tabs: Controls, Apps, AX (filter + tap by ref), System
  (lifecycle, serve, GPU, diagnostics, Xcode, raw console), Console.
- Bottom log drawer, collapsed by default in the viewer.
- Toasts, confirm dialog, settings dialog, `Ctrl+1` / `Ctrl+2` / `F5` /
  `Esc`, dark/light/system themes from tokens.

Deviations, and why:

- **No device thumbnails on Home.** Polling a screenshot per device costs
  more CPU than the feature is worth on a 7 GB laptop, and a stale
  thumbnail is worse than none. The state dot and model line carry the
  information; the viewer is one click away.
- **No device search field.** The rail lists every device and scrolls;
  search becomes worthwhile past ~20 devices.
- **Drag-and-drop `.app` install is not wired in the Tauri shell yet.**
  The path field and the `install` action work; file-drop needs the Tauri
  drag-drop event plus path validation, tracked as a follow-up.
- **Watch pairing and gestures** exist in the backend (`pair`, `unpair`,
  `pairs`, `gesture`) but have no inspector UI yet.

## Status (v0.3)

The four v0.2 deviations above are resolved:

- **Thumbnails on Home** - the Rust side screenshots running devices at
  most every 12 s while Home is mounted and serves the PNG through
  `thumb://localhost/<id>.png?v=<version>`; the card falls back to the
  phone glyph.
- **Device search** - `state.query` filters both the rail and the grid,
  with `Ctrl+F` focus and an empty-result hint with Clear search.
- **Drag-and-drop install** - Tauri drag events show a full-window
  overlay; dropping a `.app` installs it on the card under the pointer
  (or on the open device in the viewer) through the existing install
  action.
- **Watch pairing UI** - a Watch inspector tab with watch/phone pickers,
  pair, activate, together toggle and unpair; pairs refresh after every
  mutation. Gestures remain in Controls.

Also added in v0.3:

- **H.264 stream** through WebCodecs (avcC description, length-prefixed
  samples, monotonic timestamps) with automatic JPEG fallback.
- **MCP server + agent cursor** - `simdrive mcp` exposes device and
  `ui.*` tools; the UI draws a blue virtual pointer that moves to the
  target, ripples on click and dims while a human holds the gate. The
  agent never moves the real OS cursor and never steals focus.