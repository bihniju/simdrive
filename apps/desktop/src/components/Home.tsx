import { For, Show } from "solid-js";
import { act, bootAndEnter, enterDevice, refreshDevices } from "../lib/actions";
import { setState, state } from "../lib/store";
import { Icon } from "./Icon";

export function Home() {
  const host = () => state.hostInfo;
  const confirmDelete = (name: string) => {
    setState("confirm", {
      text: "Delete " + name + "? The simulator and its data are removed.",
      action: () => { void act("delete", { device: name, stopFirst: true }, false).then(() => setTimeout(() => void refreshDevices(), 2500)); },
    });
  };
  return (
    <div class="home">
      <div class="home-head">
        <div>
          <h1>Simulators</h1>
          <p>Pick a device to watch and co-drive. Everything runs locally through simbox.</p>
        </div>
        <div class="spacer" />
        <button class="btn" onClick={() => void refreshDevices()}><Icon name="refresh" size={14} />Refresh</button>
        <button class="btn primary" onClick={() => setState("newDeviceOpen", true)}><Icon name="plus" size={14} />New simulator</button>
      </div>

      <Show when={state.devices.length > 0} fallback={
        <div class="empty">
          <Icon name="phone" size={28} />
          <div>No simulators yet. Create one to get started.</div>
          <button class="btn primary" onClick={() => setState("newDeviceOpen", true)}><Icon name="plus" size={14} />New simulator</button>
        </div>
      }>
        <div class="device-grid">
          <For each={state.devices}>
            {(d) => {
              const running = () => d.state === "running" || d.state === "booted";
              return (
                <div class="card device-card">
                  <div class="head">
                    <div class="icon"><Icon name="phone" size={20} /></div>
                    <div style={{ "min-width": 0 }}>
                      <div class="name">{d.name}</div>
                      <div class="sub">{(d.model || "iOS") + " · " + (d.os || "")}</div>
                    </div>
                    <div class="spacer" />
                    <span class={"badge " + (running() ? "ok" : "warn")}>{d.state || "unknown"}</span>
                  </div>
                  <div class="actions">
                    <Show when={running()} fallback={
                      <button class="btn primary" style={{ flex: 1 }} onClick={() => void bootAndEnter(d.name)}>
                        <Icon name="power" size={13} />Boot & enter
                      </button>
                    }>
                      <button class="btn primary" style={{ flex: 1 }} onClick={() => void enterDevice(d.name)}>
                        <Icon name="play" size={13} />Enter
                      </button>
                      <button class="btn" onClick={() => void act("stop", { device: d.name }, false)}><Icon name="stop" size={13} />Stop</button>
                    </Show>
                    <button class="btn danger" title="Delete simulator" onClick={() => confirmDelete(d.name)}><Icon name="trash" size={13} /></button>
                  </div>
                </div>
              );
            }}
          </For>
        </div>
      </Show>

      <div class="card pad" style={{ "margin-top": "24px" }}>
        <div class="row" style={{ "margin-bottom": "8px" }}>
          <div class="section-title" style={{ margin: 0 }}>Host</div>
          <div class="spacer" />
          <button class="btn sm" onClick={() => void act("hostInfo", {}, false)}><Icon name="refresh" size={12} />Refresh</button>
          <button class="btn sm" onClick={() => void act("serveStart", {}, false)}><Icon name="play" size={12} />Start serve</button>
          <button class="btn sm danger" onClick={() => void act("serveStop", {}, false)}><Icon name="stop" size={12} />Stop serve</button>
          <button class="btn sm" onClick={() => void act("serveLink", { control: true }, false)}><Icon name="external" size={12} />Show link</button>
        </div>
        <pre class="host-pre">{host() || "Press Refresh to read serve status and host memory."}</pre>
      </div>
    </div>
  );
}
