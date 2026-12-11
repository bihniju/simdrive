const { core: { invoke } } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const logEl = $("log"), statsEl = $("stats"), canvas = $("view"), ctx = canvas.getContext("2d");
function log(msg) { logEl.textContent += msg + "\n"; logEl.scrollTop = logEl.scrollHeight; }

let ws = null, frames = 0, fpsAt = performance.now(), tookOver = false;
async function refreshMode() {
  const mode = await invoke("gate_mode");
  const pill = $("mode");
  pill.textContent = mode === "human" ? "YOU ARE DRIVING" : "AGENT DRIVING";
  pill.classList.toggle("human", mode === "human");
  $("banner").textContent = mode === "human" ? "YOU ARE DRIVING - agent paused" : "";
}
async function listDevices() {
  const devices = await invoke("list_devices");
  const sel = $("device");
  sel.innerHTML = "";
  for (const d of devices) {
    const o = document.createElement("option");
    o.value = d.name; o.textContent = d.name + " [" + d.state + "]";
    sel.appendChild(o);
  }
  log("devices: " + devices.map(d => d.name).join(", "));
  return devices;
}
function send(obj) { if (ws && ws.readyState === 1) ws.send(JSON.stringify(obj)); }
async function connect() {
  const name = $("device").value || null;
  if (ws) { try { ws.close(); } catch {} ws = null; }
  const info = await invoke("serve_info", { device: name });
  const url = "ws://" + info.host + "/ws/" + encodeURIComponent(info.device_id) + "?codec=jpeg&w=900&q=1&fps=20&t=" + encodeURIComponent(info.token);
  log("connecting (token redacted)");
  ws = new WebSocket(url);
  ws.binaryType = "arraybuffer";
  ws.onopen = () => log("stream connected");
  ws.onclose = () => log("stream closed");
  ws.onerror = () => log("stream error");
  ws.onmessage = async (ev) => {
    if (typeof ev.data === "string") {
      try {
        const m = JSON.parse(ev.data);
        if (m.t === "hello") log("hello: " + m.model + " (" + m.platform + ")");
        if (m.t === "state") statsEl.textContent = "running=" + m.running;
      } catch {}
      return;
    }
    const buf = new Uint8Array(ev.data);
    const kind = buf[0];
    if (kind !== 2) return;
    try {
      const bm = await createImageBitmap(new Blob([buf.subarray(14)], { type: "image/jpeg" }));
      canvas.width = bm.width; canvas.height = bm.height;
      ctx.drawImage(bm, 0, 0);
      bm.close();
      frames++;
      const now = performance.now();
      if (now - fpsAt >= 1000) {
        statsEl.textContent = Math.round((frames * 1000) / (now - fpsAt)) + " fps " + canvas.width + "x" + canvas.height;
        frames = 0; fpsAt = now;
      }
    } catch {}
  };
}
function norm(e) {
  const r = canvas.getBoundingClientRect();
  return [
    Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)),
    Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)),
  ];
}
let captured = false;
canvas.addEventListener("pointerdown", async (e) => {
  canvas.setPointerCapture(e.pointerId);
  captured = true;
  if (!tookOver) { tookOver = true; await invoke("gate_takeover", { device: $("device").value || null }); refreshMode(); }
  const [x, y] = norm(e);
  send({ t: "touch", p: "down", x, y });
});
canvas.addEventListener("pointermove", (e) => {
  if (!captured || !(e.buttons & 1)) return;
  const [x, y] = norm(e);
  send({ t: "touch", p: "move", x, y });
});
const releasePointer = (e) => {
  if (!captured) return;
  captured = false;
  const [x, y] = norm(e);
  send({ t: "touch", p: "up", x, y });
};
canvas.addEventListener("pointerup", releasePointer);
canvas.addEventListener("pointercancel", releasePointer);
$("connect").addEventListener("click", () => { connect().catch(e => log("connect failed: " + e)); });
$("release").addEventListener("click", async () => {
  await invoke("gate_release", { device: $("device").value || null });
  tookOver = false;
  refreshMode();
});
listDevices().then(() => connect()).catch(e => log("init failed: " + e));
refreshMode();
