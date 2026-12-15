import { createMemo, For, Show } from "solid-js";
import { bootAndEnter, enterDevice, refreshDevices } from "../lib/actions";
import { setState, state } from "../lib/store";
import { Icon } from "./Icon";

function stateClass(s: string) {
  if (s === "running" || s === "booted") return "running";
  if (s === "starting") return "starting";
  return "stopped";
}

export function Rail() {
  const enter = (name: string, running: boolean) => {
    if (running) void enterDevice(name);
    else void bootAndEnter(name);
  };
  const visible = createMemo(() => {
    const q = state.query.trim().toLowerCase();
    if (!q) return state.devices;
    return state.devices.filter((d) =>
      (d.name + " " + (d.model || "") + " " + (d.os || "")).toLowerCase().includes(q),
    );
  });
  return (
    <aside class="rail">
      <div class="brand">
        <span class="brand-mark">s</span>
        <span>simdrive</span>
      </div>
      <div class="rail-label">
        <span>Simulators</span>
        <button class="icon-btn" title="Refresh devices" onClick={() => void refreshDevices()}><Icon name="refresh" size={14} /></button>
      </div>
      <div class="rail-list">
        <For each={visible()}>
          {(d) => (
            <button
              class={"rail-item" + (state.current === d.name && state.view === "viewer" ? " active" : "")}
              onClick={() => enter(d.name, d.state === "running" || d.state === "booted")}
              title={d.name}
            >
              <span class={"state-dot " + stateClass(d.state)} />
              <span class="meta">
                <span class="name">{d.name}</span>
                <span class="sub">{(d.model || "iOS") + " · " + (d.state || "unknown")}</span>
              </span>
            </button>
          )}
        </For>
        <Show when={state.devices.length === 0}>
          <div class="hint" style={{ padding: "8px 10px" }}>No simulators found.</div>
        </Show>
        <Show when={state.devices.length > 0 && visible().length === 0}>
          <div class="hint" style={{ padding: "8px 10px" }}>No match for “{state.query.trim()}”.</div>
        </Show>
      </div>
      <div class="rail-actions">
        <button class="btn ghost wide" onClick={() => setState("newDeviceOpen", true)}>
          <Icon name="plus" size={14} /><span class="label">New simulator</span>
        </button>
      </div>
      <div class="rail-foot">
        <span class="serve" title={state.serveHost || ""}>{state.serveHost ? "serve " + state.serveHost : "stream idle"}</span>
        <span>{state.devices.length} device{state.devices.length === 1 ? "" : "s"}</span>
      </div>
    </aside>
  );
}
