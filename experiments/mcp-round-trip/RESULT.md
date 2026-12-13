# M0-EXP-004: MCP round trip, command to rendered frame

**Result: PASS.** The worst round trip, from command to decoded image, was 280 ms against a 500 ms limit, and that was the deliberately worst case. A frame sized the way an AI operator would normally ask for it comes back in about 10 ms.

- **Date:** 2026-12-13
- **Machine:** Apple M5 Pro, wgpu 31.0.1 on Metal
- **Libraries:** server on the official Rust MCP SDK `rmcp` 3.13.0; client on the official Python MCP SDK 2.3.0 (protocol 2025-11-25)
- **Reproduce:** `./run.sh`

## Question

Can an MCP client change the project and get a rendered frame back fast enough that an AI operator can work in a tight look-and-adjust loop? The requirement is under 500 ms from command to image.

## Method

- **Server** (`server/`, Rust, `rmcp` over stdio):
  - A tiny project: a background, a box and an animated disc, held as plain data.
  - It changes only through `call_command` (`box.set`, `background.set`).
  - `render_frame` renders with wgpu at 1920×1080 in float, scales down on the GPU, encodes PNG or JPEG, and returns MCP image content (base64) plus a note of the server-side timings.
- **Client** (`client/round_trip.py`): the official **Python** MCP SDK, so client and server share no code. It starts the server, completes the MCP handshake, and lists the tools. Then, 60 times per configuration:
  1. Sends `box.set` with a seeded-random position, size and colour.
  2. Calls `render_frame`.
  3. Decodes the image and **checks it shows that command's result.** The box colour must be at the box centre and the background just outside it, within the per-format tolerance. The returned revision must match the command's revision.
- **Content types:**
  - *Flat*: plain colours, which compress to almost nothing.
  - *Detailed*: fixed-seed per-pixel noise of ±48 code values over the background. This is harder to compress than real footage, so it gives a worst case for image size.
- **Negative control:** `--control` expects the *previous* round's colour. Every check must then fail, proving the check can tell a fresh frame from a stale one.

## Results

Run 2 (`out/run2.txt`); run 1 (`out/run1-results.md`) agrees within 5 ms.

| Configuration | Image size | p50 ms | p95 ms | Max ms | Server render ms | Server encode ms | Client decode ms | Pixel checks |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1920×1080 PNG, flat | 42 KiB | 6.6 | 7.0 | 7.2 | 1.6 | 1.1 | 3.4 | 60/60 |
| 1920×1080 JPEG q90, flat | 58 KiB | 12.2 | 13.0 | 13.8 | 1.6 | 8.3 | 1.7 | 60/60 |
| 960×540 JPEG q85, flat | 16 KiB | 4.0 | 4.5 | 5.0 | 1.0 | 2.1 | 0.4 | 60/60 |
| 1920×1080 PNG, detailed | 7,409 KiB | 247.9 | 255.5 | **279.9** | 1.7 | 8.0 | 41.9 | 60/60 |
| 1920×1080 JPEG q90, detailed | 2,355 KiB | 74.0 | 74.8 | 76.4 | 1.7 | 33.6 | 15.8 | 60/60 |
| 960×540 JPEG q85, detailed | 285 KiB | 9.9 | 10.1 | 10.3 | 1.2 | 5.1 | 2.5 | 60/60 |

- **Startup:** starting the server and completing the handshake takes 34 ms. The first launch after a rebuild took 391 ms, while macOS checks the new binary.
- **First round trip:** 30 ms, including GPU pipeline setup.
- **Commands:** `call_command` takes about 0.2–0.4 ms.
- **Correctness:** 360 of 360 pixel and revision checks passed.
- **Negative control:** 360 of 360 stale-frame expectations were rejected.

**Where the time goes in the slow case.** For detailed 1080p PNG, rendering takes 1.7 ms and encoding 8 ms. About 196 ms is moving the image over the connection: 7.4 MB becomes about 9.9 MB of base64 inside one JSON message, which the client then parses and validates. Rendering is never the bottleneck; **image size is.**

## Decision

- **Keep the plan:** an MCP server over stdio, with images returned inline as MCP image content.
- **Carry into M1 (`mcp-server`):**
  1. **Return previews by default.** `render_frame` and `contact_sheet` should default to a downscaled JPEG or WebP, at most about 1568 px on the long side (roughly what a model can usefully see), so typical round trips take about 10 ms. Full-resolution, lossless frames for checking pixels exactly should be written to a file and returned as a link or resource, not sent inline. Exact numbers should come from the `measure` tool, not from pictures.
  2. **A failing tool must answer.** During this test a GPU validation error crashed the server's tool thread, and the client waited forever. The real server must turn panics and GPU errors into MCP errors with a message, and the acceptance tests should include a deliberately failing tool call.
  3. **Not tested yet:**
     - Real projects with decoding and effects. Render time grows with the project, but this test shows the protocol and image transfer add about 3–10 ms for preview-sized frames.
     - Claude as the client: the model's own response time comes on top and is outside Reelwright's control.
     - Transports other than stdio
     - Linux and Windows
