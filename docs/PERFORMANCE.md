# Performance: why native, and how to stay fast on 8 GB

## Why not just use the browser control page?

x86sim serve ships a web UI, and it works. simdrive exists because driving
a simulator all day through a browser tab has structural costs a native
webview app avoids:

| | Browser page (x86sim web UI) | simdrive desktop |
| --- | --- | --- |
| Process model | A full browser: UI process, GPU process, network service, plus the tab's renderer | One WebView (WebKitGTK) where the operating system puts one; no second browser, no extensions, no other tabs |
| Measured footprint | **Not published as a head-to-head number** — a modern desktop browser with a video tab commonly holds well over 1 GB across its processes, and the tab competes with everything else in the browser | ~265 MB PSS total (measured below); ~215–240 MB in lean mode |
| Stability | The page is one tab among many: sleep/background throttling, GPU-process resets, and browser updates can freeze or reload the stream mid-session | Dedicated window; stream pauses only when you hide it, and resumes on return |
| Token handling | The control link carries a bearer token in the URL; anyone with the link (or the browser history) can drive the device | Tokens stay in the Rust backend, are never logged (redacted everywhere), and never reach the frontend |
| Mixed content | A page served over HTTPS cannot open a plain `ws://` stream; deployments end up proxying or downgrading | Frames arrive over a Tauri custom protocol (`stream://`); the WebSocket lives in Rust, so browser content rules never apply |
| Takeover gate | No concept of "the human is driving" — a web click and an agent click fight silently | First human input flips the arbiter file; `simdrive check` exits 10 and MCP/UI tools refuse with `HUMAN_DRIVING` |
| Native integration | No file drag-and-drop installs, no reusable thumbnails, no agent cursor of its own | Drag a `.app` onto a card to install; cached device thumbnails; visible blue agent cursor for MCP `ui.*` tools |
| Reactivity when hidden | Browsers throttle timers/rAF in background tabs, which stalls input pumps built on them | Visibility is explicit: hidden pauses the stream deliberately (see below) |

The web UI remains a fine zero-install way to peek at a device. simdrive
is the daily-driver window: predictable memory, an enforceable gate, and
local-file workflows.

## Measured footprint (this project, 7–8 GB laptop)

PSS (proportional set size) splits shared pages between processes;
summing RSS double-counts. Measured against a running iPhone 18 Pro
simulator at 896x1948:

| Process | PSS |
| --- | --- |
| `simdrive-desktop` (Rust + WebKit UI process) | ~87 MB |
| WebKit web process (Solid UI + canvas) | ~150 MB |
| WebKit network process | ~28 MB |
| **Total** | **~265 MB** |

Context that matters more than the headline number:

- A blank WebKitGTK 2.52 window on the same machine measures ~160 MB PSS.
  Most of the total is the webview floor, not simdrive; the app adds
  roughly 50–100 MB for UI, canvas and the frame pipeline.
- **Lean mode:** `JSC_useJIT=0 simdrive-desktop` brings the same window
  to ~215–240 MB. The UI is light enough that the difference is hard to
  notice; use it on very small machines.
- **Idle CPU:** 0% on a static screen (identical frames are dropped
  before they reach the canvas).
- Binaries: ~9.5 MB `simdrive-desktop` and ~9 MB `simdrive` CLI,
  stripped, frontend embedded. The AppImage is ~101 MB because it
  bundles the WebKitGTK system libraries.
- The simulator itself (simbox/x86sim) is the elephant: roughly
  1.4–2.8 GiB depending on preset. Budget for that first.

## Optimizations built into simdrive

- **Latest-frame-wins streaming.** Both JPEG and H.264 paths keep only
  the newest frame/queue tail. A slow window never builds a backlog of
  stale frames to decode.
- **Identical-frame dedupe (JPEG).** Hash-equal frames are dropped in
  Rust, so a static screen costs no repaints and no IPC.
- **H.264 with automatic fallback.** When WebCodecs is available the
  stream is H.264 (much less bandwidth and decode work than JPEG);
  any decoder failure reconnects as JPEG and toasts why.
- **Pause-on-hidden.** Minimizing or hiding the window disconnects the
  stream entirely; returning reconnects with a keyframe. No decode, no
  socket, no canvas work while you are not looking at it.
- **One stream at a time.** Only the entered device streams. Home
  thumbnails are cached screenshots (12 s TTL), not live streams.
- **Thumbnail cache in Rust.** Home screenshots are taken at most every
  12 s per device in the backend and served by a custom `thumb://`
  protocol; the frontend never re-encodes or touches the filesystem.
- **Tokens never cross to the frontend.** Serve host/token stay in
  Rust; logs and UI output are token-redacted.
- **Release profile.** `lto = "fat"`, `codegen-units = 1`, `strip =
  true`, `panic = "abort"` — small binaries, fast startup.
- **No runtime Node/Electron.** The shipped app is Rust + the system
  webview. (Bun/Node are build-time only, for the Solid frontend.)

## Tuning an 8 GB laptop

1. **Stream preset:** use the top-bar gauge. Eco (540px/10fps) is the
   right default on integrated GPUs and slow disks; Balanced
   (900px/20fps) is the shipped default; High (1200px/30fps) only if
   the machine stays cool and responsive.
2. **One simulator at a time.** Each booted device costs 1.4 GiB+;
   stop devices you are not using (`simbox native stop <name>` or the
   Stop button). simdrive already streams only the entered device.
3. **Lean mode** if RAM is tight: `JSC_useJIT=0 simdrive-desktop`
   (set it in the `.desktop` entry's `Exec=` line if you want it always).
4. **GPU selector:** in System settings you can pin a device to a GPU
   (or CPU). On Intel iGPUs `auto` is usually right; a mis-detected
   GPU can cost more than it saves — the GPU list in the System tab
   shows what simbox detected.
5. **Builds:** compile with limited parallelism on small machines
   (`cargo build --release -j 2`). Avoid keeping debug builds around:
   `target/` directories are gigabytes. `cargo clean` in the crate
   you are not using frees the most.
6. **Disk:** simulators, runtimes and AOT caches are the big consumers.
   Keep 20 GB+ free; builds and image extractions fail oddly before
   they fail obviously when the disk fills.
7. **Close the browser tab.** If you also keep the x86sim web UI open
   "just in case", you are paying for two viewers. Use one.

## simbox-side notes worth knowing

- `simbox native serve status` shows the serve pid/port and the
  control/view-only links. simdrive starts serve automatically when
  you enter a device and serve is not running.
- Fidelity settings (System tab / `simbox native fidelity`) trade
  render quality for host load; drop fidelity before dropping stream
  width if text stays readable.
- AOT (ahead-of-time translation) queues in the background after
  installs; the first launch of a freshly installed app can be slow
  while it catches up. `simbox native aot` shows queue state.
- VM profiles in simbox (full macOS guests) document their own sweet
  spot at 4 vCPU / 8 GiB; the native darling-based sims simdrive
  targets need less and boot far faster.