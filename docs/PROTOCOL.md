# x86sim serve stream protocol (as used by simdrive)

This document describes the live-viewer protocol simdrive speaks. It was
reverse-engineered from the observable behaviour of the serve web UI and
verified against a running x86sim server. It may change without notice;
treat it as the de-facto wire format, not a stable API.

## Endpoint discovery

Run: simbox native serve status --json

The output text contains lines like:

    x86sim serve: pid 120571, listening on 127.0.0.1:8080
    control (watch and drive):
      local        http://127.0.0.1:8080/?t=CONTROL_TOKEN
    view only:
      local        http://127.0.0.1:8080/?t=VIEW_TOKEN

The host:port comes from the first URL; the first ?t= value is the
control (drive) token. If serve is not running, start it with:

    simbox native serve start --json
    simbox native serve start --phone DEVICENAME --json

Device ids come from: simbox native devices --json
(each entry has id, name, model, os, state, path).

## WebSocket connection

    ws://HOST/ws/DEVICE_ID?codec=jpeg&w=WIDTH&q=QUALITY&fps=FPS&t=TOKEN

- codec=h264 is also offered by the server and decoded by browsers via
  WebCodecs; simdrive uses codec=jpeg for a dependency-light client.
- w is the requested frame width in pixels (server caps by q tier:
  540 / 900 / 1400); fps is a request hint (the server also sends on
  change; static screens may send a single frame until key-frame is
  requested).

## Server to client messages

Binary frames (14-byte header, all integers little-endian):

    byte 0      kind: 1 = H.264, 2 = JPEG, 3/4 = audio
    byte 1      keyframe flag
    bytes 2-3   frame width (u16)
    bytes 4-5   frame height (u16)
    bytes 6-13  timestamp, microseconds since epoch (u64)
    bytes 14..  payload (a complete JPEG for kind 2)

Text messages are JSON objects:

- hello: build, platform, model, name, phone, codec, corner, audio...
- state: running, orientation, hinge, inner_active
- error / expired

## Client to server messages (JSON text)

- touch: {t: touch, p: down|move|up, x, y}  (x/y normalised 0..1)
- touch2: {t: touch2, p, x1, y1, x2, y2}    two-finger (pinch/pan)
- pointer: {t: pointer, a: at|down|up|remove, x, y}
- text: {t: text, s}
- key: {t: key, u, d}                       HID usage id, d = down
- wheel: {t: wheel, m, dx, dy, x, y}
- key-frame: {t: key-frame}                 request a fresh frame
- hinge: {t: hinge, deg}                    Duo hinge (duo sessions)

A control (drive) token is required for touch/text/key messages to have
any effect; a view-only token still receives the stream.

## Security note

Anyone holding the control token can drive the device. simdrive redacts
tokens from all logs and UI output, and only connects to the endpoint it
discovered locally or one explicitly configured in config.toml.
