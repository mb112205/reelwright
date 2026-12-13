# M0-EXP-003: wgpu viewer embedded in Qt 6 / QML

**Result: PASS.** Every automated check passed, and the owner confirmed on 2026-12-13 that resizing by dragging the window edge looks fine.

- **Date:** 2026-12-13
- **Machine:** Apple M5 Pro, built-in 3472×2266 display at 120 Hz, DPR 2
- **Libraries:** Qt 6.12.1 (Metal), wgpu 31.0.1
- **Reproduce:** `./run.sh` (3 measured runs) or `./run.sh --interactive` (no script; resize by hand)

## Question

Can a wgpu-rendered viewer live inside a Qt 6 Quick window, with QML drawn over it, at 4K and at least 60 fps, and resize without glitches? If not, the fallback is a native child window, and if that fails too, the GUI toolkit is reconsidered.

## Method

- **Renderer** (`renderer/`, a Rust static library with a C interface): wgpu renders a fresh 3840×2160 float (RGBA16F) frame on every call.
  - Frames rotate through 6 textures.
  - Each call submits the next frame and returns the newest one the GPU has finished. It never waits for the GPU.
  - Each frame writes its own frame number as 24 black/white blocks along the top, so a screen capture can be decoded independently of the program's log.
- **Qt side** (`app/main.mm`): a `QQuickItem` passes each finished texture to Qt Quick with `QNativeInterface::QSGMetalTexture::fromNative`, which wraps it without a copy.
  - At startup the app checks that Qt and wgpu use the **same Metal device object**. They do (`0x7a02564000` in both), so no cross-device sharing is needed.
  - A QML panel is drawn over the viewer, as real panels will be.
- **The app measures itself:**
  1. 12 s steady at 3332×2000 device pixels, the largest window that fits the screen.
  2. 8 s of continuous programmatic resizing, between 45% and 100% of that size.
  3. Window captures at two sizes. The frame number decoded from the image is compared with the one the program logged, and the image corners are checked to confirm the viewer fills the window.
- **Limits of the method:**
  - Frame times are recorded when Qt finishes each frame (`frameSwapped`), not when light leaves the display.
  - The display has fewer pixels than 4K, so 4K frames are rendered every frame and scaled down to the window.

## Results

All three runs from `out/stdout1-3.txt`:

| Phase | Frames/s | Median interval | p99 | Longest interval | Intervals > 2.5 refreshes | wgpu frames repeated / skipped |
| --- | --- | --- | --- | --- | --- | --- |
| Steady, run 1 | 120.0 | 8.32 ms | 9.69 ms | 9.96 ms | 0 | 0 / 0 |
| Steady, run 2 | 120.0 | 8.32 ms | 9.66 ms | 9.89 ms | 0 | 0 / 0 |
| Steady, run 3 | 120.0 | 8.33 ms | 9.62 ms | 9.99 ms | 0 | 0 / 0 |
| Resize, runs 1–3 | 174–182 | 5.1–6.8 ms | 11.5–12.0 ms | 13.5–15.0 ms | 0 | 39–57 / 11–14 |

- **Steady:** the viewer keeps up with the 120 Hz display. Every 4K frame wgpu renders is shown, none repeated or skipped, so 4K60 is met with twice the margin.
- **Resize:** Qt draws extra frames in response to resize events (hence more than 120 per second). Some of those reuse the latest wgpu frame. No frame took longer than two display refreshes.
- **Captures:** 9 of 9 were correct. The decoded frame number matched the log every time, and the viewer filled the window at both sizes.
- **CPU:** 0.18–0.25 ms per frame inside the renderer call.

An earlier, unscripted first run had one 75 ms stall in the steady phase. It didn't happen in the three measured runs. The only long gaps in those runs were at startup and during the deliberate captures, which pause rendering.

## Decision

- **Keep Qt 6 / QML.** The fallback (a native child window) isn't needed. The viewer is a normal Qt Quick item, so panels, overlays and controls can be QML on top of it.
- **Carry into M1/M2:**
  1. **Cross-queue sync.** This test relies on a ring of 6 textures for safety: wgpu won't overwrite a texture until 5 newer frames exist. The real viewer needs an explicit fence between wgpu's queue and Qt's (an `MTLSharedEvent`), or wgpu on Qt's command queue.
  2. **Shared device.** The shared device was confirmed by pointer comparison. The real app should create wgpu from Qt's device (`wgpu-hal` `Device::device_from_raw` plus `Adapter::create_device_from_hal`) rather than rely on the system handing both the same object.
  3. **Not tested yet:**
     - The CXX-Qt bridge. This test used a plain C interface; CXX-Qt is a thin layer over the same calls.
     - Showing decoded video (that is M0-EXP-002 combined with this test)
     - External 4K and HDR displays
     - Linux and Windows
- **Owner check, done 2026-12-13:** the owner resized the window by dragging its edges and corners (`./run.sh --interactive`) and reported no glitches. Programmatic resizing doesn't go through macOS's live-resize path, which is where Qt Metal windows have had glitches, so this check covers what the automated runs can't.
