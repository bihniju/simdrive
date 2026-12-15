import { invoke, runAction, sleep, withRetry, type Config, type Device, type ServeInfo } from "./api";
import { pushLog, setState, state, toast, type Gate } from "./store";

export function applyTheme(theme: string) {
  const systemDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const dark = theme === "dark" || (theme === "system" && systemDark);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  document.documentElement.dataset.motion = state.config.reduce_motion ? "reduced" : "full";
}

export async function refreshDevices(): Promise<Device[]> {
  try {
    const devices = await withRetry(() => invoke<Device[]>("list_devices"), 3, 400);
    setState("devices", devices);
    return devices;
  } catch (err) {
    pushLog("list devices failed: " + String(err), "err");
    toast("error", "Could not list simulators");
    return [];
  }
}

export async function boot() {
  try {
    const cfg = await invoke<Config>("config_get");
    setState("config", cfg);
    applyTheme(cfg.theme);
  } catch (err) {
    pushLog("config load failed: " + String(err), "err");
  }
  try {
    setState("gate", await invoke<Gate>("gate_mode"));
  } catch (err) {
    pushLog("gate read failed: " + String(err), "err");
  }
  const devices = await refreshDevices();
  if (devices.length > 0) {
    const preferred = state.config.last_device && devices.some((d) => d.name === state.config.last_device)
      ? state.config.last_device
      : devices[0].name;
    setState("current", preferred);
    if (state.config.attach_on_start) await enterDevice(preferred);
  }
}

let h264Support: boolean | null = null;

/** Probe WebCodecs once; the answer is cached for the session. */
export async function canUseH264(): Promise<boolean> {
  if (h264Support !== null) return h264Support;
  h264Support = false;
  const vd = (window as unknown as { VideoDecoder?: { isConfigSupported?: (c: unknown) => Promise<{ supported?: boolean }> } }).VideoDecoder;
  pushLog("h264 probe: decoder=" + !!vd?.isConfigSupported + " secure=" + window.isSecureContext);
  if (!vd?.isConfigSupported) return h264Support;
  try {
    const res = await vd.isConfigSupported({
      codec: "avc1.42E01E",
      codedWidth: 896,
      codedHeight: 1948,
      optimizeForLatency: true,
    });
    h264Support = !!res?.supported;
  } catch {
    h264Support = false;
  }
  pushLog("h264 probe: " + (h264Support ? "supported" : "unsupported"), h264Support ? "ok" : "log");
  return h264Support;
}

export async function fallbackToJpeg(reason: string) {
  if (state.codec === "jpeg") return;
  h264Support = false;
  pushLog("h264 disabled: " + reason, "err");
  toast("warn", "H.264 unavailable — continuing with JPEG");
  if (state.current) await enterDevice(state.current, { codec: "jpeg" });
}

export async function installBundle(device: string, path: string) {
  if (!path.toLowerCase().endsWith(".app")) {
    toast("error", "Only .app bundles can be installed");
    return;
  }
  const name = path.split("/").pop() || path;
  pushLog("install " + path + " on " + device);
  toast("info", "Installing " + name + " on " + device + "…", 8000);
  try {
    await runAction("install", { device, path });
  } catch (err) {
    toast("error", "Install: " + String(err));
  }
}

export async function enterDevice(name: string, opts: { codec?: "jpeg" | "h264" } = {}) {
  const useH264 = opts.codec !== "jpeg" && (await canUseH264());
  setState("codec", useH264 ? "h264" : "jpeg");
  if (state.view === "viewer" && state.current && state.current !== name) {
    await invoke("stream_disconnect").catch(() => {});
  }
  setState("current", name);
  setState("view", "viewer");
  setState("frame", null);
  setState("snapshot", null);
  setState("stream", { connected: false, error: null, fps: 0, w: 0, h: 0, lastFrameAt: 0 });
  pushLog("entering " + name);
  try {
    let info: ServeInfo;
    try {
      info = await withRetry(() => invoke<ServeInfo>("serve_info", { device: name }), 3, 500);
    } catch (err) {
      if (!String(err).toLowerCase().includes("serve not running")) throw err;
      pushLog("serve is not running; starting it", "log");
      await runAction("serveStart", {});
      await sleep(3500);
      info = await withRetry(() => invoke<ServeInfo>("serve_info", { device: name }), 4, 700);
    }
    setState("serveHost", info.host);
    await invoke("stream_connect", {
      device: name,
      width: state.config.stream_width,
      fps: state.config.stream_fps,
      host: info.host,
      token: info.token,
      codec: useH264 ? "h264" : "jpeg",
    });
    pushLog("stream attached via " + info.host, "ok");
    void refreshLock();
  } catch (err) {
    const msg = String(err);
    setState("stream", "error", msg);
    pushLog("stream attach failed: " + msg, "err");
    toast("error", "Stream attach failed: " + msg);
  }
}

export async function retryStream() {
  if (state.current) await enterDevice(state.current);
}

export async function leaveViewer() {
  await invoke("stream_disconnect").catch(() => {});
  setState("view", "home");
  setState("frame", null);
  setState("snapshot", null);
  setState("stream", { connected: false, error: null, fps: 0, w: 0, h: 0, lastFrameAt: 0 });
}

export async function act(kind: string, payload: Record<string, unknown> = {}, withDevice = true) {
  const p: Record<string, unknown> = { ...payload };
  if (withDevice) {
    if (!state.current) {
      toast("warn", "Select a device first");
      return;
    }
    p.device = state.current;
  }
  try {
    await runAction(kind, p);
  } catch (err) {
    pushLog(kind + " failed: " + String(err), "err");
    toast("error", kind + ": " + String(err));
  }
}

export async function refreshLock() {
  if (!state.current) return;
  try {
    const locked = await invoke<boolean>("device_locked", { device: state.current });
    setState("locked", locked);
  } catch {
    // A snapshot event will correct the state when one arrives.
  }
}

export async function toggleLock() {
  if (!state.current) return;
  const wasLocked = !!state.locked;
  if (wasLocked) {
    pushLog("unlocking device (home)…");
    await act("button", { button: "home" });
  } else {
    pushLog("locking device…");
    await act("button", { button: "lock" });
  }
  // The worker runs the simbox command asynchronously; poll the AX
  // snapshot until the lock state actually flips (or give up).
  for (let i = 0; i < 6; i++) {
    await sleep(1500);
    await refreshLock();
    if (!!state.locked === !wasLocked) break;
  }
}

export async function takeover() {
  if (state.gate === "human") return;
  setState("gate", "human");
  try {
    await invoke("gate_takeover", { device: state.current });
    pushLog("takeover: you are driving; agents should pause (simdrive check = 10)", "ok");
  } catch (err) {
    pushLog("takeover failed: " + String(err), "err");
  }
}

export async function release() {
  try {
    await invoke("gate_release", { device: state.current });
    setState("gate", "agent");
    pushLog("released: agent may drive again (simdrive check = 0)", "ok");
  } catch (err) {
    pushLog("release failed: " + String(err), "err");
    toast("error", "Release failed: " + String(err));
  }
}

export async function saveConfig(cfg: Config) {
  try {
    await invoke("config_set", { config: cfg });
    setState("config", cfg);
    applyTheme(cfg.theme);
    toast("ok", "Settings saved");
  } catch (err) {
    toast("error", "Save failed: " + String(err));
  }
}

export async function bootAndEnter(name: string) {
  await act("quickEnter", { device: name }, false);
  toast("info", "Booting " + name + "…");
  for (let i = 0; i < 40; i++) {
    await sleep(1500);
    const devices = await refreshDevices();
    const d = devices.find((x) => x.name === name);
    if (d && (d.state === "running" || d.state === "booted")) {
      await enterDevice(name);
      return;
    }
  }
  toast("warn", name + " is still booting; enter it when it shows running");
}
