import { For } from "solid-js";

export type IconName =
  | "grid" | "phone" | "plus" | "refresh" | "play" | "stop" | "trash"
  | "sliders" | "home" | "lock" | "rotate-cw" | "rotate-ccw" | "camera"
  | "scan" | "x" | "chevron-down" | "chevron-left" | "terminal" | "hand"
  | "zap" | "external" | "search" | "power" | "cpu" | "watch" | "download"
  | "alert" | "copy" | "command" | "gauge" | "record" | "unlock";

const paths: Record<IconName, string[]> = {
  grid: ["M3 3h7v7H3z", "M14 3h7v7h-7z", "M14 14h7v7h-7z", "M3 14h7v7H3z"],
  phone: ["M7 2h10a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2z", "M11 18h2"],
  watch: ["M7 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z", "M9 2h6v4H9z", "M9 18h6v4H9z", "M19 10h2v4h-2"],
  download: ["M12 3v11", "M7 9l5 5 5-5", "M5 21h14"],
  plus: ["M12 5v14", "M5 12h14"],
  refresh: ["M21 12a9 9 0 1 1-2.64-6.36", "M21 3v6h-6"],
  play: ["M6 3l14 9-14 9z"],
  stop: ["M6 6h12v12H6z"],
  trash: ["M3 6h18", "M8 6V4h8v2", "M6 6l1 14h10l1-14"],
  sliders: ["M4 6h16", "M4 12h16", "M4 18h16", "M9 4v4", "M15 10v4", "M7 16v4"],
  home: ["M3 11l9-8 9 8v10a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1z"],
  lock: ["M6 11h12v10H6z", "M8 11V7a4 4 0 0 1 8 0v4"],
  "rotate-cw": ["M21 12a9 9 0 1 1-3-6.7", "M21 3v6h-6"],
  "rotate-ccw": ["M3 12a9 9 0 1 0 3-6.7", "M3 3v6h6"],
  camera: ["M4 8h3l2-3h6l2 3h3v12H4z", "M12 17a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7z"],
  scan: ["M4 8V5a1 1 0 0 1 1-1h3", "M16 4h3a1 1 0 0 1 1 1v3", "M20 16v3a1 1 0 0 1-1 1h-3", "M8 20H5a1 1 0 0 1-1-1v-3"],
  x: ["M6 6l12 12", "M18 6L6 18"],
  "chevron-down": ["M6 9l6 6 6-6"],
  "chevron-left": ["M15 18l-6-6 6-6"],
  terminal: ["M4 5h16v14H4z", "M8 9l3 3-3 3", "M13 15h4"],
  hand: ["M8 13V5a1.5 1.5 0 0 1 3 0v6", "M11 11V4a1.5 1.5 0 0 1 3 0v7", "M14 11V6a1.5 1.5 0 0 1 3 0v8a6 6 0 0 1-6 6h-1a6 6 0 0 1-5-3l-2-4a1.5 1.5 0 0 1 2.5-1.7L8 13"],
  zap: ["M13 2L3 14h8l-1 8 10-12h-8z"],
  external: ["M14 4h6v6", "M20 4L10 14", "M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"],
  search: ["M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16z", "M21 21l-4.3-4.3"],
  power: ["M12 3v9", "M6.3 6.3a8 8 0 1 0 11.4 0"],
  cpu: ["M6 6h12v12H6z", "M9 2v4", "M15 2v4", "M9 18v4", "M15 18v4", "M2 9h4", "M2 15h4", "M18 9h4", "M18 15h4"],
  alert: ["M12 3L2 21h20z", "M12 9v5", "M12 18h.01"],
  copy: ["M9 9h11v11H9z", "M5 15H4V4h11v1"],
  command: ["M9 6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3z"],
  gauge: ["M4 15a8 8 0 1 1 16 0", "M12 15l3.5-3.5", "M5 19h14"],
  record: ["M12 17.5a5.5 5.5 0 1 0 0-11 5.5 5.5 0 0 0 0 11z", "M12 12h.01"],
  unlock: ["M6 11h12v10H6z", "M8 11V7a4 4 0 0 1 7 3"],
};

export function Icon(props: { name: IconName; size?: number; class?: string }) {
  return (
    <svg
      width={props.size ?? 16}
      height={props.size ?? 16}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      class={props.class}
      aria-hidden="true"
    >
      <For each={paths[props.name]}>{(d) => <path d={d} />}</For>
    </svg>
  );
}
