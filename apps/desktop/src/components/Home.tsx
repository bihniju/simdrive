import { createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { invoke, sleep, type Device } from "../lib/api";
import { act, bootAndEnter, enterDevice, refreshDevices } from "../lib/actions";
import { pushLog, setState, state } from "../lib/store";
import { Icon } from "./Icon";

const isRunning = (d: Device) => d.state === "running" || d.state === "booted";

export function Home() {
  const host = () => state.hostInfo;
  const [thumbs, setThumbs] = createSignal<Record<string, number>>({});

  const filtered = createMemo(() => {
    const q = state.query.trim().toLowerCase();
    if (!q) return state.devices;
    return state.devices.filter((d) =>
      (d.name + " " + (d.model || "") + " " + (d.os || "") + " " + (d.state || ""))
        .toLowerCase()
        .includes(q),
    );
  });

  const thumbUrl = (d: Device) =>
    "thumb://localhost/" + encodeURIComponent(d.id) + ".png?v=" + (thumbs()[d.id] || 0);

  onMount(() => {
    let stop = false;
    let warned = false;
    const tick = async () => {
      while (!stop) {
        for (const d of state.devices) {
          if (stop) break;
          if (!isRunning(d) || !d.id) continue;
          try {
            const v = await invoke<number>("thumb_get", { device: d.name, key: d.id });
            setThumbs((m) => (m[d.id] === v ? m : { ...m, [d.id]: v }));
          } catch (err) {
            if (!warned) {
              warned = true;
              pushLog("thumbnail: " + String(err), "log");
            }
          }
          await sleep(250);
        }
        for (let i = 0; i < 16 && !stop; i++) await sleep(250);
      }
    };
    void tick();
    onCleanup(() => {
      stop = true;
      void invoke("thumb_clear").catch(() => {});
    });
  });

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
        <div class="search">
          <Icon name="search" size={14} />
          <input
            id="device-search"
            class="input"
            placeholder="Search simulators"
            value={state.query}
            onInput={(e) => setState("query", e.currentTarget.value)}
          />
        </div>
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
        <Show when={filtered().length > 0} fallback={
          <div class="empty">
            <Icon name="search" size={24} />
            <div>No simulators match “{state.query.trim()}”.</div>
            <button class="btn" onClick={() => setState("query", "")}>Clear search</button>
          </div>
        }>
          <div class="device-grid">
            <For each={filtered()}>
              {(d) => (
                <div class="card device-card" data-device={d.name}>
                  <div class="head">
                    <div class={"icon" + (thumbs()[d.id] ? " thumb" : "")}>
                      <Show when={thumbs()[d.id]} fallback={<Icon name="phone" size={20} />}>
                        <img src={thumbUrl(d)} alt="" />
                      </Show>
                    </div>
                    <div style={{ "min-width": 0 }}>
                      <div class="name">{d.name}</div>
                      <div class="sub">{(d.model || "iOS") + " · " + (d.os || "")}</div>
                    </div>
                    <div class="spacer" />
                    <span class={"badge " + (isRunning(d) ? "ok" : "warn")}>{d.state || "unknown"}</span>
                  </div>
                  <div class="actions">
                    <Show when={isRunning(d)} fallback={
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
              )}
            </For>
          </div>
        </Show>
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
