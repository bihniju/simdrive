// H.264 playback for the serve stream.
//
// The Rust side keeps incoming Annex B access units in order and hands them
// over in batches (`stream_h264_poll`). We feed them to WebCodecs and draw
// the decoded VideoFrames on the same canvas the JPEG path uses. Any decoder
// or negotiation failure falls back to JPEG through the caller's onFail.

import { invoke } from "./api";

type VideoFrameLike = {
  displayWidth: number;
  displayHeight: number;
  close(): void;
};

type Decoder = {
  state: string;
  decodeQueueSize: number;
  configure(config: unknown): void;
  decode(chunk: unknown): void;
  close(): void;
};

type DecoderCtor = new (init: {
  output: (frame: VideoFrameLike) => void;
  error: (err: unknown) => void;
}) => Decoder;

type ChunkCtor = new (init: {
  type: "key" | "delta";
  timestamp: number;
  data: Uint8Array;
}) => unknown;

export type H264Handlers = {
  onFrame: (w: number, h: number) => void;
  onFail: (reason: string) => void;
};

type Chunk = {
  seq: number;
  key: boolean;
  w: number;
  h: number;
  ts: number;
  data: Uint8Array;
};

const BATCH_HEADER = 12;
const RECORD_HEADER = 25;

type AvcConfig = { codec: string; description: Uint8Array };
type Nal = { start: number; end: number };

/** Split an Annex B access unit into NAL payload ranges. */
function nalRanges(data: Uint8Array): Nal[] {
  const out: Nal[] = [];
  let i = 0;
  let start = -1;
  while (i + 3 <= data.length) {
    const three = data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 1;
    const four =
      i + 4 <= data.length &&
      data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 0 && data[i + 3] === 1;
    if (three || four) {
      if (start >= 0) out.push({ start, end: i });
      i += four ? 4 : 3;
      start = i;
    } else {
      i++;
    }
  }
  if (start >= 0 && start < data.length) out.push({ start, end: data.length });
  return out;
}

/** Build the avcC description and codec string from in-band SPS/PPS. */
function avcConfig(data: Uint8Array): AvcConfig | null {
  const nals = nalRanges(data);
  const sps = nals.find((n) => (data[n.start] & 0x1f) === 7);
  const pps = nals.find((n) => (data[n.start] & 0x1f) === 8);
  if (!sps || !pps) return null;
  const s = data.subarray(sps.start, sps.end);
  const p = data.subarray(pps.start, pps.end);
  if (s.length < 4 || p.length < 1) return null;
  const description = new Uint8Array(11 + s.length + p.length);
  let o = 0;
  description[o++] = 1;
  description[o++] = s[1];
  description[o++] = s[2];
  description[o++] = s[3];
  description[o++] = 0xff; // 4-byte NAL lengths
  description[o++] = 0xe1; // one SPS
  description[o++] = (s.length >> 8) & 0xff;
  description[o++] = s.length & 0xff;
  description.set(s, o);
  o += s.length;
  description[o++] = 1; // one PPS
  description[o++] = (p.length >> 8) & 0xff;
  description[o++] = p.length & 0xff;
  description.set(p, o);
  const hex = (v: number) => v.toString(16).padStart(2, "0");
  return { codec: "avc1." + hex(s[1]) + hex(s[2]) + hex(s[3]), description };
}

/** Convert Annex B to the 4-byte length-prefixed AVC format WebKit wants. */
function annexBToAvc(data: Uint8Array): Uint8Array {
  const nals = nalRanges(data);
  let total = 0;
  for (const n of nals) total += 4 + (n.end - n.start);
  const out = new Uint8Array(total);
  let o = 0;
  for (const n of nals) {
    const len = n.end - n.start;
    out[o++] = (len >>> 24) & 0xff;
    out[o++] = (len >>> 16) & 0xff;
    out[o++] = (len >>> 8) & 0xff;
    out[o++] = len & 0xff;
    out.set(data.subarray(n.start, n.end), o);
    o += len;
  }
  return out;
}

export class H264Player {
  private decoder: Decoder | null = null;
  private codec = "";
  private description: Uint8Array | null = null;
  private since = 0;
  private stopped = false;
  private needKey = true;
  private lastTs = 0;
  private requestAt = 0;
  private errorAt = 0;
  private failures = 0;

  constructor(
    private canvas: HTMLCanvasElement,
    private handlers: H264Handlers,
  ) {}

  start() {
    this.stopped = false;
    this.since = 0;
    this.needKey = true;
    void this.pump();
  }

  stop() {
    this.stopped = true;
    this.closeDecoder();
  }

  private closeDecoder() {
    if (this.decoder) {
      try {
        this.decoder.close();
      } catch {
        /* already closed */
      }
    }
    this.decoder = null;
    this.codec = "";
    this.description = null;
  }

  private requestKey() {
    const now = performance.now();
    if (now - this.requestAt < 600) return;
    this.requestAt = now;
    void invoke("stream_keyframe").catch(() => {});
  }

  private fail(reason: string) {
    if (this.stopped) return;
    this.stopped = true;
    this.closeDecoder();
    this.handlers.onFail(reason);
  }

  private onDecodeError(err: unknown) {
    this.errorAt = performance.now();
    this.needKey = true;
    this.closeDecoder();
    if (this.failures++ >= 3) {
      this.fail("decoder error: " + String(err));
      return;
    }
    this.requestKey();
  }

  private async pump() {
    if (this.stopped) return;
    let bytes: Uint8Array;
    try {
      const raw = await invoke<ArrayBuffer | Uint8Array>("stream_h264_poll", { since: this.since });
      bytes = raw instanceof Uint8Array ? raw : new Uint8Array(raw as ArrayBuffer);
    } catch (err) {
      this.fail("poll: " + String(err));
      return;
    }
    if (this.stopped) return;
    try {
      this.consume(bytes);
    } catch (err) {
      this.fail("batch: " + String(err));
      return;
    }
    window.setTimeout(() => void this.pump(), 8);
  }

  private consume(bytes: Uint8Array) {
    if (bytes.byteLength < BATCH_HEADER) return;
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const latest = Number(dv.getBigUint64(0, true));
    const count = dv.getUint32(8, true);
    if (latest < this.since) {
      // Backend queue restarted (reconnect/renegotiation).
      this.since = 0;
      this.needKey = true;
      this.closeDecoder();
    }
    let off = BATCH_HEADER;
    let firstSeq = 0;
    for (let i = 0; i < count; i++) {
      if (off + RECORD_HEADER > bytes.byteLength) break;
      const seq = Number(dv.getBigUint64(off, true));
      const flags = bytes[off + 8];
      const w = dv.getUint16(off + 9, true);
      const h = dv.getUint16(off + 11, true);
      const ts = Number(dv.getBigUint64(off + 13, true));
      const len = dv.getUint32(off + 21, true);
      off += RECORD_HEADER;
      if (off + len > bytes.byteLength) break;
      const chunk: Chunk = {
        seq,
        key: (flags & 1) === 1,
        w,
        h,
        ts,
        data: bytes.subarray(off, off + len),
      };
      off += len;
      if (!firstSeq) firstSeq = seq;
      this.push(chunk);
    }
    if (count > 0 && firstSeq && firstSeq > this.since + 1) {
      // Frames were dropped between polls; only a keyframe can recover.
      this.needKey = true;
      this.requestKey();
    }
    if (latest >= this.since) this.since = latest;
  }

  private push(chunk: Chunk) {
    if (chunk.key && this.needKey) {
      const cfg = avcConfig(chunk.data);
      if (!cfg) {
        this.requestKey();
        return;
      }
      if (!this.decoder || this.decoder.state === "closed" || cfg.codec !== this.codec) {
        this.openDecoder(cfg, chunk.w, chunk.h);
      }
      this.needKey = false;
    }
    if (this.needKey || !this.decoder || this.decoder.state !== "configured") {
      this.requestKey();
      return;
    }
    if (this.decoder.decodeQueueSize > 6 && !chunk.key) {
      this.requestKey();
      return;
    }
    const ChunkCtor = (window as unknown as { EncodedVideoChunk?: ChunkCtor }).EncodedVideoChunk;
    if (!ChunkCtor) {
      this.fail("EncodedVideoChunk missing");
      return;
    }
    // A static screen resends the same PTS on every frame; WebKit's
    // decoder rejects duplicate timestamps, so keep them strictly
    // increasing while staying close to the stream clock.
    const ts = Math.max(chunk.ts, this.lastTs + 1);
    this.lastTs = ts;
    try {
      this.decoder.decode(
        new ChunkCtor({
          type: chunk.key ? "key" : "delta",
          timestamp: ts,
          data: this.description ? annexBToAvc(chunk.data) : chunk.data,
        }),
      );
    } catch (err) {
      this.onDecodeError(err);
    }
  }

  private openDecoder(cfg: AvcConfig, w: number, h: number) {
    const DecoderCtor = (window as unknown as { VideoDecoder?: DecoderCtor }).VideoDecoder;
    if (!DecoderCtor) {
      this.fail("VideoDecoder missing");
      return;
    }
    this.closeDecoder();
    const decoder = new DecoderCtor({
      output: (frame) => {
        try {
          this.draw(frame);
        } finally {
          frame.close();
        }
      },
      error: (err) => this.onDecodeError(err),
    });
    try {
      decoder.configure({
        codec: cfg.codec,
        description: cfg.description,
        codedWidth: w,
        codedHeight: h,
        optimizeForLatency: true,
      });
    } catch (err) {
      this.fail("configure: " + String(err));
      return;
    }
    this.decoder = decoder;
    this.codec = cfg.codec;
    this.description = cfg.description;
  }

  private draw(frame: VideoFrameLike) {
    const ctx = this.canvas.getContext("2d", { alpha: false });
    if (!ctx) return;
    const w = frame.displayWidth;
    const h = frame.displayHeight;
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }
    ctx.drawImage(frame as unknown as CanvasImageSource, 0, 0, w, h);
    this.failures = 0;
    this.handlers.onFrame(w, h);
  }

}
