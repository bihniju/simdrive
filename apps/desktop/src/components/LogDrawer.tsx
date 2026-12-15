import { createEffect, createSignal, For, Show } from "solid-js";
import { setState, state } from "../lib/store";
import { Icon } from "./Icon";

export function LogDrawer() {
  let body!: HTMLDivElement;
  const [dragging, setDragging] = createSignal(false);
  const errors = () => state.log.filter((l) => l.kind === "err").length;
  const shown = () => (state.drawerFilter === "err" ? state.log.filter((l) => l.kind === "err") : state.log);

  createEffect(() => {
    if (state.log.length && body) body.scrollTop = body.scrollHeight;
  });

  const onResize = (e: PointerEvent) => {
    e.preventDefault();
    setDragging(true);
    const startY = e.clientY;
    const startH = state.drawerOpen ? state.drawerHeight : 34;
    const move = (m: PointerEvent) => {
      const h = Math.max(34, Math.min(window.innerHeight * 0.6, startH - (m.clientY - startY)));
      setState("drawerHeight", Math.round(h));
      setState("drawerOpen", h > 44);
    };
    const up = () => {
      setDragging(false);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.localStorage.setItem("simdrive.drawerHeight", String(state.drawerHeight));
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const copy = () => {
    const text = state.log.map((l) => l.t + "  " + l.text).join("\n");
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(text);
      return;
    }
    const ta = document.createElement("textarea");
    ta.value = text;
    document.body.appendChild(ta);
    ta.select();
    document.execCommand("copy");
    ta.remove();
  };

  return (
    <footer
      class={"drawer" + (state.drawerOpen ? "" : " collapsed") + (dragging() ? " dragging" : "")}
      style={{ height: state.drawerOpen ? state.drawerHeight + "px" : "34px" }}
    >
      <div class="drawer-resize" title="Drag to resize" onPointerDown={onResize} />
      <div class="drawer-head">
        <span>Session log</span>
        <Show when={!state.drawerOpen && errors() > 0}>
          <button class="badge warn log-badge" onClick={() => setState("drawerOpen", true)}>
            <Icon name="alert" size={10} />
            {errors()} error{errors() === 1 ? "" : "s"}
          </button>
        </Show>
        <div class="spacer" />
        <button
          class={"icon-btn" + (state.drawerFilter === "err" ? " active" : "")}
          title={state.drawerFilter === "err" ? "Show all lines" : "Show errors only"}
          onClick={() => setState("drawerFilter", state.drawerFilter === "err" ? "all" : "err")}
        >
          <Icon name="alert" size={13} />
        </button>
        <button class="icon-btn" title="Copy log" onClick={copy}><Icon name="copy" size={13} /></button>
        <button class="icon-btn" title="Clear log" onClick={() => setState("log", [])}><Icon name="x" size={13} /></button>
        <button class="icon-btn" title="Toggle log" onClick={() => setState("drawerOpen", !state.drawerOpen)}>
          <Icon name="chevron-down" size={13} class={state.drawerOpen ? "" : "flip"} />
        </button>
      </div>
      <Show when={state.drawerOpen}>
        <div class="drawer-body" ref={body}>
          <For each={shown()} fallback={<div class="hint">{state.drawerFilter === "err" ? "No errors logged." : "No log lines yet."}</div>}>
            {(l) => (
              <div class={"log-line " + (l.kind === "err" ? "err" : l.kind === "ok" ? "ok" : "")}>
                <span class="t">{l.t}</span>
                <span>{l.text}</span>
              </div>
            )}
          </For>
        </div>
      </Show>
    </footer>
  );
}
