import { createSignal, For, onCleanup, Show } from "solid-js";
import { enterDevice, leaveViewer, release } from "../lib/actions";
import { invoke } from "../lib/api";
import { pushLog, setState, state } from "../lib/store";
import { Icon } from "./Icon";

const isRunning = (s: string) => s === "running" || s === "booted";

export function TopBar() {
  const device = () => state.devices.find((d) => d.name === state.current);
  const [now, setNow] = createSignal(Date.now());
  const [pick, setPick] = createSignal(false);
  const ticker = window.setInterval(() => setNow(Date.now()), 1000);
  onCleanup(() => window.clearInterval(ticker));
  const osText = () => (device()?.os || "").replace(/\s*\([^)]*\)\s*$/, "");
  const fpsText = () => {
    if (!state.stream.lastFrameAt) return "connecting…";
    const idle = now() - state.stream.lastFrameAt > 1500;
    const codec = state.codec === "h264" ? "H.264" : "JPEG";
    return (idle ? "idle" : state.stream.fps + " fps") + " · " + state.stream.w + "×" + state.stream.h + " · " + codec;
  };
  const choose = (name: string) => {
    setPick(false);
    if (name !== state.current) void enterDevice(name);
  };
  return (
    <header class="topbar">
      <Show when={state.view === "viewer"}>
        <button class="icon-btn" title="Back to simulators" onClick={() => void leaveViewer()}><Icon name="chevron-left" /></button>
      </Show>
      <div class="title-block">
        <Show when={state.view === "viewer" && state.current} fallback={<div class="title">Simulators</div>}>
          <button class="title-btn" title="Switch simulator" onClick={() => setPick(!pick())}>
            <span>{state.current}</span>
            <Icon name="chevron-down" size={12} />
          </button>
          <Show when={pick()}>
            <div class="menu-backdrop" onClick={() => setPick(false)} />
            <div class="device-menu">
              <div class="section-title">Switch simulator</div>
              <For each={state.devices} fallback={<div class="hint">No simulators found.</div>}>
                {(d) => (
                  <button
                    class={"device-menu-item" + (d.name === state.current ? " active" : "")}
                    onClick={() => choose(d.name)}
                  >
                    <span class={"state-dot " + (isRunning(d.state) ? "running" : "stopped")} />
                    <span class="name">{d.name}</span>
                    <span class="sub">{d.model || d.os || d.state}</span>
                  </button>
                )}
              </For>
              <div class="menu-sep" />
              <button class="device-menu-item" onClick={() => { setPick(false); void leaveViewer(); }}>
                <Icon name="grid" size={13} />
                <span class="name">All simulators</span>
              </button>
            </div>
          </Show>
        </Show>
        <div class="subtitle">
          {state.view === "viewer"
            ? ((device()?.model || "iOS") + (osText() ? " · " + osText() : ""))
            : state.devices.length + " device" + (state.devices.length === 1 ? "" : "s") + " · local simbox"}
        </div>
      </div>
      <Show when={state.view === "viewer"}>
        <span class={"pill" + (state.gate === "human" ? " human" : "")}>
          <span class="pulse" />
          {state.gate === "human" ? "YOU ARE DRIVING" : "AGENT DRIVING"}
        </span>
        <span class="stats">{fpsText()}</span>
        <button class="icon-btn" title="Force keyframe" onClick={() => void invoke("stream_keyframe").catch((e) => pushLog("keyframe: " + String(e), "err"))}><Icon name="refresh" size={14} /></button>
        <button class="btn" disabled={state.gate === "agent"} title="Hand control back to the agent" onClick={() => void release()}>Release</button>
      </Show>
      <Show when={state.view === "home"}>
        <div class="spacer" />
      </Show>
      <button class="icon-btn" title="Command palette (Ctrl+K)" onClick={() => setState("paletteOpen", true)}><Icon name="command" /></button>
      <button class="icon-btn" title="Settings" onClick={() => setState("settingsOpen", true)}><Icon name="sliders" /></button>
    </header>
  );
}
