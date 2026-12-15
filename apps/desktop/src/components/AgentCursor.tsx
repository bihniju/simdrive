import { createEffect, Show } from "solid-js";
import { setState, state } from "../lib/store";

/** The agent's virtual pointer: a glowing blue arrow with a click ripple. */
export function AgentCursor() {
  createEffect(() => setState("agentCursor", "blocked", state.gate === "human"));
  return (
    <div
      class={
        "agent-cursor" +
        (state.agentCursor.visible ? " show" : "") +
        (state.agentCursor.blocked ? " blocked" : "")
      }
      style={{ transform: "translate(" + state.agentCursor.x + "px, " + state.agentCursor.y + "px)" }}
      aria-hidden="true"
    >
      <svg width="24" height="28" viewBox="0 0 24 28">
        <path
          d="M3 2 L3 22 L8.6 17.2 L12.2 26 L16 24.4 L12.5 16 L19.8 15.4 Z"
          fill="#2f7fff"
          stroke="#e6f1ff"
          stroke-width="1.5"
          stroke-linejoin="round"
        />
      </svg>
      <Show when={state.agentCursor.clicking}>
        <span class="agent-ripple" />
      </Show>
      <Show when={state.agentCursor.label}>
        <span class="agent-tag">{state.agentCursor.label}</span>
      </Show>
    </div>
  );
}
