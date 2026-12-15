import { createEffect, createMemo, createSignal, For, Show } from "solid-js";
import {
  act,
  bootAndEnter,
  enterDevice,
  leaveViewer,
  refreshDevices,
  release,
  retryStream,
  takeover,
} from "../lib/actions";
import { setState, state } from "../lib/store";
import { Icon, type IconName } from "./Icon";

type Cmd = { id: string; label: string; sub?: string; icon: IconName; run: () => unknown };

/** Ctrl+K: jump to any simulator or command without leaving the keyboard. */
export function CommandPalette() {
  const [q, setQ] = createSignal("");
  const [sel, setSel] = createSignal(0);
  let input!: HTMLInputElement;

  const commands = (): Cmd[] => {
    const out: Cmd[] = state.devices.map((d) => {
      const running = d.state === "running" || d.state === "booted";
      return {
        id: "dev:" + d.name,
        label: d.name,
        sub: (running ? "Enter" : "Boot & enter") + " · " + (d.model || d.os || d.state),
        icon: "phone",
        run: () => (running ? enterDevice(d.name) : bootAndEnter(d.name)),
      };
    });
    out.push(
      { id: "new", label: "New simulator", icon: "plus", run: () => setState("newDeviceOpen", true) },
      { id: "refresh", label: "Refresh simulators", icon: "refresh", run: () => refreshDevices() },
      { id: "log", label: "Toggle session log", icon: "terminal", run: () => setState("drawerOpen", !state.drawerOpen) },
      { id: "serve", label: "Start serve", icon: "play", run: () => act("serveStart", {}, false) },
      { id: "serve-stop", label: "Stop serve", icon: "stop", run: () => act("serveStop", {}, false) },
      { id: "settings", label: "Settings", icon: "sliders", run: () => setState("settingsOpen", true) },
      {
        id: "gate",
        label: state.gate === "human" ? "Release the gate to the agent" : "Take over (human driving)",
        icon: "hand",
        run: () => (state.gate === "human" ? release() : takeover()),
      },
    );
    if (state.view === "viewer") {
      out.push(
        { id: "snap", label: "AX snapshot", icon: "scan", sub: "F5", run: () => act("snapshot") },
        { id: "retry", label: "Retry stream", icon: "refresh", run: () => retryStream() },
        { id: "leave", label: "Back to simulators", icon: "grid", sub: "Ctrl+1", run: () => leaveViewer() },
      );
    }
    return out;
  };

  const filtered = createMemo(() => {
    const query = q().trim().toLowerCase();
    const all = commands();
    if (!query) return all;
    return all.filter((c) => (c.label + " " + (c.sub || "")).toLowerCase().includes(query));
  });

  const run = (cmd?: Cmd) => {
    const c = cmd || filtered()[sel()];
    if (!c) return;
    setState("paletteOpen", false);
    void c.run();
  };

  createEffect(() => {
    if (!state.paletteOpen) return;
    setQ("");
    setSel(0);
    window.setTimeout(() => input?.focus(), 0);
  });

  const onKey = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSel((s) => Math.min(filtered().length - 1, s + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSel((s) => Math.max(0, s - 1));
    } else if (e.key === "Enter") {
      e.preventDefault();
      run();
    }
  };

  return (
    <Show when={state.paletteOpen}>
      <div
        class="backdrop palette-backdrop"
        onMouseDown={(e) => {
          if (e.target === e.currentTarget) setState("paletteOpen", false);
        }}
      >
        <div class="palette">
          <div class="palette-input">
            <Icon name="search" size={15} />
            <input
              ref={input}
              placeholder="Search simulators and commands…"
              value={q()}
              onInput={(e) => {
                setQ(e.currentTarget.value);
                setSel(0);
              }}
              onKeyDown={onKey}
            />
            <span class="kbd">Esc</span>
          </div>
          <div class="palette-list">
            <For each={filtered()} fallback={<div class="hint" style={{ padding: "10px 12px" }}>Nothing matches.</div>}>
              {(c, i) => (
                <button
                  class={"palette-item" + (i() === sel() ? " active" : "")}
                  onMouseEnter={() => setSel(i())}
                  onClick={() => run(c)}
                >
                  <Icon name={c.icon} size={14} />
                  <span class="name">{c.label}</span>
                  <span class="sub">{c.sub}</span>
                </button>
              )}
            </For>
          </div>
        </div>
      </div>
    </Show>
  );
}
