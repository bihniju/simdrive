export type Device = {
  id: string;
  name: string;
  model: string;
  os: string;
  state: string;
  installed: boolean;
};

export type SnapshotLike = {
  elements: Array<{
    ref: string;
    label?: string | null;
    role?: string | null;
    frame?: [number, number, number, number] | null;
    app?: string | null;
    value?: unknown;
  }>;
  screen?: [number, number] | null;
  front?: string[] | null;
  locked?: boolean;
};

export type FrameLike = { seq: number; w: number; h: number };
