// UI agent: runs operations requested by the MCP bridge and drives the
// visible blue cursor. Operations are serialized so the cursor never jumps
// between two overlapping requests.
import { enterDevice, leaveViewer } from "./actions";
import { invoke, listen } from "./api";
import { pushLog, setState, state, toast, type ToastKind } from "./store";

export type AgentMsg = { id: number; op: string; params: Record<string, unknown> };

const SELECTOR = [
  "button",
  "input",
  "select",
  "textarea",
  "a[href]",
  "canvas",
  "[data-device]",
  "[role=button]",
  "[role=tab]",
  "[role=switch]",
  "[role=checkbox]",
  "[tabindex]:not([tabindex='-1'])",
].join(",");

const ids = new WeakMap<Element, string>();
let nextId = 1;

function idOf(el: Element): string {
  let id = ids.get(el);
  if (!id) {
    id = "el" + nextId++;
    ids.set(el, id);
  }
  return id;
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

function labelOf(el: Element): string {
  const device = el.getAttribute("data-device");
  if (device) return "device card " + device;
  const aria = el.getAttribute("aria-label") || el.getAttribute("title");
  if (aria) return aria;
  const placeholder = (el as HTMLInputElement).placeholder;
  if (placeholder) return placeholder;
  const text = (el.textContent || "").replace(/\s+/g, " ").trim();
  if (text) return text.slice(0, 60);
  if (el.tagName === "CANVAS") return "device screen";
  return el.tagName.toLowerCase();
}

function visible(el: Element): boolean {
  const r = el.getBoundingClientRect();
  if (r.width < 1 || r.height < 1) return false;
  const s = getComputedStyle(el);
  return s.visibility !== "hidden" && s.display !== "none" && s.opacity !== "0";
}

function onscreen(r: DOMRect): boolean {
  return r.bottom > 0 && r.right > 0 && r.top < window.innerHeight && r.left < window.innerWidth;
}

export function uiElements() {
  const out: Array<Record<string, unknown>> = [];
  document.querySelectorAll(SELECTOR).forEach((el) => {
    if (!visible(el)) return;
    const r = el.getBoundingClientRect();
    const input = el as HTMLInputElement;
    out.push({
      id: idOf(el),
      tag: el.tagName.toLowerCase(),
      role: el.getAttribute("role"),
      label: labelOf(el),
      value: typeof input.value === "string" ? input.value.slice(0, 120) : null,
      checked: input.type === "checkbox" ? !!input.checked : null,
      disabled: !!input.disabled,
      onscreen: onscreen(r),
      x: Math.round(r.left),
      y: Math.round(r.top),
      w: Math.round(r.width),
      h: Math.round(r.height),
    });
  });
  return out;
}

function resolve(target: string): Element {
  let found: Element | null = null;
  document.querySelectorAll(SELECTOR).forEach((el) => {
    if (!found && ids.get(el) === target) found = el;
  });
  if (!found) throw new Error("unknown ui element " + target + "; call simdrive_ui_elements again");
  return found;
}

async function moveCursor(x: number, y: number, label: string) {
  setState("agentCursor", { x, y, visible: true, label });
  await sleep(340);
}

async function ripple() {
  setState("agentCursor", "clicking", true);
  await sleep(460);
  setState("agentCursor", "clicking", false);
}

function dispatchClick(el: Element, x: number, y: number) {
  const base = {
    bubbles: true,
    cancelable: true,
    composed: true,
    clientX: x,
    clientY: y,
    screenX: x,
    screenY: y,
    button: 0,
    pointerId: 1,
    isPrimary: true,
    pointerType: "mouse",
  };
  el.dispatchEvent(new PointerEvent("pointerdown", { ...base, buttons: 1 }));
  el.dispatchEvent(new MouseEvent("mousedown", { ...base, buttons: 1 }));
  el.dispatchEvent(new PointerEvent("pointerup", { ...base, buttons: 0 }));
  el.dispatchEvent(new MouseEvent("mouseup", { ...base, buttons: 0 }));
  (el as HTMLElement).click();
}

async function touchCanvas(el: HTMLCanvasElement, x: number, y: number) {
  const r = el.getBoundingClientRect();
  const nx = Math.min(1, Math.max(0, (x - r.left) / r.width));
  const ny = Math.min(1, Math.max(0, (y - r.top) / r.height));
  await invoke("stream_touch", { phase: "down", x: nx, y: ny });
  await invoke("stream_touch", { phase: "up", x: nx, y: ny });
  return { nx: Math.round(nx * 1000) / 1000, ny: Math.round(ny * 1000) / 1000 };
}

async function clickElement(target: string) {
  const el = resolve(target);
  el.scrollIntoView({ block: "nearest", inline: "nearest" });
  await sleep(80);
  const r = el.getBoundingClientRect();
  const x = r.left + r.width / 2;
  const y = r.top + r.height / 2;
  await moveCursor(x, y, "click " + labelOf(el).slice(0, 26));
  await ripple();
  if (el instanceof HTMLCanvasElement) {
    const touch = await touchCanvas(el, x, y);
    return { clicked: target, label: labelOf(el), canvas: touch };
  }
  dispatchClick(el, x, y);
  return { clicked: target, label: labelOf(el), x: Math.round(x), y: Math.round(y) };
}

async function typeInto(target: string, text: string, submit: boolean) {
  const el = resolve(target);
  if (!(el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement)) {
    throw new Error("target is not a text field");
  }
  el.scrollIntoView({ block: "nearest", inline: "nearest" });
  const r = el.getBoundingClientRect();
  await moveCursor(r.left + r.width / 2, r.top + r.height / 2, "type " + labelOf(el).slice(0, 22));
  await ripple();
  el.focus();
  const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
  Object.getOwnPropertyDescriptor(proto, "value")?.set?.call(el, text);
  el.dispatchEvent(new Event("input", { bubbles: true }));
  el.dispatchEvent(new Event("change", { bubbles: true }));
  if (submit) {
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
    el.form?.requestSubmit();
  }
  return { typed: text.length, into: target };
}

function sendKey(key: string) {
  const el = (document.activeElement as HTMLElement) || document.body;
  el.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
  el.dispatchEvent(new KeyboardEvent("keyup", { key, bubbles: true, cancelable: true }));
  return { key, target: labelOf(el) };
}

function scrollableFrom(el: Element | null): HTMLElement {
  let node = el as HTMLElement | null;
  while (node && node !== document.body) {
    const s = getComputedStyle(node);
    if (/(auto|scroll)/.test(s.overflowY) && node.scrollHeight > node.clientHeight) return node;
    node = node.parentElement;
  }
  return (document.scrollingElement as HTMLElement) || document.documentElement;
}

async function scrollUi(target: string | null, dy: number) {
  const el = target
    ? resolve(target)
    : (document.elementFromPoint(state.agentCursor.x, state.agentCursor.y) as HTMLElement | null);
  const box = el?.getBoundingClientRect();
  if (box) await moveCursor(box.left + box.width / 2, box.top + Math.min(box.height / 2, 220), "scroll");
  const container = scrollableFrom(el);
  container.scrollBy({ top: dy, behavior: "smooth" });
  await sleep(240);
  return {
    scrolled: dy,
    container: container.className || container.tagName.toLowerCase(),
    top: Math.round(container.scrollTop),
  };
}

function cursorControl(p: Record<string, unknown>) {
  if (typeof p.x === "number") setState("agentCursor", "x", p.x);
  if (typeof p.y === "number") setState("agentCursor", "y", p.y);
  if (typeof p.visible === "boolean") setState("agentCursor", "visible", p.visible);
  if (typeof p.label === "string") setState("agentCursor", "label", p.label);
  return { x: state.agentCursor.x, y: state.agentCursor.y, visible: state.agentCursor.visible };
}

async function runOp(op: string, p: Record<string, unknown>): Promise<unknown> {
  switch (op) {
    case "elements":
      return uiElements();
    case "click":
      return clickElement(String(p.target));
    case "type":
      return typeInto(String(p.target), String(p.text), Boolean(p.submit));
    case "key":
      return sendKey(String(p.key));
    case "scroll":
      return scrollUi(p.target ? String(p.target) : null, Number(p.dy) || 0);
    case "toast":
      toast((p.kind as ToastKind) || "info", String(p.text));
      return { shown: true };
    case "cursor":
      return cursorControl(p);
    default:
      throw new Error("unknown ui op: " + op);
  }
}

/** Wire the bridge events. Call once from App onMount. */
export function initAgent(unsubs: Array<() => void>) {
  let chain: Promise<unknown> = Promise.resolve();
  const serialize = <T,>(fn: () => Promise<T>): Promise<T> => {
    const next = chain.then(fn, fn);
    chain = next.catch(() => {});
    return next;
  };
  void (async () => {
    unsubs.push(
      await listen<AgentMsg>("simdrive://agent", (msg) => {
        void serialize(async () => {
          try {
            const result = await runOp(msg.op, msg.params || {});
            await invoke("agent_result", { id: msg.id, ok: true, result: result ?? null, error: null });
          } catch (err) {
            pushLog("agent " + msg.op + " failed: " + String(err), "err");
            setState("agentCursor", "label", "blocked");
            await invoke("agent_result", { id: msg.id, ok: false, result: null, error: String(err) }).catch(() => {});
          }
        });
      }),
    );
    unsubs.push(
      await listen<string>("simdrive://gate", (mode) => {
        setState("gate", mode === "human" ? "human" : "agent");
        pushLog("gate changed by MCP: " + mode, mode === "human" ? "log" : "ok");
      }),
    );
    unsubs.push(
      await listen<{ kind: string; device?: string }>("simdrive://agent-intent", (m) => {
        if (m.kind === "enter" && m.device) void enterDevice(m.device);
        else if (m.kind === "leave") void leaveViewer();
      }),
    );
  })();
}
