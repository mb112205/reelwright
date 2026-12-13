"""M0-EXP-004 timing client (throwaway).

Uses the official MCP Python SDK (independent of the Rust server's SDK) to:
  1. start the server over stdio and complete the MCP handshake,
  2. time: call_command (move and recolour the box) -> render_frame -> decoded image,
  3. check every returned image shows what the command asked for (box colour at
     its centre, background outside it), so a stale or wrong frame cannot pass.

Pass (docs/requirements/m0.md, M0-EXP-004): command to returned frame image
under 500 ms. Judged on the worst warm round trip of each configuration.
"""

import asyncio
import base64
import io
import json
import random
import statistics
import sys
import time
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from PIL import Image

SERVER = Path(__file__).resolve().parent.parent / "server/target/release/mcp-round-trip-server"
LIMIT_MS = 500.0
ROUNDS = 60

CONFIGS = [
    # (label, render args, per-channel tolerance for the pixel check, background noise)
    ("1920x1080 PNG, flat", {"width": 1920, "format": "png"}, 0, 0),
    ("1920x1080 JPEG q90, flat", {"width": 1920, "format": "jpeg", "quality": 90}, 8, 0),
    ("960x540 JPEG q85, flat", {"width": 960, "format": "jpeg", "quality": 85}, 10, 0),
    ("1920x1080 PNG, detailed", {"width": 1920, "format": "png"}, 0, 48),
    ("1920x1080 JPEG q90, detailed", {"width": 1920, "format": "jpeg", "quality": 90}, 12, 48),
    ("960x540 JPEG q85, detailed", {"width": 960, "format": "jpeg", "quality": 85}, 14, 48),
]
# Negative control: --control expects the previous round's colour, so every
# check must fail if the checks can tell a stale frame from a fresh one.
CONTROL = "--control" in sys.argv
BACKGROUND = (32, 32, 40)


def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(round(p * (len(v) - 1))))]


def check(img, box, color, tol, noise):
    """Box colour at its centre; outside its left edge, background (within the noise)."""
    sx = img.width / 1920
    x, y, w, h = box
    inside = img.getpixel((int((x + w / 2) * sx), int((y + h / 2) * sx)))[:3]
    outside = img.getpixel((max(0, int((x - 20) * sx)), int((y + h / 2) * sx)))[:3]
    ok_in = all(abs(a - b) <= tol for a, b in zip(inside, color))
    ok_out = all(abs(a - b) <= tol + noise for a, b in zip(outside, BACKGROUND)) or x < 40
    return ok_in and ok_out, inside, outside


async def main():
    rng = random.Random(4)  # deterministic command sequence
    params = StdioServerParameters(command=str(SERVER))
    rows, failures = [], []
    t_spawn = time.perf_counter()
    async with stdio_client(params) as (read, write):
        async with ClientSession(read, write) as session:
            init = await session.initialize()
            t_ready = time.perf_counter()
            tools = await session.list_tools()
            names = sorted(t.name for t in tools.tools)
            print(f"server {init.server_info.name} {init.server_info.version}, protocol {init.protocol_version}, tools {names}")
            print(f"spawn + initialize: {(t_ready - t_spawn) * 1e3:.1f} ms")

            prev_color = [(200, 60, 40)]

            async def round_trip(label, args, n, tol, noise, rows_out, cold=False):
                x = rng.randrange(40, 1920 - 400, 8)
                y = rng.randrange(40, 900 - 300, 8)
                w, h = rng.randrange(80, 360, 8), rng.randrange(80, 260, 8)
                color = (rng.randrange(256), rng.randrange(256), rng.randrange(256))
                t0 = time.perf_counter()
                r1 = await session.call_tool(
                    "call_command",
                    {"command": "box.set", "params": {"x": x, "y": y, "w": w, "h": h, "color": list(color)}},
                )
                t1 = time.perf_counter()
                r2 = await session.call_tool("render_frame", {"time": n / 24, **args})
                t2 = time.perf_counter()
                img_block = next(c for c in r2.content if c.type == "image")
                meta = json.loads(next(c for c in r2.content if c.type == "text").text)
                img = Image.open(io.BytesIO(base64.b64decode(img_block.data)))
                img.load()
                t3 = time.perf_counter()
                rev = json.loads(r1.content[0].text)["revision"]
                expected = prev_color[0] if CONTROL else color
                prev_color[0] = color
                ok, inside, outside = check(img, (x, y, w, h), expected, tol, noise)
                ok = ok and meta["revision"] == rev and not r1.is_error and not r2.is_error
                if not ok:
                    failures.append((label, n, expected, inside, outside, meta["revision"], rev))
                rows_out.append({
                    "total": (t3 - t0) * 1e3,
                    "command": (t1 - t0) * 1e3,
                    "render_call": (t2 - t1) * 1e3,
                    "decode": (t3 - t2) * 1e3,
                    "server_render": meta["server_render_ms"],
                    "server_encode": meta["server_encode_ms"],
                    "bytes": meta["bytes"],
                    "cold": cold,
                })

            cold = []
            await round_trip("cold", CONFIGS[0][1], 0, CONFIGS[0][2], 0, cold, cold=True)
            print(f"cold first round trip (pipelines, first allocations): {cold[0]['total']:.1f} ms")

            for label, args, tol, noise in CONFIGS:
                await session.call_tool("call_command", {"command": "background.set", "params": {"color": list(BACKGROUND), "noise": noise}})
                rs = []
                for n in range(ROUNDS):
                    await round_trip(label, args, n, tol, noise, rs)
                rows.append((label, rs))

    md = ["| Configuration | Round trips | Image size | p50 ms | p95 ms | Max ms | Command ms (p50) | Render call ms (p50) | Server render ms (p50) | Server encode ms (p50) | Client decode ms (p50) | Pixel checks |",
          "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"]
    worst = 0.0
    for label, rs in rows:
        tot = [r["total"] for r in rs]
        worst = max(worst, max(tot))
        med = lambda k: statistics.median(r[k] for r in rs)
        md.append(f"| {label} | {len(rs)} | {statistics.median(r['bytes'] for r in rs) / 1024:.0f} KiB | {pct(tot, .5):.1f} | {pct(tot, .95):.1f} | {max(tot):.1f} | "
                  f"{med('command'):.2f} | {med('render_call'):.1f} | {med('server_render'):.1f} | {med('server_encode'):.1f} | {med('decode'):.1f} | "
                  f"{len(rs) - sum(1 for f in failures if f[0] == label)}/{len(rs)} |")
    print("\n".join(md))
    print(f"cold first round trip: {cold[0]['total']:.1f} ms")
    print(f"pixel/revision check failures: {len(failures)}")
    for f in failures[:5]:
        print("  FAIL", f)
    if CONTROL:
        caught = sum(1 for f in failures if f[0] != "cold")
        print(f"negative control: {caught}/{ROUNDS * len(CONFIGS)} stale-frame expectations rejected")
        return 0 if caught == ROUNDS * len(CONFIGS) else 1
    passed = worst < LIMIT_MS and not failures and cold[0]["total"] < LIMIT_MS
    print(f"worst warm round trip {worst:.1f} ms (limit {LIMIT_MS:.0f}) -> {'PASS' if passed else 'FAIL'}")
    Path(__file__).resolve().parent.parent.joinpath("out").mkdir(exist_ok=True)
    Path(__file__).resolve().parent.parent.joinpath("out/results.md").write_text(
        "\n".join(md) + f"\n\nCold first round trip: {cold[0]['total']:.1f} ms\n\nPixel/revision check failures: {len(failures)}\n")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(asyncio.run(main()))
