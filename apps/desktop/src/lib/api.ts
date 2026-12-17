// Typed access to the Tauri backend. Tokens never enter this module's state.
export type Device = {
  id: string;
  name: string;
  model: string;
  os: string;
  state: string;
  installed: boolean;
};

export type AxElement = {
  ref: string;
  label?: string | null;
  role?: string | null;
  frame?: [number, number, number, number] | null;
  app?: string | null;
  value?: unknown;
};

export type Snapshot = {
  elements: AxElement[];
  screen?: [number, number] | null;
  front?: string[] | null;
  locked?: boolean;
};

export type ServeInfo = { host: string; token: string; device_id: string };

export type PairInfo = {
  pair_id: string;
  watch_name: string;
  watch_udid: string;
  phone_name: string;
  phone_udid: string;
  active: boolean;
  together: boolean;
  watch_state: string;
  phone_state: string;
};

export type Config = {
  last_device?: string | null;
  stream_width: number;
  stream_fps: number;
  theme: string;
  screenshot_dir?: string | null;
  serve_host?: string | null;
  serve_token?: string | null;
  attach_on_start: boolean;
  reduce_motion: boolean;
  icon?: string | null;
};

export type Preset = { alias: string; model: string; platform: string; resolution: string; dual_display: boolean };
export type Model = { name: string; identifier: string; platform: string; resolution: string };
export type Gpu = { name: string; vendor: string; gpu_type: string };

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
type Listen = (event: string, handler: (e: { payload: unknown }) => void) => Promise<() => void>;

const tauri = () => (window as unknown as { __TAURI__: { core: { invoke: Invoke }; event: { listen: Listen } } }).__TAURI__;

export function invoke<T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return tauri().core.invoke(cmd, args) as Promise<T>;
}

export function listen<T>(event: string, handler: (payload: T) => void): Promise<() => void> {
  return tauri().event.listen(event, (e) => handler(e.payload as T));
}

export const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

export async function withRetry<T>(fn: () => Promise<T>, attempts = 3, delay = 400): Promise<T> {
  let last: unknown;
  for (let i = 0; i < attempts; i++) {
    try {
      return await fn();
    } catch (err) {
      last = err;
      if (i < attempts - 1) await sleep(delay * (i + 1));
    }
  }
  throw last;
}

export function runAction(kind: string, payload: Record<string, unknown> = {}): Promise<void> {
  return invoke("run_action", { kind, payload });
}
