import { createEffect, Show } from "solid-js";
import { setState, state } from "../lib/store";

const ARROW = "M3 2 L3 22 L8.6 17.2 L12.2 26 L16 24.4 L12.5 16 L19.8 15.4 Z";

function cls(base: string) {
  return (
    base +
    (state.agentCursor.visible ? " show" : "") +
    (state.agentCursor.blocked ? " blocked" : "")
  );
}

/**
 * The agent's virtual pointer: a glowing blue arrow with a lagging
 * trail and a click ripple. While a human holds the gate (.blocked)
 * it shrinks, grayscales and fades away entirely; releasing the gate
 * fades it back in where it parked.
 */
export function AgentCursor() {
  createEffect(() => setState("agentCursor", "blocked", state.gate === "human"));
  const tr = () => "translate(" + state.agentCursor.x + "px, " + state.agentCursor.y + "px)";
  return (
    <>
      <div class={cls("agent-trail")} style={{ transform: tr() }} aria-hidden="true">
        <svg width="18" height="21" viewBox="0 0 24 28">
          <path d={ARROW} fill="#2f7fff" />
        </svg>
      </div>
      <div class={cls("agent-cursor")} style={{ transform: tr() }} aria-hidden="true">
        <span class="cursor-body">
          <svg width="24" height="28" viewBox="0 0 24 28">
            <path
              d={ARROW}
              fill="#2f7fff"
              stroke="#e6f1ff"
              stroke-width="1.5"
              stroke-linejoin="round"
            />
          </svg>
          <Show when={state.agentCursor.clicking}>
            <span class="agent-ripple" />
          </Show>
        </span>
        <Show when={state.agentCursor.label}>
          <span class="agent-tag">{state.agentCursor.label}</span>
        </Show>
      </div>
    </>
  );
}
