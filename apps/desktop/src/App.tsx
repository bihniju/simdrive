import { createEffect, onCleanup, onMount, Show } from "solid-js";
import type { Device, FrameLike, SnapshotLike } from "./lib/types";
import { act, applyTheme, boot, enterDevice, leaveViewer, refreshDevices } from "./lib/actions";
import { invoke, listen } from "./lib/api";
import { pushConsole, pushLog, setState, state, toast } from "./lib/store";
import { ConfirmDialog, Toasts } from "./components/ui";
import { NewDeviceDialog, SettingsDialog } from "./components/Dialogs";
import { Home } from "./components/Home";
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
};
type StreamEvent = { type: string; msg?: string; value?: { model?: string; platform?: string } };

export default function App() {
  const unsubs: Array<() => void> = [];

  onMount(() => {
    void (async () => {
      unsubs.push(await listen<FrameLike>("simdrive://frame", (f) => setState("frame", f)));
      unsubs.push(await listen<CliEvent>("simdrive://cli", (m) => {
        if (m.kind === "devices") setState("devices", m.devices || []);
        else if (m.kind === "presets") setState("presets", m.presets || []);
        else if (m.kind === "models") setState("models", m.models || []);
        else if (m.kind === "gpus") setState("gpus", m.gpus || []);
        else if (m.kind === "log") pushLog(m.msg || "");
        else if (m.kind === "console") {
          pushConsole(m.title || "console", m.text || "");
          if (m.title === "host") setState("hostInfo", m.text || "");
        } else if (m.kind === "snapshot") {
          setState("snapshot", m.snapshot || null);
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
      await boot();
      void act("hostInfo", {}, false);
    })();
  });

  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      setState("settingsOpen", false);
      setState("newDeviceOpen", false);
      setState("confirm", null);
      return;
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
    if (e.key === "F5" && state.view === "viewer") {
      e.preventDefault();
      void act("snapshot");
    }
  };
  window.addEventListener("keydown", onKey);

  createEffect(() => applyTheme(state.config.theme));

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
      <SettingsDialog />
      <NewDeviceDialog />
      <ConfirmDialog />
      <Toasts />
    </div>
  );
}
