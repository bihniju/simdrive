import { createEffect, createSignal, on, onCleanup, onMount, Show } from "solid-js";
import { invoke } from "../lib/api";
import { fallbackToJpeg, retryStream, takeover } from "../lib/actions";
import { H264Player } from "../lib/h264";
import { pushLog, setState, state, toast } from "../lib/store";
import { Icon } from "./Icon";

const HID: Record<string, number> = {
  Enter: 0x28, Escape: 0x29, Backspace: 0x2a, Tab: 0x2b,
  ArrowRight: 0x4f, ArrowLeft: 0x50, ArrowDown: 0x51, ArrowUp: 0x52,
  Delete: 0x4c, Home: 0x4a, End: 0x4d,
};

export function Viewer() {
  let canvas!: HTMLCanvasElement;
  let stageEl!: HTMLDivElement;
  let ctx: CanvasRenderingContext2D | null = null;
  let loading = false;
  let lastImage: HTMLImageElement | null = null;
  let pointerDown = false;
  let lastMove = 0;
  let frameCount = 0;
  let statAt = performance.now();
  let player: H264Player | null = null;
  let retryTimer: number | undefined;
  const [retries, setRetries] = createSignal(0);

  // Pause-on-hidden: while the window is minimized/hidden the stream
  // disconnects (no decode, no frames); returning reconnects. The
  // auto-retry effect below must not fight this.
  let hiddenPaused = false;
  const onVisibility = () => {
    if (document.hidden) {
      if (!hiddenPaused && state.view === "viewer" && state.current) {
        hiddenPaused = true;
        void invoke("stream_disconnect").catch(() => {});
        pushLog("stream paused while window is hidden; resumes on return");
      }
    } else if (hiddenPaused) {
      hiddenPaused = false;
      pushLog("stream resumed");
      void retryStream();
    }
  };

  // Session recording: captureStream + MediaRecorder on the canvas,
  // saved through the save_recording backend command.
  let recorder: MediaRecorder | null = null;
  let recChunks: Blob[] = [];
  let recStarted = 0;
  let recTimer: number | undefined;
  const [recElapsed, setRecElapsed] = createSignal(0);
  const fmtClock = (s: number) => String(Math.floor(s / 60)).padStart(2, "0") + ":" + String(s % 60).padStart(2, "0");
  const teeFrame = () => {
    if (!recorder) return;
    const c = canvas as unknown as { requestFrame?: () => void };
    c.requestFrame?.();
  };
  const finishRecording = async () => {
    const rec = recorder;
    recorder = null;
    window.clearInterval(recTimer);
    recTimer = undefined;
    setState("recording", false);
    const type = rec?.mimeType || "video/webm";
    const blob = new Blob(recChunks, { type });
    recChunks = [];
    const ext = type.includes("mp4") ? "mp4" : "webm";
    const stamp = new Date().toISOString().replace(/[:.]/g, "-").replace("T", "_");
    const name = "simdrive-" + stamp + "." + ext;
    try {
      const bytes = new Uint8Array(await blob.arrayBuffer());
      let bin = "";
      const CH = 32768;
      for (let i = 0; i < bytes.length; i += CH) bin += String.fromCharCode(...bytes.subarray(i, i + CH));
      const path = await invoke<string>("save_recording", { name, data: btoa(bin) });
      toast("ok", "Recording saved: " + path, 7000);
      pushLog("recording saved: " + path, "ok");
    } catch (err) {
      toast("error", "Recording save failed: " + String(err));
      pushLog("recording save failed: " + String(err), "err");
    }
  };
  const startRecording = () => {
    if (!state.stream.lastFrameAt) {
      toast("warn", "Wait for the stream to attach, then record");
      return;
    }
    if (!("MediaRecorder" in window)) {
      toast("warn", "Recording is not supported by this webview");
      return;
    }
    let stream: MediaStream;
    try {
      stream = canvas.captureStream(30);
    } catch (err) {
      toast("error", "Canvas capture failed: " + String(err));
      return;
    }
    const mime = ["video/webm;codecs=vp9", "video/webm;codecs=vp8", "video/webm", "video/mp4"].find((m) => {
      try { return MediaRecorder.isTypeSupported(m); } catch { return false; }
    });
    try {
      recorder = new MediaRecorder(stream, { ...(mime ? { mimeType: mime } : {}), videoBitsPerSecond: 4_000_000 });
    } catch (err) {
      toast("error", "Recorder start failed: " + String(err));
      return;
    }
    recChunks = [];
    recorder.ondataavailable = (e) => { if (e.data && e.data.size) recChunks.push(e.data); };
    recorder.onstop = () => { void finishRecording(); };
    recorder.start(500);
    recStarted = Date.now();
    setRecElapsed(0);
    recTimer = window.setInterval(() => setRecElapsed(Math.floor((Date.now() - recStarted) / 1000)), 500);
    setState("recording", true);
    pushLog("recording started", "ok");
    toast("info", "Recording session — click Record again to stop");
  };
  const toggleRecording = () => {
    if (recorder) recorder.stop();
    else startRecording();
  };

  const fit = () => {
    if (!canvas || !stageEl) return;
    const iw = canvas.width;
    const ih = canvas.height;
    if (!iw || !ih) return;
    const availW = Math.max(120, stageEl.clientWidth - 32);
    const availH = Math.max(120, stageEl.clientHeight - 32);
    const scale = Math.min(availW / iw, availH / ih);
    canvas.style.width = Math.round(iw * scale) + "px";
    canvas.style.height = Math.round(ih * scale) + "px";
  };

  onMount(() => {
    ctx = canvas.getContext("2d", { alpha: false });
    const ro = new ResizeObserver(() => fit());
    ro.observe(stageEl);
    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("simdrive-record-toggle", toggleRecording);
    onCleanup(() => {
      ro.disconnect();
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("simdrive-record-toggle", toggleRecording);
      if (recorder) recorder.stop();
    });
  });

  const drawOverlay = () => {
    if (!ctx || !canvas) return;
    if (!state.overlay || !state.snapshot) return;
    const snap = state.snapshot;
    const screen = snap.screen;
    const sw = screen && screen[0] > 0 ? screen[0] : canvas.width;
    const sh = screen && screen[1] > 0 ? screen[1] : canvas.height;
    const sx = canvas.width / sw;
    const sy = canvas.height / sh;
    ctx.save();
    ctx.strokeStyle = "rgba(255,138,42,0.9)";
    ctx.fillStyle = "rgba(255,138,42,0.10)";
    ctx.lineWidth = Math.max(1, canvas.width / 480);
    for (const el of snap.elements) {
      if (!el.frame) continue;
      const [x, y, w, h] = el.frame;
      ctx.fillRect(x * sx, y * sy, w * sx, h * sy);
      ctx.strokeRect(x * sx, y * sy, w * sx, h * sy);
    }
    ctx.restore();
  };

  const redraw = () => {
    if (!ctx || !lastImage) return;
    ctx.drawImage(lastImage, 0, 0);
    drawOverlay();
    teeFrame();
  };

  const pump = (seq: number) => {
    if (loading || !canvas) return;
    loading = true;
    const img = new Image();
    img.onload = () => {
      lastImage = img;
      if (canvas.width !== img.naturalWidth || canvas.height !== img.naturalHeight) {
        canvas.width = img.naturalWidth;
        canvas.height = img.naturalHeight;
      }
      if (!ctx) ctx = canvas.getContext("2d", { alpha: false });
      ctx?.drawImage(img, 0, 0);
      fit();
      drawOverlay();
      teeFrame();
      loading = false;
      frameCount++;
      const now = performance.now();
      if (now - statAt >= 1000) {
        setState("stream", "fps", Math.round((frameCount * 1000) / (now - statAt)));
        frameCount = 0;
        statAt = now;
      }
      setState("stream", { ...state.stream, connected: true, error: null, w: img.naturalWidth, h: img.naturalHeight, lastFrameAt: Date.now() });
      if (state.frame && state.frame.seq > seq) pump(state.frame.seq);
    };
    img.onerror = () => {
      loading = false;
      if (!state.stream.lastFrameAt) setState("stream", "error", "Frame load failed");
    };
    img.src = "stream://localhost/latest.jpg?seq=" + seq;
  };

  const onH264Frame = (w: number, h: number) => {
    fit();
    drawOverlay();
    teeFrame();
    frameCount++;
    const now = performance.now();
    if (now - statAt >= 1000) {
      setState("stream", {
        connected: true,
        error: null,
        fps: Math.round((frameCount * 1000) / (now - statAt)),
        w,
        h,
        lastFrameAt: Date.now(),
      });
      frameCount = 0;
      statAt = now;
    } else {
      setState("stream", "lastFrameAt", Date.now());
    }
  };

  createEffect(on(() => state.codec, (codec) => {
    player?.stop();
    player = null;
    if (codec !== "h264") return;
    player = new H264Player(canvas, {
      onFrame: onH264Frame,
      onFail: (reason) => {
        player = null;
        void fallbackToJpeg(reason);
      },
    });
    player.start();
  }));

  createEffect(on(() => state.frame?.seq, (seq) => { if (seq && state.codec === "jpeg") pump(seq); }));
  createEffect(on(() => [state.snapshot, state.overlay], () => redraw(), { defer: true }));

  const norm = (e: PointerEvent | WheelEvent) => {
    const r = canvas.getBoundingClientRect();
    return [
      Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)),
      Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)),
    ] as const;
  };

  let touchErrors = 0;
  const touch = (phase: string, x: number, y: number) => {
    void invoke("stream_touch", { phase, x, y }).catch((err) => {
      if (touchErrors++ < 3) pushLog("touch " + phase + " failed: " + String(err), "err");
    });
  };

  const onDown = (e: PointerEvent) => {
    e.preventDefault();
    canvas.focus();
    canvas.setPointerCapture(e.pointerId);
    pointerDown = true;
    void takeover();
    const [x, y] = norm(e);
    touch("down", x, y);
  };
  const onMove = (e: PointerEvent) => {
    if (!pointerDown) return;
    const now = performance.now();
    if (now - lastMove < 16) return;
    lastMove = now;
    const [x, y] = norm(e);
    touch("move", x, y);
  };
  const onUp = (e: PointerEvent) => {
    if (!pointerDown) return;
    pointerDown = false;
    const [x, y] = norm(e);
    touch("up", x, y);
  };
  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    const [x, y] = norm(e);
    void invoke("stream_wheel", { dx: e.deltaX, dy: e.deltaY, x, y }).catch((err) => pushLog("wheel failed: " + String(err), "err"));
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    e.preventDefault();
    void takeover();
    if (e.key.length === 1) {
      void invoke("stream_text", { text: e.key }).catch((err) => pushLog("text failed: " + String(err), "err"));
      return;
    }
    const code = HID[e.key];
    if (code === undefined) return;
    void invoke("stream_key", { code, down: true }).catch(() => {});
    void invoke("stream_key", { code, down: false }).catch(() => {});
  };

  // Reconnect automatically after a dropped stream, at most three times.
  createEffect(on(() => state.stream.error, (err) => {
    window.clearTimeout(retryTimer);
    if (!err || hiddenPaused || !state.current || retries() >= 3) return;
    retryTimer = window.setTimeout(() => {
      setRetries((n) => n + 1);
      void retryStream();
    }, 5000);
  }));
  createEffect(on(() => state.stream.lastFrameAt, (at) => { if (at) setRetries(0); }));

  onCleanup(() => {
    window.clearTimeout(retryTimer);
    loading = false;
    player?.stop();
    player = null;
  });

  return (
    <div class="stage" ref={stageEl}>
      <Show when={state.gate === "human"}>
        <div class="stage-banner">You are driving — agent paused</div>
      </Show>
      <Show when={state.recording}>
        <div class="rec-chip">
          <span class="rec-dot" />
          <span>REC {fmtClock(recElapsed())}</span>
          <button class="btn sm danger" onClick={toggleRecording}>Stop</button>
        </div>
      </Show>
      <div class="screen">
        <canvas
          ref={canvas}
          width="540"
          height="1170"
          tabindex="0"
          onPointerDown={onDown}
          onPointerMove={onMove}
          onPointerUp={onUp}
          onPointerCancel={onUp}
          onWheel={onWheel}
          onKeyDown={onKey}
        />
      </div>
      <Show when={!state.stream.lastFrameAt}>
        <div class={"stage-note" + (state.stream.error ? " error" : "")}>
          <Show when={!state.stream.error} fallback={
            <>
              <span>{state.stream.error}</span>
              <div class="row">
                <button class="btn" onClick={() => void retryStream()}><Icon name="refresh" size={14} />Retry stream</button>
                <Show when={retries() < 3}>
                  <span class="hint">auto-retry {retries() + 1}/3 in 5s</span>
                </Show>
              </div>
            </>
          }>
            <span class="spinner" />
            <span>Attaching to {state.current}…</span>
          </Show>
        </div>
      </Show>
    </div>
  );
}
