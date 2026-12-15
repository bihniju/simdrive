import { createEffect, For, Show } from "solid-js";
import { setState, state } from "../lib/store";
import { Icon } from "./Icon";

export function LogDrawer() {
  let body!: HTMLDivElement;
  createEffect(() => {
    if (state.log.length && body) body.scrollTop = body.scrollHeight;
  });
  return (
    <footer class={"drawer" + (state.drawerOpen ? "" : " collapsed")}>
      <div class="drawer-head">
        <span>Session log</span>
        <div class="spacer" />
        <button class="icon-btn" title="Clear log" onClick={() => setState("log", [])}><Icon name="x" size={13} /></button>
        <button class="icon-btn" title="Toggle log" onClick={() => setState("drawerOpen", !state.drawerOpen)}>
          <Icon name="chevron-down" size={13} class={state.drawerOpen ? "" : "flip"} />
        </button>
      </div>
      <Show when={state.drawerOpen}>
        <div class="drawer-body" ref={body}>
          <For each={state.log}>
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
