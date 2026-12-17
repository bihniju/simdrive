import { createStore } from "solid-js/store";
import type { Config, Device, PairInfo, Snapshot } from "./api";
import type { FrameLike } from "./types";

export type Gate = "agent" | "human";
export type View = "home" | "viewer";
export type ToastKind = "info" | "ok" | "warn" | "error";
export type Toast = { id: number; kind: ToastKind; text: string };
export type LogLine = { id: number; t: string; text: string; kind: "log" | "ok" | "err" };
export type Frame = FrameLike;
export type ConsoleBlock = { id: number; title: string; text: string };

type State = {
  view: View;
  devices: Device[];
  current: string | null;
  gate: Gate;
  codec: "jpeg" | "h264";
  query: string;
  pairs: PairInfo[];
  config: Config;
  frame: Frame | null;
  stream: { connected: boolean; error: string | null; fps: number; w: number; h: number; lastFrameAt: number };
  snapshot: Snapshot | null;
  overlay: boolean;
  log: LogLine[];
  console: ConsoleBlock[];
  toasts: Toast[];
  serveHost: string | null;
  hostInfo: string | null;
  presets: PresetLike[];
  models: ModelLike[];
  gpus: GpuLike[];
  drawerOpen: boolean;
  drawerHeight: number;
  drawerFilter: "all" | "err";
  paletteOpen: boolean;
  recording: boolean;
  locked: boolean | null;
  agentCursor: { x: number; y: number; visible: boolean; blocked: boolean; clicking: boolean; label: string };
  settingsOpen: boolean;
  newDeviceOpen: boolean;
  confirm: { text: string; action: () => void } | null;
};

export type PresetLike = { alias: string; model: string; platform: string; resolution: string; dual_display: boolean };
export type ModelLike = { name: string; identifier: string; platform: string; resolution: string };
export type GpuLike = { name: string; vendor: string; gpu_type: string };

const defaultConfig: Config = {
  last_device: null,
  stream_width: 900,
  stream_fps: 20,
  theme: "dark",
  screenshot_dir: null,
  serve_host: null,
  serve_token: null,
  attach_on_start: false,
  reduce_motion: false,
  icon: null,
};

export const [state, setState] = createStore<State>({
  view: "home",
  devices: [],
  current: null,
  gate: "agent",
  codec: "jpeg",
  query: "",
  pairs: [],
  config: defaultConfig,
  frame: null,
  stream: { connected: false, error: null, fps: 0, w: 0, h: 0, lastFrameAt: 0 },
  snapshot: null,
  overlay: true,
  log: [],
  console: [],
  toasts: [],
  serveHost: null,
  hostInfo: null,
  presets: [],
  models: [],
  gpus: [],
  drawerOpen: false,
  drawerHeight: Number(window.localStorage.getItem("simdrive.drawerHeight")) || 148,
  drawerFilter: "all",
  paletteOpen: false,
  recording: false,
  locked: null,
  agentCursor: { x: 0, y: 0, visible: false, blocked: false, clicking: false, label: "" },
  settingsOpen: false,
  newDeviceOpen: false,
  confirm: null,
});

let logId = 0;
export function pushLog(text: string, kind: "log" | "ok" | "err" = "log") {
  const t = new Date().toLocaleTimeString([], { hour12: false });
  setState("log", (lines) => [...lines.slice(-499), { id: ++logId, t, text, kind }]);
}

let consoleId = 0;
export function pushConsole(title: string, text: string) {
  setState("console", (blocks) => [...blocks.slice(-29), { id: ++consoleId, title, text }]);
}

let toastId = 0;
export function toast(kind: ToastKind, text: string, ttl = 4200) {
  const id = ++toastId;
  setState("toasts", (list) => [...list, { id, kind, text }]);
  window.setTimeout(() => setState("toasts", (list) => list.filter((t) => t.id !== id)), ttl);
}

export function dismissToast(id: number) {
  setState("toasts", (list) => list.filter((t) => t.id !== id));
}
