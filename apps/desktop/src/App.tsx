import { createEffect, createSignal, onCleanup, onMount, Show } from "solid-js";
import type { Device, FrameLike, SnapshotLike } from "./lib/types";
import type { PairInfo } from "./lib/api";
import { act, applyTheme, boot, enterDevice, installBundle, leaveViewer, refreshDevices } from "./lib/actions";
import { initAgent } from "./lib/agent";
import { invoke, listen } from "./lib/api";
import { pushConsole, pushLog, setState, state, toast } from "./lib/store";
import { AgentCursor } from "./components/AgentCursor";
import { CommandPalette } from "./components/CommandPalette";
import { ConfirmDialog, Toasts } from "./components/ui";
import { NewDeviceDialog, SettingsDialog } from "./components/Dialogs";
import { Home } from "./components/Home";
import { Icon } from "./components/Icon";
import { Inspector } from "./components/Inspector";
import { LogDrawer } from "./components/LogDrawer";
import { Rail } from "./components/Rail";
import { TopBar } from "./components/TopBar";
import { Viewer } from "./components/Viewer";

type CliEvent = {
  kind: string;
  devices?: Device[];
  presets?: Array<{ alias: string; model: string; platform: string; resolution: string; dual_display: boolean }>;
  models?: Array<{ name: string; identifier: string; platform: string; resolution: string }>;
  gpus?: Array<{ name: string; vendor: string; gpu_type: string }>;
  msg?: string;
  title?: string;
  text?: string;
  snapshot?: SnapshotLike;
  pairs?: PairInfo[];
};
type StreamEvent = { type: string; msg?: string; value?: { model?: string; platform?: string } };
type DragPayload = { paths?: string[]; position?: { x: number; y: number } };

export default function App() {
  const unsubs: Array<() => void> = [];
  const [drop, setDrop] = createSignal({ active: false, x: 0, y: 0 });

  const toCss = (e: DragPayload) => {
    const dpr = window.devicePixelRatio || 1;
    return { x: (e.position?.x || 0) / dpr, y: (e.position?.y || 0) / dpr };
  };

  const deviceAt = (x: number, y: number) => {
    const el = document.elementFromPoint(x, y) as HTMLElement | null;
    return el?.closest<HTMLElement>("[data-device]")?.dataset.device || null;
  };

  const dropTarget = () => {
    if (state.view === "viewer") return state.current;
    return deviceAt(drop().x, drop().y);
  };

  const onDrop = (e: DragPayload) => {
    const { x, y } = toCss(e);
    setDrop({ active: false, x, y });
    const apps = (e.paths || []).filter((p) => p.toLowerCase().endsWith(".app"));
    if (apps.length === 0) {
      toast("error", "Drop a .app bundle to install");
      return;
    }
    const target = state.view === "viewer" ? state.current : deviceAt(x, y);
    if (!target) {
      toast("warn", "Drop the bundle on a simulator card");
      return;
    }
    void installBundle(target, apps[0]);
    if (apps.length > 1) {
      toast("info", "Installing one bundle; " + (apps.length - 1) + " skipped");
    }
  };

  onMount(() => {
    void (async () => {
      unsubs.push(await listen<FrameLike>("simdrive://frame", (f) => setState("frame", f)));
      unsubs.push(await listen<DragPayload>("tauri://drag-enter", (e) => {
        const { x, y } = toCss(e);
        setDrop({ active: true, x, y });
      }));
      unsubs.push(await listen<DragPayload>("tauri://drag-over", (e) => {
        const { x, y } = toCss(e);
        setDrop((d) => (d.active ? { active: true, x, y } : d));
      }));
      unsubs.push(await listen<DragPayload>("tauri://drag-leave", () => setDrop({ active: false, x: 0, y: 0 })));
      unsubs.push(await listen<DragPayload>("tauri://drag-drop", (e) => onDrop(e)));
      unsubs.push(await listen<CliEvent>("simdrive://cli", (m) => {
        if (m.kind === "devices") setState("devices", m.devices || []);
        else if (m.kind === "presets") setState("presets", m.presets || []);
        else if (m.kind === "models") setState("models", m.models || []);
        else if (m.kind === "gpus") setState("gpus", m.gpus || []);
        else if (m.kind === "pairs") setState("pairs", m.pairs || []);
        else if (m.kind === "log") pushLog(m.msg || "");
        else if (m.kind === "console") {
          pushConsole(m.title || "console", m.text || "");
          if (m.title === "host") setState("hostInfo", m.text || "");
          if (m.title === "siri" || m.title === "lean") {
            const text = m.text || "done";
            const ok = !text.includes("failed");
            toast(ok ? "ok" : "error", text, ok ? 7000 : 10000);
          } else if (m.title === "install") {
            const text = m.text || "install finished";
            const ok = text.startsWith("Installed");
            toast(ok ? "ok" : "error", text, ok ? 5000 : 9000);
          }
        } else if (m.kind === "snapshot") {
          setState("snapshot", m.snapshot || null);
          if (m.snapshot) setState("locked", !!m.snapshot.locked);
          pushLog("AX snapshot: " + (m.snapshot?.elements.length || 0) + " elements", "ok");
          toast("ok", "AX snapshot: " + (m.snapshot?.elements.length || 0) + " elements");
        }
      }));
      unsubs.push(await listen<StreamEvent>("simdrive://stream", (m) => {
        if (m.type === "connected") {
          setState("stream", "connected", true);
          pushLog("stream connected", "ok");
        } else if (m.type === "disconnected") {
          setState("stream", { connected: false, error: m.msg || "disconnected", fps: 0, w: 0, h: 0, lastFrameAt: 0 });
          pushLog("stream disconnected: " + (m.msg || ""), "err");
        } else if (m.type === "hello") {
          pushLog("hello: " + (m.value?.model || "device") + " " + (m.value?.platform || ""));
        } else if (m.type === "log") {
          pushLog("stream: " + (m.msg || ""));
        } else if (m.type === "state") {
          pushLog("stream state: " + JSON.stringify(m.value));
        }
      }));
      initAgent(unsubs);
      await boot();
      void act("hostInfo", {}, false);
    })();
  });

  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      setState("settingsOpen", false);
      setState("newDeviceOpen", false);
      setState("confirm", null);
      setState("paletteOpen", false);
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      setState("paletteOpen", !state.paletteOpen);
    }
    if ((e.ctrlKey || e.metaKey) && e.key === "1") {
      e.preventDefault();
      void leaveViewer();
    }
    if ((e.ctrlKey || e.metaKey) && e.key === "2") {
      e.preventDefault();
      if (state.current) void enterDevice(state.current);
      else void refreshDevices();
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f" && state.view === "home") {
      e.preventDefault();
      document.getElementById("device-search")?.focus();
    }
    if (e.key === "F5" && state.view === "viewer") {
      e.preventDefault();
      void act("snapshot");
    }
  };
  window.addEventListener("keydown", onKey);

  createEffect(() => applyTheme(state.config.theme));

  // The MCP bridge needs to know which device is open for default targets.
  createEffect(() => {
    const device = state.view === "viewer" ? state.current : null;
    void invoke("set_current_device", { device }).catch(() => {});
  });

  onCleanup(() => {
    window.removeEventListener("keydown", onKey);
    for (const un of unsubs) un();
  });

  return (
    <div class={"app" + (state.view === "viewer" ? " with-inspector" : "")}>
      <Rail />
      <div class="main">
        <TopBar />
        <div class="content">
          <Show when={state.view === "viewer"} fallback={<Home />}>
            <Viewer />
          </Show>
          <LogDrawer />
        </div>
      </div>
      <Show when={state.view === "viewer"}>
        <Inspector />
      </Show>
      <Show when={drop().active}>
        <div class="drop-overlay">
          <div class="drop-card">
            <div class="drop-icon"><Icon name="download" size={26} /></div>
            <div class="drop-title">Drop to install</div>
            <div class="drop-sub">
              {dropTarget() ? "Install the .app on " + dropTarget() : "Drop on a simulator card"}
            </div>
          </div>
        </div>
      </Show>
      <SettingsDialog />
      <NewDeviceDialog />
      <ConfirmDialog />
      <Toasts />
      <AgentCursor />
      <CommandPalette />
    </div>
  );
}
