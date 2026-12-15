import { createEffect, createSignal, For, Show } from "solid-js";
import { act, refreshDevices, saveConfig } from "../lib/actions";
import type { Config } from "../lib/api";
import { setState, state, toast } from "../lib/store";
import { Modal } from "./ui";

export function NewDeviceDialog() {
  const [name, setName] = createSignal("");
  const [preset, setPreset] = createSignal("");
  const [model, setModel] = createSignal("");
  const [gpu, setGpu] = createSignal("");

  createEffect(() => {
    if (!state.newDeviceOpen) return;
    setName("");
    setPreset("");
    setModel("");
    setGpu("");
    void act("presets", {}, false);
    void act("models", { platform: "ios" }, false);
    void act("gpus", {}, false);
  });

  const create = () => {
    const n = name().trim();
    if (!n) { toast("warn", "Give the simulator a name"); return; }
    void act("createFull", {
      device: n,
      preset: preset() || null,
      model: model() || null,
      gpu: gpu() || null,
    }, false);
    setState("newDeviceOpen", false);
    toast("info", "Creating " + n + "…");
    window.setTimeout(() => void refreshDevices(), 5000);
  };

  return (
    <Show when={state.newDeviceOpen}>
      <Modal title="New simulator" onClose={() => setState("newDeviceOpen", false)} footer={
        <>
          <button class="btn ghost" onClick={() => setState("newDeviceOpen", false)}>Cancel</button>
          <button class="btn primary" onClick={create}>Create & boot</button>
        </>
      }>
        <label class="field">
          <span class="field-label">Name</span>
          <input class="input" placeholder="my-iphone" value={name()} onInput={(e) => setName(e.currentTarget.value)} />
        </label>
        <label class="field">
          <span class="field-label">Preset</span>
          <select class="select" value={preset()} onChange={(e) => setPreset(e.currentTarget.value)}>
            <option value="">default</option>
            <For each={state.presets}>
              {(p) => <option value={p.alias}>{p.alias + " · " + p.model + " · " + p.resolution}</option>}
            </For>
          </select>
        </label>
        <label class="field">
          <span class="field-label">Model</span>
          <select class="select" value={model()} onChange={(e) => setModel(e.currentTarget.value)}>
            <option value="">from preset</option>
            <For each={state.models}>
              {(m) => <option value={m.identifier}>{m.name + " · " + m.resolution}</option>}
            </For>
          </select>
        </label>
        <label class="field">
          <span class="field-label">GPU</span>
          <select class="select" value={gpu()} onChange={(e) => setGpu(e.currentTarget.value)}>
            <option value="">auto</option>
            <For each={state.gpus}>
              {(g) => <option value={g.name}>{g.name + " (" + g.gpu_type + ")"}</option>}
            </For>
          </select>
        </label>
        <div class="hint">The device boots after creation; the list refreshes automatically.</div>
      </Modal>
    </Show>
  );
}

export function SettingsDialog() {
  const [width, setWidth] = createSignal(900);
  const [fps, setFps] = createSignal(20);
  const [theme, setTheme] = createSignal("dark");
  const [dir, setDir] = createSignal("");
  const [host, setHost] = createSignal("");
  const [token, setToken] = createSignal("");
  const [attach, setAttach] = createSignal(false);
  const [reduceMotion, setReduceMotion] = createSignal(false);

  createEffect(() => {
    if (!state.settingsOpen) return;
    const c = state.config;
    setWidth(c.stream_width);
    setFps(c.stream_fps);
    setTheme(c.theme);
    setDir(c.screenshot_dir || "");
    setHost(c.serve_host || "");
    setToken(c.serve_token || "");
    setAttach(c.attach_on_start);
    setReduceMotion(!!c.reduce_motion);
  });

  const save = () => {
    const cfg: Config = {
      ...state.config,
      stream_width: Math.max(240, Math.min(2000, Number(width()) || 900)),
      stream_fps: Math.max(1, Math.min(60, Number(fps()) || 20)),
      theme: theme(),
      screenshot_dir: dir().trim() || null,
      serve_host: host().trim() || null,
      serve_token: token().trim() || null,
      attach_on_start: attach(),
      reduce_motion: reduceMotion(),
    };
    void saveConfig(cfg);
    setState("settingsOpen", false);
  };

  return (
    <Show when={state.settingsOpen}>
      <Modal title="Settings" onClose={() => setState("settingsOpen", false)} footer={
        <>
          <button class="btn ghost" onClick={() => setState("settingsOpen", false)}>Cancel</button>
          <button class="btn primary" onClick={save}>Save</button>
        </>
      }>
        <div class="grid2">
          <label class="field">
            <span class="field-label">Stream width</span>
            <input class="input" type="number" min="240" max="2000" value={width()} onInput={(e) => setWidth(Number(e.currentTarget.value))} />
          </label>
          <label class="field">
            <span class="field-label">Stream FPS</span>
            <input class="input" type="number" min="1" max="60" value={fps()} onInput={(e) => setFps(Number(e.currentTarget.value))} />
          </label>
        </div>
        <label class="field">
          <span class="field-label">Theme</span>
          <select class="select" value={theme()} onChange={(e) => setTheme(e.currentTarget.value)}>
            <option value="dark">Dark</option>
            <option value="light">Light</option>
            <option value="system">System</option>
          </select>
        </label>
        <label class="field">
          <span class="field-label">Screenshot directory</span>
          <input class="input" placeholder="~/Pictures" value={dir()} onInput={(e) => setDir(e.currentTarget.value)} />
        </label>
        <div class="grid2">
          <label class="field">
            <span class="field-label">Remote serve host</span>
            <input class="input" placeholder="127.0.0.1:7380" value={host()} onInput={(e) => setHost(e.currentTarget.value)} />
          </label>
          <label class="field">
            <span class="field-label">Serve token</span>
            <input class="input" type="password" placeholder="control token" value={token()} onInput={(e) => setToken(e.currentTarget.value)} />
          </label>
        </div>
        <label class="check">
          <input type="checkbox" checked={attach()} onChange={(e) => setAttach(e.currentTarget.checked)} />
          Attach to the last device on launch
        </label>
        <label class="check">
          <input type="checkbox" checked={reduceMotion()} onChange={(e) => setReduceMotion(e.currentTarget.checked)} />
          Reduce motion (disable UI animations)
        </label>
        <div class="hint">The token is stored in your user config file and never written to logs.</div>
      </Modal>
    </Show>
  );
}
