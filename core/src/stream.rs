//! Live frame stream over the x86sim serve WebSocket (JPEG + H.264).
//!
//! Protocol (reverse-engineered from the serve web UI, verified live):
//!   ws://HOST/ws/DEVICE_ID?codec=jpeg|h264&w=900&q=1&fps=20&t=CONTROL_TOKEN
//! Binary messages: byte0 kind (1 = H.264 Annex B, 2 = JPEG), byte1 key
//! flag, u16LE width @2, u16LE height @4, u64LE timestamp-us @6, payload
//! from offset 14. Text messages: JSON hello/state/error objects.
//! Client commands are JSON text: touch/text/key/wheel/key-frame.
//!
//! One IO thread owns the socket (50ms read timeout so it can also drain
//! the command channel). JPEG frames are decoded off the UI thread and
//! collapse into a latest-wins slot; H.264 access units are kept in order
//! in a bounded queue because delta frames depend on their predecessors.

use crate::simbox::{DeviceBackend, SimboxBackend};
use std::io;
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::client::client;
use tungstenite::{Message, WebSocket};

#[allow(dead_code)]
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub jpeg: Vec<u8>,
    pub seq: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StreamCodec {
    #[default]
    Jpeg,
    H264,
}

impl StreamCodec {
    pub fn as_str(self) -> &'static str {
        match self {
            StreamCodec::Jpeg => "jpeg",
            StreamCodec::H264 => "h264",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StreamParams {
    pub width: u32,
    pub fps: u32,
    pub host: Option<String>,
    pub token: Option<String>,
    pub codec: StreamCodec,
}

impl Default for StreamParams {
    fn default() -> Self {
        Self {
            width: 900,
            fps: 20,
            host: None,
            token: None,
            codec: StreamCodec::Jpeg,
        }
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum LiveCmd {
    TouchDown(f32, f32),
    TouchMove(f32, f32),
    TouchUp(f32, f32),
    Text(String),
    /// HID usage id, down/up.
    Key(u32, bool),
    Wheel(f32, f32, f32, f32),
    KeyFrame,
    SetDevice(String),
    SetParams(StreamParams),
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Log(String),
    Hello(serde_json::Value),
    State(serde_json::Value),
    Connected,
    Disconnected(String),
}

/// A decoded 14-byte binary frame header plus its payload.
#[derive(Debug, Clone, Copy)]
pub struct FrameMeta<'a> {
    pub kind: u8,
    pub key: bool,
    pub w: u16,
    pub h: u16,
    /// Serve timestamps are microseconds (WebCodecs wants microseconds too).
    pub ts: u64,
    pub payload: &'a [u8],
}

/// Parse the 14-byte binary frame header with key flag and timestamp.
pub fn parse_frame(data: &[u8]) -> Option<FrameMeta<'_>> {
    if data.len() < 14 {
        return None;
    }
    Some(FrameMeta {
        kind: data[0],
        key: data[1] == 1,
        w: u16::from_le_bytes([data[2], data[3]]),
        h: u16::from_le_bytes([data[4], data[5]]),
        ts: u64::from_le_bytes([
            data[6], data[7], data[8], data[9], data[10], data[11], data[12], data[13],
        ]),
        payload: &data[14..],
    })
}

/// Parse the 14-byte binary frame header. Returns (kind, fw, fh, payload).
pub fn parse_frame_header(data: &[u8]) -> Option<(u8, u16, u16, &[u8])> {
    parse_frame(data).map(|f| (f.kind, f.w, f.h, f.payload))
}

/// One H.264 access unit in Annex B form, with its display size.
#[derive(Debug, Clone)]
pub struct H264Frame {
    pub key: bool,
    pub w: u16,
    pub h: u16,
    pub ts: u64,
    pub data: Vec<u8>,
}

const H264_MAX_FRAMES: usize = 240;
const H264_MAX_BYTES: usize = 24 * 1024 * 1024;

#[derive(Default)]
struct H264Buffer {
    frames: std::collections::VecDeque<(u64, H264Frame)>,
    seq: u64,
    bytes: usize,
}

/// Latest-wins frame slot: the IO thread stores, the UI thread takes.
/// Stale frames are overwritten in place — no queueing, no backpressure.
#[derive(Clone)]
pub struct FrameSlot {
    inner: Arc<Mutex<Option<Frame>>>,
    h264: Arc<Mutex<H264Buffer>>,
}

impl FrameSlot {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
            h264: Arc::new(Mutex::new(H264Buffer::default())),
        }
    }
    pub fn store(&self, frame: Frame) -> bool {
        match self.inner.lock() {
            Ok(mut slot) => {
                *slot = Some(frame);
                true
            }
            Err(_) => false,
        }
    }
    pub fn take(&self) -> Option<Frame> {
        match self.inner.lock() {
            Ok(mut slot) => slot.take(),
            Err(_) => None,
        }
    }

    /// Append an H.264 access unit. The queue is bounded; if a consumer
    /// stalls past the cap the oldest frames are dropped, which the
    /// frontend notices as a sequence gap and answers with a keyframe.
    pub fn store_h264(&self, frame: H264Frame) {
        let Ok(mut b) = self.h264.lock() else { return };
        b.seq += 1;
        let seq = b.seq;
        b.bytes += frame.data.len();
        b.frames.push_back((seq, frame));
        while b.frames.len() > H264_MAX_FRAMES || b.bytes > H264_MAX_BYTES {
            if b.frames.len() <= 1 {
                break;
            }
            if let Some((_, old)) = b.frames.pop_front() {
                b.bytes = b.bytes.saturating_sub(old.data.len());
            }
        }
    }

    /// Frames newer than `after`, capped by count and bytes. The first
    /// tuple item is the newest sequence in the queue.
    pub fn h264_since(
        &self,
        after: u64,
        max_frames: usize,
        max_bytes: usize,
    ) -> (u64, Vec<(u64, H264Frame)>) {
        let Ok(b) = self.h264.lock() else {
            return (after, Vec::new());
        };
        let mut out = Vec::new();
        let mut bytes = 0usize;
        for (seq, frame) in b.frames.iter() {
            if *seq <= after {
                continue;
            }
            if out.len() >= max_frames || (bytes > 0 && bytes + frame.data.len() > max_bytes) {
                break;
            }
            bytes += frame.data.len();
            out.push((*seq, frame.clone()));
        }
        (b.seq, out)
    }

    pub fn h264_clear(&self) {
        if let Ok(mut b) = self.h264.lock() {
            b.frames.clear();
            b.seq = 0;
            b.bytes = 0;
        }
    }
}

impl Default for FrameSlot {
    fn default() -> Self {
        Self::new()
    }
}

fn cmd_to_json(cmd: &LiveCmd) -> Option<serde_json::Value> {
    match cmd {
        LiveCmd::TouchDown(x, y) => {
            Some(serde_json::json!({"t": "touch", "p": "down", "x": x, "y": y}))
        }
        LiveCmd::TouchMove(x, y) => {
            Some(serde_json::json!({"t": "touch", "p": "move", "x": x, "y": y}))
        }
        LiveCmd::TouchUp(x, y) => {
            Some(serde_json::json!({"t": "touch", "p": "up", "x": x, "y": y}))
        }
        LiveCmd::Text(s) => Some(serde_json::json!({"t": "text", "s": s})),
        LiveCmd::Key(u, d) => Some(serde_json::json!({"t": "key", "u": u, "d": d})),
        LiveCmd::Wheel(dx, dy, x, y) => {
            Some(serde_json::json!({"t": "wheel", "m": 1, "dx": dx, "dy": dy, "x": x, "y": y}))
        }
        LiveCmd::KeyFrame => Some(serde_json::json!({"t": "key-frame"})),
        LiveCmd::SetDevice(_) | LiveCmd::Shutdown | LiveCmd::SetParams(_) => None,
    }
}

fn resolve_target(
    backend: &SimboxBackend,
    wanted: &Option<String>,
    params: &StreamParams,
    ev: &std::sync::mpsc::Sender<StreamEvent>,
) -> Option<(String, String, String)> {
    if let (Some(host), Some(token)) = (&params.host, &params.token) {
        // Remote-serve override: skip local status entirely, but still
        // need the device id list (local simbox or remote? local list is
        // the source of ids; if unavailable the caller retries).
        match backend.list_devices() {
            Ok(devices) if !devices.is_empty() => {
                let chosen = match wanted {
                    Some(name) => devices
                        .iter()
                        .find(|d| &d.name == name)
                        .or_else(|| devices.first()),
                    None => devices.first(),
                };
                return chosen.map(|d| (host.clone(), token.clone(), d.id.clone()));
            }
            _ => return None,
        }
    }
    let (host, token) = match backend.serve_status() {
        Some(v) => v,
        None => {
            let _ = ev.send(StreamEvent::Log(
                "serve not running; starting x86sim serve...".into(),
            ));
            let _ = backend.serve_start(wanted.as_deref());
            match backend.serve_status() {
                Some(v) => v,
                None => {
                    let _ = ev.send(StreamEvent::Log(
                        "serve still not reachable; will retry".into(),
                    ));
                    return None;
                }
            }
        }
    };
    let devices = match backend.list_devices() {
        Ok(d) => d,
        Err(e) => {
            let _ = ev.send(StreamEvent::Log(format!("devices: {e}")));
            return None;
        }
    };
    if devices.is_empty() {
        let _ = ev.send(StreamEvent::Log(
            "no simbox devices found; create/boot one in the panel".into(),
        ));
        return None;
    }
    let chosen = match wanted {
        Some(name) => devices
            .iter()
            .find(|d| &d.name == name)
            .or_else(|| devices.first()),
        None => devices.first(),
    };
    chosen.map(|d| (host.clone(), token.clone(), d.id.clone()))
}

/// Sleep in short slices while watching for Shutdown / SetDevice.
fn sleep_polling(
    cmd_rx: &Receiver<LiveCmd>,
    dur: Duration,
    pending_device: &mut Option<String>,
    pending_params: &mut Option<StreamParams>,
) -> bool {
    let deadline = Instant::now() + dur;
    loop {
        match cmd_rx.try_recv() {
            Ok(LiveCmd::Shutdown) => return true,
            Ok(LiveCmd::SetDevice(name)) => *pending_device = Some(name),
            Ok(LiveCmd::SetParams(p)) => *pending_params = Some(p),
            Ok(_) => {}
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => return true,
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn spawn(
    cmd_rx: Receiver<LiveCmd>,
    frame_slot: FrameSlot,
    ev_tx: std::sync::mpsc::Sender<StreamEvent>,
    initial_device: Option<String>,
    initial_params: StreamParams,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let backend = SimboxBackend;
        let mut wanted: Option<String> = initial_device;
        let mut pending: Option<String> = None;
        let mut params = initial_params;
        let mut pending_params: Option<StreamParams> = None;
        let mut backoff = Duration::from_millis(500);
        let mut seq: u64 = 0;

        'outer: loop {
            if let Some(p) = pending.take() {
                wanted = Some(p);
            }
            if let Some(p) = pending_params.take() {
                params = p;
            }
            let (host, token, device_id) = match resolve_target(&backend, &wanted, &params, &ev_tx)
            {
                Some(v) => v,
                None => {
                    if sleep_polling(
                        &cmd_rx,
                        Duration::from_secs(3),
                        &mut pending,
                        &mut pending_params,
                    ) {
                        break 'outer;
                    }
                    continue 'outer;
                }
            };
            let codec = params.codec.as_str();
            let url = format!(
                "ws://{host}/ws/{device_id}?codec={codec}&w={}&q=1&fps={}&t={token}",
                params.width, params.fps
            );
            let _ = ev_tx.send(StreamEvent::Log(format!(
                "connecting ws://{host}/ws/{device_id}?codec={codec}&w={}&q=1&fps={}&t=REDACTED",
                params.width, params.fps
            )));
            let tcp = match TcpStream::connect(&host) {
                Ok(s) => s,
                Err(e) => {
                    let _ = ev_tx.send(StreamEvent::Disconnected(format!("tcp connect: {e}")));
                    if sleep_polling(&cmd_rx, backoff, &mut pending, &mut pending_params) {
                        break 'outer;
                    }
                    backoff = (backoff * 2).min(Duration::from_secs(5));
                    continue 'outer;
                }
            };
            // Blocking during handshake; the short read timeout that makes
            // the poll loop work is only set after a successful connect.
            let _ = tcp.set_write_timeout(Some(Duration::from_secs(5)));
            let _ = tcp.set_nodelay(true);
            let mut ws: WebSocket<TcpStream> = match client(url.as_str(), tcp) {
                Ok((ws, _resp)) => ws,
                Err(e) => {
                    let _ = ev_tx.send(StreamEvent::Disconnected(format!("ws handshake: {e}")));
                    if sleep_polling(&cmd_rx, backoff, &mut pending, &mut pending_params) {
                        break 'outer;
                    }
                    backoff = (backoff * 2).min(Duration::from_secs(5));
                    continue 'outer;
                }
            };
            let _ = ws
                .get_ref()
                .set_read_timeout(Some(Duration::from_millis(50)));
            frame_slot.h264_clear();
            let _ = ev_tx.send(StreamEvent::Connected);
            (wake)();
            backoff = Duration::from_millis(500);
            let mut last_frame_at = Instant::now();
            let mut last_keyframe_at = Instant::now() - Duration::from_secs(10);
            let mut last_jpeg_hash: u64 = 0;

            'inner: loop {
                // Drain commands.
                loop {
                    match cmd_rx.try_recv() {
                        Ok(LiveCmd::Shutdown) => break 'outer,
                        Ok(LiveCmd::SetDevice(name)) => {
                            pending = Some(name);
                            break 'inner;
                        }
                        Ok(LiveCmd::SetParams(p)) => {
                            pending_params = Some(p);
                            break 'inner;
                        }
                        Ok(cmd) => {
                            if let Some(v) = cmd_to_json(&cmd) {
                                if let Err(e) = ws.send(Message::Text(v.to_string().into())) {
                                    let _ = ev_tx
                                        .send(StreamEvent::Disconnected(format!("ws send: {e}")));
                                    break 'inner;
                                }
                            }
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => break 'outer,
                    }
                }
                // Static screen: ask for a fresh frame periodically.
                if last_frame_at.elapsed() > Duration::from_secs(2)
                    && last_keyframe_at.elapsed() > Duration::from_secs(2)
                {
                    last_keyframe_at = Instant::now();
                    let _ = ws.send(Message::Text(
                        serde_json::json!({"t": "key-frame"}).to_string().into(),
                    ));
                }
                match ws.read() {
                    Ok(Message::Binary(data)) => {
                        if let Some(meta) = parse_frame(&data) {
                            if meta.kind == 1 {
                                frame_slot.store_h264(H264Frame {
                                    key: meta.key,
                                    w: meta.w,
                                    h: meta.h,
                                    ts: meta.ts,
                                    data: meta.payload.to_vec(),
                                });
                                last_frame_at = Instant::now();
                                (wake)();
                            } else if meta.kind == 2 {
                                let payload = meta.payload;
                                // Skip re-decoding an identical frame (static
                                // screen): server resends the same JPEG on
                                // every key-frame request.
                                let mut hash: u64 = 0xcbf29ce484222325;
                                for b in payload {
                                    hash ^= *b as u64;
                                    hash = hash.wrapping_mul(0x100000001b3);
                                }
                                if hash == last_jpeg_hash && last_jpeg_hash != 0 {
                                    last_frame_at = Instant::now();
                                    continue 'inner;
                                }
                                last_jpeg_hash = hash;
                                match image::load_from_memory(payload) {
                                    Ok(img) => {
                                        let rgba = img.to_rgba8();
                                        let (w, h) = (rgba.width(), rgba.height());
                                        seq += 1;
                                        let frame = Frame {
                                            w,
                                            h,
                                            rgba: rgba.into_raw(),
                                            jpeg: payload.to_vec(),
                                            seq,
                                        };
                                        if frame_slot.store(frame) {
                                            last_frame_at = Instant::now();
                                            (wake)();
                                        }
                                    }
                                    Err(e) => {
                                        let _ = ev_tx
                                            .send(StreamEvent::Log(format!("jpeg decode: {e}")));
                                    }
                                }
                            }
                        }
                    }
                    Ok(Message::Text(t)) => {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                            match v.get("t").and_then(|x| x.as_str()) {
                                Some("hello") => {
                                    let _ = ev_tx.send(StreamEvent::Hello(v));
                                }
                                Some("state") => {
                                    let _ = ev_tx.send(StreamEvent::State(v));
                                }
                                Some("error") => {
                                    let _ = ev_tx.send(StreamEvent::Log(format!("serve: {v}")));
                                }
                                _ => {}
                            }
                            (wake)();
                        }
                    }
                    Ok(Message::Ping(p)) => {
                        let _ = ws.send(Message::Pong(p));
                    }
                    Ok(Message::Close(_)) | Ok(Message::Frame(_)) => {
                        let _ = ev_tx.send(StreamEvent::Disconnected("serve closed".into()));
                        break 'inner;
                    }
                    Ok(_) => {}
                    Err(tungstenite::Error::Io(e))
                        if e.kind() == io::ErrorKind::WouldBlock
                            || e.kind() == io::ErrorKind::TimedOut =>
                    {
                        continue 'inner;
                    }
                    Err(e) => {
                        let _ = ev_tx.send(StreamEvent::Disconnected(format!("ws read: {e}")));
                        break 'inner;
                    }
                }
            }
            // Reconnect with backoff, polling for shutdown/device changes.
            if sleep_polling(&cmd_rx, backoff, &mut pending, &mut pending_params) {
                break 'outer;
            }
            backoff = (backoff * 2).min(Duration::from_secs(5));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_parse() {
        let mut data = vec![0u8; 20];
        data[0] = 2;
        data[1] = 1;
        data[2] = 0x44;
        data[3] = 0x02;
        data[4] = 0x26;
        data[5] = 0x04;
        data[14] = 0xFF;
        data[15] = 0xD8;
        let (kind, fw, fh, payload) = parse_frame_header(&data).unwrap();
        assert_eq!(kind, 2);
        assert_eq!(fw, 0x0244);
        assert_eq!(fh, 0x0426);
        assert_eq!(&payload[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn latest_wins_drops_oldest() {
        let slot = FrameSlot::new();
        let mk = |seq: u64| Frame {
            w: 1,
            h: 1,
            rgba: vec![0, 0, 0, 255],
            jpeg: vec![1, 2],
            seq,
        };
        assert!(slot.store(mk(1)));
        assert!(slot.store(mk(2)));
        assert!(slot.store(mk(3)));
        assert_eq!(slot.take().unwrap().seq, 3);
        assert!(slot.take().is_none());
    }

    #[test]
    fn frame_meta_key_and_ts() {
        let mut data = vec![0u8; 20];
        data[0] = 1;
        data[1] = 1;
        data[2] = 0x80;
        data[3] = 0x03;
        data[4] = 0x9c;
        data[5] = 0x07;
        data[6..14].copy_from_slice(&123456u64.to_le_bytes());
        data[14] = 0x00;
        data[15] = 0x00;
        data[16] = 0x00;
        data[17] = 0x01;
        let f = parse_frame(&data).unwrap();
        assert_eq!(f.kind, 1);
        assert!(f.key);
        assert_eq!((f.w, f.h), (896, 1948));
        assert_eq!(f.ts, 123456);
        assert_eq!(f.payload.len(), 6);
        assert!(parse_frame(&data[..13]).is_none());
    }

    #[test]
    fn h264_queue_order_and_window() {
        let slot = FrameSlot::new();
        for i in 0..3u8 {
            slot.store_h264(H264Frame {
                key: i == 0,
                w: 4,
                h: 8,
                ts: u64::from(i) * 50_000,
                data: vec![i; 4],
            });
        }
        let (latest, frames) = slot.h264_since(0, 10, 1024);
        assert_eq!(latest, 3);
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[0].0, 1);
        assert!(frames[0].1.key);
        assert_eq!(frames[2].1.data, vec![2; 4]);

        let (latest, frames) = slot.h264_since(2, 10, 1024);
        assert_eq!(latest, 3);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].0, 3);

        // Byte cap: the first frame is returned alone when it already fills
        // the budget, later frames wait for the next poll.
        let (_, frames) = slot.h264_since(0, 10, 2);
        assert_eq!(frames.len(), 1);

        slot.h264_clear();
        let (latest, frames) = slot.h264_since(0, 10, 1024);
        assert_eq!(latest, 0);
        assert!(frames.is_empty());
    }

    #[test]
    fn touch_json_shape() {
        let v = cmd_to_json(&LiveCmd::TouchDown(0.5, 0.25)).unwrap();
        assert_eq!(v["t"], "touch");
        assert_eq!(v["p"], "down");
        assert_eq!(v["x"], 0.5);
    }
}
