import { For, Show, type JSX } from "solid-js";
import { dismissToast, state, setState } from "../lib/store";
import { Icon } from "./Icon";

export function Toasts() {
  return (
    <div class="toasts">
      <For each={state.toasts}>
        {(t) => (
          <div class={"toast " + t.kind} onClick={() => dismissToast(t.id)}>
            <span>{t.text}</span>
          </div>
        )}
      </For>
    </div>
  );
}

export function Modal(props: { title: string; onClose: () => void; children: JSX.Element; footer?: JSX.Element; wide?: boolean }) {
  return (
    <div class="backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) props.onClose(); }}>
      <div class="modal" style={props.wide ? { width: "min(680px, calc(100vw - 48px))" } : undefined}>
        <div class="modal-head">
          <h2>{props.title}</h2>
          <div class="spacer" />
          <button class="icon-btn" onClick={props.onClose} aria-label="Close"><Icon name="x" /></button>
        </div>
        <div class="modal-body">{props.children}</div>
        <Show when={props.footer}>
          <div class="modal-foot">{props.footer}</div>
        </Show>
      </div>
    </div>
  );
}

export function ConfirmDialog() {
  const confirm = () => state.confirm;
  const close = () => setState("confirm", null);
  return (
    <Show when={confirm()}>
      <Modal title="Confirm" onClose={close} footer={
        <>
          <button class="btn ghost" onClick={close}>Cancel</button>
          <button class="btn danger" onClick={() => { const c = confirm(); if (c) c.action(); close(); }}>Confirm</button>
        </>
      }>
        <p style={{ margin: 0 }}>{confirm()?.text}</p>
      </Modal>
    </Show>
  );
}

export function Spinner() {
  return <span class="spinner" />;
}
