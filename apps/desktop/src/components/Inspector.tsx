import { createMemo, createSignal, For, onMount, Show, type JSX } from "solid-js";
import { act, refreshLock, toggleLock } from "../lib/actions";
import { setState, state, toast } from "../lib/store";
import { Icon } from "./Icon";

type Tab = "controls" | "apps" | "ax" | "watch" | "system" | "console";

function Section(props: { title: string; children: JSX.Element }) {
  return <div><div class="section-title">{props.title}</div>{props.children}</div>;
}

function Controls() {
  onMount(() => void refreshLock());
  const [tapTarget, setTapTarget] = createSignal("");
  const [text, setText] = createSignal("");
  const [into, setInto] = createSignal("");
  const [clear, setClear] = createSignal(false);
  const [submit, setSubmit] = createSignal(false);
  const [angle, setAngle] = createSignal(90);
  const [trackpad, setTrackpad] = createSignal(false);
  const [sw, setSw] = createSignal({ x1: 200, y1: 800, x2: 200, y2: 200 });

  return (
    <>
      <Section title="Device">
        <div class="grid2">
          <button class="btn" onClick={() => void act("button", { button: "home" })}><Icon name="home" size={14} />Home</button>
          <button class="btn" onClick={() => void toggleLock()} title={state.locked ? "Unlock the device (Home)" : "Lock the device"}><Icon name={state.locked ? "unlock" : "lock"} size={14} />{state.locked ? "Unlock" : "Lock"}</button>
          <button class="btn" onClick={() => void act("rotate", { dir: "left" })} title="Rotate left"><Icon name="rotate-ccw" size={14} />Rotate L</button>
          <button class="btn" onClick={() => void act("rotate", { dir: "right" })} title="Rotate right"><Icon name="rotate-cw" size={14} />Rotate R</button>
          <button class="btn" onClick={() => void act("screenshotSave", { dir: null })}><Icon name="camera" size={14} />Screenshot</button>
          <button class="btn" onClick={() => void act("snapshot")}><Icon name="scan" size={14} />AX snapshot</button>
        </div>
      </Section>

      <Section title="Gestures">
        <div class="grid3">
          <button class="btn sm" onClick={() => void act("swipeDir", { dir: "up" })}>Up</button>
          <button class="btn sm" onClick={() => void act("swipeDir", { dir: "down" })}>Down</button>
          <button class="btn sm" onClick={() => void act("swipeDir", { dir: "left" })}>Left</button>
          <button class="btn sm" onClick={() => void act("swipeDir", { dir: "right" })}>Right</button>
          <button class="btn sm" onClick={() => void act("tapLong", { target: tapTarget(), ms: 700 })}>Long press</button>
          <button class="btn sm" onClick={() => void act("crown", { delta: 1 })}>Crown +</button>
        </div>
        <div class="row" style={{ "margin-top": "6px" }}>
          <input class="input" placeholder="AX ref (e.g. e12)" value={tapTarget()} onInput={(e) => setTapTarget(e.currentTarget.value)} />
          <button class="btn" onClick={() => tapTarget() && void act("tapTarget", { target: tapTarget() })}>Tap</button>
        </div>
        <div class="grid4" style={{ "margin-top": "6px" }}>
          <input class="input" type="number" placeholder="x1" value={sw().x1} onInput={(e) => setSw({ ...sw(), x1: Number(e.currentTarget.value) })} />
          <input class="input" type="number" placeholder="y1" value={sw().y1} onInput={(e) => setSw({ ...sw(), y1: Number(e.currentTarget.value) })} />
          <input class="input" type="number" placeholder="x2" value={sw().x2} onInput={(e) => setSw({ ...sw(), x2: Number(e.currentTarget.value) })} />
          <input class="input" type="number" placeholder="y2" value={sw().y2} onInput={(e) => setSw({ ...sw(), y2: Number(e.currentTarget.value) })} />
        </div>
        <button class="btn sm" style={{ "margin-top": "4px" }} onClick={() => void act("swipeCoords", { ...sw(), ms: 300 })}>Swipe in device px</button>
        <div class="row" style={{ "margin-top": "6px" }}>
          <span class="hint" style={{ flex: 1 }}>Watch gesture</span>
          <button class="btn sm" onClick={() => void act("gesture", { kind: "doubletap" })}>Double tap</button>
          <button class="btn sm" onClick={() => void act("gesture", { kind: "wristflick" })}>Wrist flick</button>
        </div>
      </Section>

      <Section title="Type into device">
        <input class="input" placeholder="Text to send" value={text()} onInput={(e) => setText(e.currentTarget.value)} />
        <input class="input" placeholder="Into AX ref (optional)" value={into()} onInput={(e) => setInto(e.currentTarget.value)} style={{ "margin-top": "6px" }} />
        <div class="row" style={{ "margin-top": "6px" }}>
          <label class="check"><input type="checkbox" checked={clear()} onChange={(e) => setClear(e.currentTarget.checked)} />Clear first</label>
          <label class="check"><input type="checkbox" checked={submit()} onChange={(e) => setSubmit(e.currentTarget.checked)} />Submit</label>
          <div class="spacer" />
          <button class="btn primary" onClick={() => { void act("typeFull", { text: text(), into: into() || null, clear: clear(), submit: submit(), keys: false }); setText(""); }}>Send</button>
        </div>
      </Section>

      <Section title="Hardware">
        <div class="grid2">
          <button class="btn" onClick={() => void act("biometric", { action: "match" })}>Face ID match</button>
          <button class="btn" onClick={() => void act("biometric", { action: "nomatch" })}>Face ID fail</button>
          <button class="btn" onClick={() => void act("orientation", { target: "portrait" })}>Portrait</button>
          <button class="btn" onClick={() => void act("orientation", { target: "landscape" })}>Landscape</button>
          <button class="btn" onClick={() => void act("fidelity", { level: "high" })}>Fidelity high</button>
          <button class="btn" onClick={() => void act("fidelity", { level: "low" })}>Fidelity low</button>
        </div>
        <div class="row" style={{ "margin-top": "6px" }}>
          <button class={"btn" + (trackpad() ? " primary" : "")} onClick={() => { const next = !trackpad(); setTrackpad(next); void act("trackpad", { on: next }); }}>
            <Icon name="hand" size={14} />Trackpad {trackpad() ? "on" : "off"}
          </button>
          <button class="btn" onClick={() => void act("foldPosture", { posture: "half" })}>Fold half</button>
          <button class="btn" onClick={() => void act("foldPosture", { posture: "open" })}>Fold open</button>
        </div>
        <div class="row" style={{ "margin-top": "6px" }}>
          <input class="input" type="range" min="0" max="180" value={angle()} onInput={(e) => setAngle(Number(e.currentTarget.value))} />
          <span class="mono" style={{ width: "40px", "text-align": "right" }}>{angle()}°</span>
          <button class="btn" onClick={() => void act("foldAngle", { angle: angle() })}>Set</button>
        </div>
      </Section>
    </>
  );
}

function Apps() {
  const [bundle, setBundle] = createSignal("");
  const [path, setPath] = createSignal("");
  const [url, setUrl] = createSignal("");
  return (
    <>
      <Section title="Launch app">
        <input class="input" placeholder="Bundle id (com.example.app)" value={bundle()} onInput={(e) => setBundle(e.currentTarget.value)} />
        <div class="row" style={{ "margin-top": "6px" }}>
          <button class="btn" onClick={() => bundle() && void act("launch", { bundleId: bundle() })}><Icon name="play" size={13} />Launch</button>
          <button class="btn" onClick={() => bundle() && void act("launchTerminate", { bundleId: bundle() })}>Relaunch</button>
        </div>
      </Section>
      <Section title="Install .app">
        <input class="input" placeholder="/path/to/App.app" value={path()} onInput={(e) => setPath(e.currentTarget.value)} />
        <button class="btn" style={{ "margin-top": "6px" }} onClick={() => path() && void act("install", { path: path() })}>Install</button>
      </Section>
      <Section title="Open URL">
        <input class="input" placeholder="myapp://path" value={url()} onInput={(e) => setUrl(e.currentTarget.value)} />
        <button class="btn" style={{ "margin-top": "6px" }} onClick={() => url() && void act("openUrl", { url: url() })}><Icon name="external" size={13} />Open</button>
      </Section>
    </>
  );
}

function AxPanel() {
  const [q, setQ] = createSignal("");
  const filtered = createMemo(() => {
    const query = q().trim().toLowerCase();
    const els = state.snapshot?.elements || [];
    if (!query) return els;
    return els.filter((el) => ((el.label || "") + " " + (el.role || "") + " " + (el.app || "")).toLowerCase().includes(query));
  });
  return (
    <>
      <div class="row">
        <button class="btn" onClick={() => void act("snapshot")}><Icon name="scan" size={14} />Snapshot</button>
        <label class="check"><input type="checkbox" checked={state.overlay} onChange={(e) => setState("overlay", e.currentTarget.checked)} />Overlay</label>
      </div>
      <input class="input" placeholder="Filter label, role, app…" value={q()} onInput={(e) => setQ(e.currentTarget.value)} />
      <Show when={filtered().length > 0} fallback={<div class="hint">{state.snapshot ? "No matching elements." : "Take a snapshot to inspect the tree."}</div>}>
        <div class="col" style={{ gap: "2px" }}>
          <For each={filtered()}>
            {(el) => (
              <button class="ax-item" title={el.label || ""} onClick={() => el.ref && void act("tapTarget", { target: el.ref })}>
                <span class="ref">{el.ref || "—"}</span>
                <span class="lab">{el.label || (typeof el.value === "string" ? el.value : "(unlabeled)")}</span>
                <span class="role">{el.role || ""}</span>
              </button>
            )}
          </For>
        </div>
      </Show>
    </>
  );
}

function SystemPanel() {
  const [gpu, setGpu] = createSignal("");
  const [xcode, setXcode] = createSignal("");
  const [cmd, setCmd] = createSignal("");
  return (
    <>
      <Section title="Device lifecycle">
        <div class="grid2">
          <button class="btn" onClick={() => void act("boot")}>Boot</button>
          <button class="btn" onClick={() => void act("quickEnter")}>Enter</button>
          <button class="btn danger" onClick={() => void act("stop")}>Stop</button>
          <button class="btn danger" onClick={() => setState("confirm", { text: "Delete " + state.current + "?", action: () => void act("delete", { stopFirst: true }) })}>Delete</button>
        </div>
      </Section>
      <Section title="Services & power">
        <div class="grid2">
          <button class="btn" onClick={() => { toast("info", "Disabling Siri — automating Settings, this takes a few seconds…"); void act("setSiri", { enabled: false }); }}>Disable Siri</button>
          <button class="btn" onClick={() => { toast("info", "Enabling Siri — automating Settings…"); void act("setSiri", { enabled: true }); }}>Enable Siri</button>
          <button class="btn" onClick={() => setState("confirm", { text: "Apply the lean profile? Turns off Siri, Background App Refresh and Location Services on this device. Changes persist across reboots and are reversible.", action: () => { toast("info", "Applying lean profile — automating Settings, up to a minute…"); void act("leanProfile"); } })}>Apply lean profile</button>
          <button class="btn" onClick={() => void act("freeze")} title="Freeze at 0% CPU — stream pauses until Thaw">Freeze</button>
          <button class="btn" onClick={() => void act("thaw")}>Thaw</button>
        </div>
        <div class="hint" style={{ "margin-top": "6px" }}>Lean profile is best-effort per item (Settings layouts vary by iOS version); results land in the log. Freeze pauses the stream — Thaw wakes the device in under a second.</div>
      </Section>
      <Section title="Serve">
        <div class="grid2">
          <button class="btn" onClick={() => void act("serveStart", {}, false)}>Start</button>
          <button class="btn danger" onClick={() => void act("serveStop", {}, false)}>Stop</button>
          <button class="btn" onClick={() => void act("serveLink", { control: true }, false)}>Show link</button>
          <button class="btn" onClick={() => void act("hostInfo", {}, false)}>Host info</button>
        </div>
      </Section>
      <Section title="GPU">
        <div class="row">
          <select class="select" value={gpu()} onChange={(e) => setGpu(e.currentTarget.value)}>
            <option value="">auto</option>
            <For each={state.gpus}>{(g) => <option value={g.name}>{g.name + " (" + g.gpu_type + ")"}</option>}</For>
          </select>
          <button class="btn" onClick={() => void act("gpuSet", { selector: gpu() || "auto" })}>Apply</button>
        </div>
        <button class="btn sm" style={{ "margin-top": "6px" }} onClick={() => void act("gpus", {}, false)}>Reload GPU list</button>
      </Section>
      <Section title="Diagnostics">
        <div class="grid2">
          <button class="btn sm" onClick={() => void act("benchmark")}>Benchmark</button>
          <button class="btn sm" onClick={() => void act("runtimeList", {}, false)}>Runtimes</button>
          <button class="btn sm" onClick={() => void act("aotStatus", {}, false)}>AOT status</button>
          <button class="btn sm" onClick={() => void act("statusText", {}, false)}>Status</button>
          <button class="btn sm" onClick={() => void act("devStatusText", {}, false)}>Dev status</button>
          <button class="btn sm" onClick={() => void act("duoStatusText", {}, false)}>Duo status</button>
        </div>
      </Section>
      <Section title="Xcode">
        <div class="row">
          <input class="input" placeholder="/Applications/Xcode.app" value={xcode()} onInput={(e) => setXcode(e.currentTarget.value)} />
          <button class="btn" onClick={() => void act("setupXcode", { path: xcode() }, false)}>Set</button>
        </div>
      </Section>
      <Section title="Console">
        <div class="row">
          <input class="input mono" placeholder="native devices --json" value={cmd()} onInput={(e) => setCmd(e.currentTarget.value)} />
          <button class="btn" onClick={() => { const args = cmd().split(/\s+/).filter(Boolean); if (args.length) void act("console", { args }, false); }}>Run</button>
        </div>
      </Section>
    </>
  );
}

function WatchPanel() {
  const [watch, setWatch] = createSignal("");
  const [phone, setPhone] = createSignal("");
  const watches = createMemo(() =>
    state.devices.filter((d) => /watch/i.test(d.model) || /watchos/i.test(d.os)),
  );
  const phones = createMemo(() =>
    state.devices.filter(
      (d) =>
        !/watch/i.test(d.model) &&
        !/watchos/i.test(d.os) &&
        (/iphone|ipad/i.test(d.model) || /ios/i.test(d.os)),
    ),
  );
  onMount(() => void act("pairs", {}, false));

  return (
    <>
      <Section title="Pair a watch">
        <div class="field">
          <span class="field-label">Apple Watch simulator</span>
          <select class="select" value={watch()} onChange={(e) => setWatch(e.currentTarget.value)}>
            <option value="">{watches().length ? "Choose a watch…" : "No Watch simulator found"}</option>
            <For each={watches()}>{(d) => <option value={d.name}>{d.name + " · " + (d.model || "")}</option>}</For>
          </select>
        </div>
        <div class="field">
          <span class="field-label">iPhone simulator</span>
          <select class="select" value={phone()} onChange={(e) => setPhone(e.currentTarget.value)}>
            <option value="">{phones().length ? "Choose an iPhone…" : "No iPhone simulator found"}</option>
            <For each={phones()}>{(d) => <option value={d.name}>{d.name + " · " + (d.model || "")}</option>}</For>
          </select>
        </div>
        <button
          class="btn primary"
          disabled={!watch() || !phone()}
          onClick={() => void act("pair", { watch: watch(), phone: phone() }, false)}
        >
          <Icon name="watch" size={14} />Pair
        </button>
        <Show when={watches().length === 0}>
          <div class="hint">
            A Watch-phone pair needs an Apple Watch simulator.
            <button class="link" onClick={() => setState("newDeviceOpen", true)}>New simulator</button>
          </div>
        </Show>
      </Section>
      <Section title={"Pairs (" + state.pairs.length + ")"}>
        <div class="row">
          <button class="btn sm" onClick={() => void act("pairs", {}, false)}><Icon name="refresh" size={12} />Refresh</button>
        </div>
        <For
          each={state.pairs}
          fallback={<div class="hint">No watch-phone pairs yet. Pair one above; the list refreshes automatically.</div>}
        >
          {(p) => (
            <div class="pair-row">
              <div class="pair-head">
                <span class="pair-name">{p.watch_name || p.watch_udid}</span>
                <span class="pair-arrow">↔</span>
                <span class="pair-name">{p.phone_name || p.phone_udid}</span>
                <div class="spacer" />
                <Show when={p.active}><span class="badge ok">active</span></Show>
                <span class={"badge" + (p.together ? " ok" : "")}>together {p.together ? "on" : "off"}</span>
              </div>
              <div class="pair-sub mono" title={p.pair_id}>{p.pair_id}</div>
              <div class="row">
                <button class="btn sm" disabled={p.active} onClick={() => void act("pairsActivate", { id: p.pair_id }, false)}>Activate</button>
                <button class="btn sm" onClick={() => void act("pairsTogether", { id: p.pair_id, on: !p.together }, false)}>
                  Together {p.together ? "off" : "on"}
                </button>
                <div class="spacer" />
                <button class="btn sm danger" onClick={() => void act("unpair", { id: p.pair_id }, false)}>Unpair</button>
              </div>
            </div>
          )}
        </For>
      </Section>
    </>
  );
}

function ConsolePanel() {
  return (
    <Show when={state.console.length > 0} fallback={<div class="hint">Console output from serve, host info and diagnostics appears here.</div>}>
      <For each={[...state.console].reverse()}>
        {(b) => (
          <div>
            <div class="section-title">{b.title}</div>
            <pre class="host-pre">{b.text}</pre>
          </div>
        )}
      </For>
    </Show>
  );
}

export function Inspector() {
  const [tab, setTab] = createSignal<Tab>("controls");
  const tabs: Array<[Tab, string]> = [["controls", "Controls"], ["apps", "Apps"], ["ax", "AX"], ["watch", "Watch"], ["system", "System"], ["console", "Console"]];
  return (
    <aside class="inspector">
      <div class="tabs">
        <For each={tabs}>
          {([id, label]) => <button class={"tab" + (tab() === id ? " active" : "")} onClick={() => setTab(id)}>{label}</button>}
        </For>
      </div>
      <div class="tab-body">
        <Show when={tab() === "controls"}><div class="tab-panel"><Controls /></div></Show>
        <Show when={tab() === "apps"}><div class="tab-panel"><Apps /></div></Show>
        <Show when={tab() === "ax"}><div class="tab-panel"><AxPanel /></div></Show>
        <Show when={tab() === "watch"}><div class="tab-panel"><WatchPanel /></div></Show>
        <Show when={tab() === "system"}><div class="tab-panel"><SystemPanel /></div></Show>
        <Show when={tab() === "console"}><div class="tab-panel"><ConsolePanel /></div></Show>
      </div>
    </aside>
  );
}
