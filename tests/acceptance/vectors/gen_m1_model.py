#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate project-file fixtures for M1-MODEL-001 to M1-MODEL-007.

Truth source: docs/format/project-v1.md. Every document is built here as Python
dicts whose keys are inserted in the order the format page lists them (node
`params` sorted by code point) and written with exactly

    json.dumps(doc, indent=2, ensure_ascii=False) + "\\n"

encoded as UTF-8. Written from the format page only; never runs Reelwright.

Output, next to this script in m1_model/:
  valid/*.rwproj      canonical files that must load and save back byte for byte
  invalid/*.rwproj    one broken file per "Loading" rule; manifest.json gives the
                      expected error and the accepted JSON path(s)
  versions/*.rwproj   "Versions" section cases; listed in the same manifest
  manifest.json

A small independent validator (below) checks that every valid file follows the
page's rules and that every broken file breaks at least one; it is a self-check
of the fixtures, not an expected-value source.
"""

import copy
import json
import os
import re
from fractions import Fraction

I64_MAX = 2**63 - 1
I64_MIN = -(2**63)
U64_MAX = 2**64 - 1

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "m1_model")


def canonical(doc) -> bytes:
    return (json.dumps(doc, indent=2, ensure_ascii=False) + "\n").encode("utf-8")


# ---------------------------------------------------------------------------
# Builders (key order as listed in docs/format/project-v1.md)
# ---------------------------------------------------------------------------

def R(n, d=1) -> str:
    f = Fraction(n, d)
    assert I64_MIN <= f.numerator <= I64_MAX and 1 <= f.denominator <= I64_MAX, f
    return str(f.numerator) if f.denominator == 1 else f"{f.numerator}/{f.denominator}"


def top(next_id, project):
    return {"format": "reelwright-project", "schema_version": 1, "next_id": next_id,
            "project": project}


def project(name, settings, media, sequences):
    return {"name": name, "settings": settings, "media": media, "sequences": sequences}


def settings(frame_rate, width, height, sample_rate, working, output):
    return {"frame_rate": frame_rate, "width": width, "height": height,
            "sample_rate": sample_rate, "working_color_space": working,
            "output_color_space": output}


def media(id_, name, path, duration, frame_rate, color_space):
    return {"id": id_, "name": name, "path": path, "duration": duration,
            "frame_rate": frame_rate, "color_space": color_space}


def sequence(id_, name, frame_rate, width, height, tracks):
    return {"id": id_, "name": name, "frame_rate": frame_rate, "width": width,
            "height": height, "tracks": tracks}


def track(id_, kind, name, clips, transitions, muted=False, solo=False, locked=False):
    return {"id": id_, "kind": kind, "name": name, "muted": muted, "solo": solo,
            "locked": locked, "clips": clips, "transitions": transitions}


def clip(id_, media_id, start, source_in, duration, gain_db, graph):
    return {"id": id_, "media": media_id, "start": start, "source_in": source_in,
            "duration": duration, "gain_db": gain_db, "graph": graph}


def transition(id_, from_clip, to_clip, duration):
    return {"id": id_, "kind": "dissolve", "from_clip": from_clip, "to_clip": to_clip,
            "duration": duration}


def graph(nodes=(), connections=(), output=None):
    return {"nodes": list(nodes), "connections": list(connections), "output": output}


def node(id_, kind, params, enabled=True):
    return {"id": id_, "kind": kind, "enabled": enabled,
            "params": {k: params[k] for k in sorted(params)}}  # sorted by code point


def conn(from_, to, input_):
    return {"from": from_, "to": to, "input": input_}


def fconst(v):
    assert isinstance(v, float)
    return {"type": "float", "value": v}


def fcurve(default, keys):
    assert isinstance(default, float) and keys
    return {"type": "float", "curve": {"default": default, "keys": keys}}


def pint(v):
    return {"type": "int", "value": v}


def pbool(v):
    return {"type": "bool", "value": v}


def ptext(v):
    return {"type": "text", "value": v}


def key(time, value, interpolation, handles=None):
    k = {"time": time, "value": float(value), "interpolation": interpolation}
    if interpolation == "bezier":
        k["handles"] = [float(h) for h in handles]
    else:
        assert handles is None
    return k


class Ids:
    def __init__(self, start=1):
        self.next = start

    def __call__(self):
        v = self.next
        self.next += 1
        return v


NTSC = R(24000, 1001)

# Tricky reals (Python repr gives the canonical text).
TRICKY_REALS = [0.1, 1e-07, 1e+16, 1e+300, 5e-324, -0.0, 0.0, 123456789.0, 1.0, -1.5,
                1e15, 1e-05, 0.0001, 1e+22, 1e21, 1.7976931348623157e+308,
                2.2250738585072014e-308, 0.30000000000000004, -2.5e-310, 9007199254740993.0,
                100.0, 1234567890123456.8]

# Tricky text: non-ASCII, emoji, quotes, backslashes and every control character.
CONTROL = "".join(chr(c) for c in range(0x20))
TRICKY_TEXTS = [
    "",
    "plain",
    "Café ✂ «déjà vu» 日本語 עברית",
    "🎬🎞️👩🏽‍💻 🇯🇵",
    "quote \" and backslash \\ and slash /",
    "controls: " + CONTROL,
    "esc \x1b[0m bell \x07 nul \x00 del \x7f",
    "line\nbreak\r\ntab\tform\x0cback\x08",
    "separators \u2028 \u2029 nbsp \u00a0 bom \ufeff",
    "astral 𝄞 𐐷 and BMP high \uffff \ufffd",
]


# ---------------------------------------------------------------------------
# Valid documents
# ---------------------------------------------------------------------------

def doc_minimal():
    return top(1, project("Untitled", settings(NTSC, 1920, 1080, 48000, "ACEScg",
                                               "Rec.1886 Rec.709 - Display"), [], []))


def doc_empty_lists():
    ids = Ids()
    m = media(ids(), "clip.mov", "/tmp/clip.mov", R(10), R(24), None)
    s1 = sequence(ids(), "No tracks", R(24), 1280, 720, [])
    t_empty = track(ids(), "video", "V1", [], [])
    c = clip(ids(), m["id"], R(0), R(0), R(1), fconst(0.0), graph())
    t_one = track(ids(), "audio", "A1", [c], [])
    s2 = sequence(ids(), "Empty track", R(25), 1, 1, [t_empty, t_one])
    n = node(ids(), "core.noop@1", {})
    c2 = clip(ids(), m["id"], R(1), R(0), R(1), fconst(0.0), graph([n], [], None))
    t_one["clips"].append(c2)
    return top(ids.next, project("Empty lists", settings(R(30), 640, 480, 44100, "", ""),
                                 [m], [s1, s2]))


def full_doc_parts():
    """Several sequences, tracks of both kinds, transitions, graphs with
    connections, every parameter type, all interpolations, IDs crossing
    digit-count boundaries (9 -> 10, 99 -> 100) so numeric order != text order."""
    ids = Ids()
    m1 = media(ids(), "A001_C002.mov", "/Volumes/Shoot/A001_C002.mov", R(60), NTSC,
               "S-Log3 S-Gamut3.Cine")
    m2 = media(ids(), "interview.wav", "/Volumes/Audio/interview.wav", R(7200), R(25), None)
    m3 = media(ids(), "long.mov", "/Volumes/Archive/long.mov", R(I64_MAX, 1000), R(60000, 1001),
               "Apple Log")
    seq_a_id = ids()
    v1_id, v2_id, a1_id = ids(), ids(), ids()
    n_ids = [ids() for _ in range(4)]  # 8..11: connection `to` order 9 < 10 differs from text order
    # clips on V1
    c1_id, c2_id, c3_id = ids(), ids(), ids()
    t1_id = ids()
    while ids.next < 98:
        ids()
    c4_id = ids()  # 98 (audio)
    c5_id = ids()  # 99 (audio)
    t2_id = ids()  # 100
    exposure = fcurve(0.0, [
        key(R(-1001, 24000), 0.0, "linear"),
        key(R(0), 0.5, "hold"),
        key(R(1001, 48), 1.0, "bezier", [0.25, 0.1, 0.25, 1.0]),
        key(R(1001, 24), -0.25, "bezier", [0.0, -0.5, 1.0, 1.5]),
        key(R(100), 2.0, "linear"),
    ])
    n1 = node(n_ids[0], "core.primaries@1", {
        "exposure": exposure,
        "lift": fconst(-0.05),
        "mode": pint(2),
        "invert": pbool(False),
        "lut": ptext("looks/day.cube"),
    })
    n2 = node(n_ids[1], "core.blur@1", {
        "radius": fcurve(4.0, [key(R(0), 0.0, "hold"), key(R(1, 2), 8.0, "linear")]),
        "passes": pint(3),
    })
    n3 = node(n_ids[2], "core.mix@1", {"amount": fconst(0.5)}, enabled=False)
    n4 = node(n_ids[3], "core.grade@1", {"saturation": fconst(1.25)})
    conns = sorted([conn(n1["id"], n2["id"], 0), conn(n2["id"], n3["id"], 0),
                    conn(n1["id"], n3["id"], 1), conn(n3["id"], n4["id"], 0)],
                   key=lambda c: (c["to"], c["input"]))
    g1 = graph([n1, n2, n3, n4], conns, n4["id"])
    d1, d2, d3 = R(1001, 240), R(1001, 48), R(5)
    c1 = clip(c1_id, m1["id"], R(0), R(1001, 24), d1, fconst(0.0), g1)
    c1_end = Fraction(1001, 240)
    c2 = clip(c2_id, m1["id"], R(c1_end), R(0), d2,
              fcurve(-6.0, [key(R(-1), -60.0, "linear"), key(R(1000), 6.0, "hold")]), graph())
    c2_end = c1_end + Fraction(1001, 48)
    c3 = clip(c3_id, m1["id"], R(c2_end + 10), R(55), d3, fconst(-3.0), graph())
    v1 = track(v1_id, "video", "V1", [c1, c2, c3],
               [transition(t1_id, c1_id, c2_id, R(1001, 480))])
    v2 = track(v2_id, "video", "V2 (titles)", [], [], muted=True, locked=True)
    c4 = clip(c4_id, m2["id"], R(0), R(7000), R(100), fconst(0.0), graph())
    c5 = clip(c5_id, m2["id"], R(100), R(0), R(7200), fconst(1.5), graph())
    a1 = track(a1_id, "audio", "A1", [c4, c5], [transition(t2_id, c4_id, c5_id, R(1, 25))],
               solo=True)
    seq_a = sequence(seq_a_id, "Edit A", NTSC, 1920, 1080, [v1, v2, a1])
    # second sequence, 59.94 fps UHD, large rationals inside the media's range
    seq_b_id, vb_id, cb_id = ids(), ids(), ids()
    cb = clip(cb_id, m3["id"], R(1, 3),
              R(I64_MAX - 1000, 1000), R(1000, 1000), fconst(0.0), graph())
    seq_b = sequence(seq_b_id, "Edit B", R(60000, 1001), 3840, 2160,
                     [track(vb_id, "video", "V1", [cb], [])])
    seq_c = sequence(ids(), "Edit C (empty)", R(24), 2048, 858, [])
    doc = top(ids.next, project("Full project", settings(NTSC, 1920, 1080, 48000, "ACEScg",
                                                        "Rec.1886 Rec.709 - Display"),
                                [m1, m2, m3], [seq_a, seq_b, seq_c]))
    return doc


def doc_reals():
    ids = Ids()
    m = media(ids(), "m", "m", R(10), R(24), None)
    params = {}
    for i, v in enumerate(TRICKY_REALS):
        params[f"r{i:02d}"] = fconst(v)
    keys = []
    for i, v in enumerate(TRICKY_REALS):
        t = R(i - 3, 7)
        if i % 3 == 0:
            keys.append(key(t, v, "linear"))
        elif i % 3 == 1:
            keys.append(key(t, v, "hold"))
        else:
            # out_x / in_x in [0, 1]; out_y / in_y any real
            hx = [5e-324, 0.1, 1e-07, 1.0, 0.0, 0.30000000000000004][i % 6]
            keys.append(key(t, v, "bezier", [hx, -v if v == v else 0.0, 1.0 - hx, 1e+300]))
    params["curve"] = fcurve(-0.0, keys)
    params["one_key"] = fcurve(1e+16, [key(R(0), 5e-324, "bezier", [0.0, -0.0, 1.0, -1e+300])])
    n = node(ids(), "test.reals@1", params)
    c = clip(ids(), m["id"], R(0), R(0), R(10), fconst(-0.0), graph([n], [], n["id"]))
    s = sequence(ids(), "s", R(24), 16, 16, [track(ids(), "video", "v", [c], [])])
    return top(ids.next, project("reals", settings(R(24), 16, 16, 48000, "a", "b"), [m], [s]))


def doc_text():
    ids = Ids()
    meds = []
    for i, t in enumerate(TRICKY_TEXTS):
        meds.append(media(ids(), t, "/p/" + t, R(1), R(24), t if i % 2 else None))
    # parameter names that sort differently by code point and by UTF-16 unit
    names = ["Z", "a", "é", "ä", "😀", "\uff21", "\u00e9\u0301", "a b", "a\"q", "a\\b",
             "tab\tkey", "日本"]
    params = {}
    for i, nm in enumerate(names):
        params[nm] = ptext(TRICKY_TEXTS[i % len(TRICKY_TEXTS)])
    n = node(ids(), "test.text@1 «ü»", params)
    c = clip(ids(), meds[0]["id"], R(0), R(0), R(1), fconst(0.0), graph([n], [], None))
    tracks = [track(ids(), "video", TRICKY_TEXTS[5], [c], []),
              track(ids(), "audio", TRICKY_TEXTS[3], [], [])]
    s = sequence(ids(), TRICKY_TEXTS[2], R(24), 8, 8, tracks)
    st = settings(R(24), 8, 8, 48000, TRICKY_TEXTS[4], TRICKY_TEXTS[6])
    return top(ids.next, project(TRICKY_TEXTS[7], st, meds, [s]))


def doc_rationals():
    ids = Ids()
    big = I64_MAX
    m = media(ids(), "big", "big", R(big), R(big, big - 1), None)
    keys = [key(R(I64_MIN, 3), 1.0, "linear"), key(R(I64_MIN, big), 2.0, "linear"),
            key(R(-1, big), 3.0, "hold"), key(R(0), 4.0, "linear"), key(R(1, big), 5.0, "linear"),
            key(R(big - 1, big), 6.0, "linear"), key(R(big, 2), 7.0, "linear"),
            key(R(big), 8.0, "linear")]
    n = node(ids(), "test.rationals@1", {"k": fcurve(0.0, keys)})
    c1 = clip(ids(), m["id"], R(0), R(big - 10), R(5), fconst(0.0), graph([n], [], n["id"]))
    c2 = clip(ids(), m["id"], R(5), R(1, big), R(big - 2, 2), fconst(0.0), graph())
    s = sequence(ids(), "s", R(big, 1001), 1, 1, [track(ids(), "video", "v", [c1, c2], [])])
    return top(ids.next, project("rationals", settings(R(1, big), 2, 2, 1, "x", "y"), [m], [s]))


def doc_id_gaps():
    """IDs with gaps (deleted objects) and next_id far above the largest ID."""
    m = media(5, "m", "m", R(10), R(24), None)
    c = clip(17, 5, R(0), R(0), R(1), fconst(0.0), graph())
    s = sequence(999, "s", R(24), 2, 2, [track(42, "video", "v", [c], [])])
    return top(1000, project("gaps", settings(R(24), 2, 2, 48000, "x", "y"), [m], [s]))


def doc_api_template():
    """A one-clip file the Rust tests load to obtain a `Clip` value (the
    requirement does not state the Rust type of `gain_db`)."""
    m = media(1, "t", "t", R(1), R(24), None)
    c = clip(4, 1, R(0), R(0), R(1), fconst(-3.5), graph())
    s = sequence(2, "t", R(24), 2, 2, [track(3, "video", "t", [c], [])])
    return top(5, project("template", settings(R(24), 2, 2, 48000, "x", "y"), [m], [s]))


# Values shared with tests/acceptance/tests/m1_model.rs (api_built_project()).
API_NAME = "Brief — «Café» 🎬\n\"v2\"\\final\t\x1b"
API_MEDIA_A_PATH = "/Volumes/Shoot Day 1/Ünïcødé/A001_C002_0815XY.mov"
API_MEDIA_B_NAME = "voice\x1b[0m.wav"
API_MEDIA_B_PATH = "C:\\Audio\\voice.wav"
API_LUT = "looks/Ünïcødé \"day\".cube"


def doc_api_built():
    """Mirror of api_built_project() in m1_model.rs, built independently here.
    IDs in allocation order: 1 media A, 2 media B, 3 sequence, 4 V1, 5 A1,
    6 clip 1, 7 clip 2, 8 transition, 9..11 nodes, 12 audio clip; next_id 13."""
    st = settings(NTSC, 3840, 2160, 48000, "ACEScg", "Rec.1886 Rec.709 - Display")
    ma = media(1, "A001_C002_0815XY.mov", API_MEDIA_A_PATH, R(600600, 24000), NTSC,
               "S-Log3 S-Gamut3.Cine")
    mb = media(2, API_MEDIA_B_NAME, API_MEDIA_B_PATH, R(3600), R(25), None)
    exposure = fcurve(1e+16, [
        key(R(I64_MIN, 3), -1e-07, "linear"),
        key(R(-1001, 24000), 0.1, "linear"),
        key(R(0), 5e-324, "hold"),
        key(R(1001, 48), 1e+300, "bezier", [0.0, -0.5, 1.0, 1.5]),
        key(R(I64_MAX, 1000), 123456789.0, "bezier", [5e-324, 0.1, 0.30000000000000004, -0.0]),
    ])
    n1 = node(9, "core.primaries@1", {
        "exposure": exposure,
        "lift": fconst(-0.0),
        "mode": pint(I64_MIN),
        "invert": pbool(True),
        "lut": ptext(API_LUT),
    })
    n2 = node(10, "core.blur@1", {"radius": fconst(1e-07), "passes": pint(I64_MAX)})
    n3 = node(11, "core.mix@1", {}, enabled=False)
    g = graph([n1, n2, n3], [conn(9, 10, 0), conn(10, 11, 0), conn(9, 11, 1)], 11)
    c1 = clip(6, 1, R(0), R(1001, 240), R(1001, 48), fconst(-3.5), g)
    c2 = clip(7, 1, R(1001, 48), R(0), R(10), fconst(-3.5), graph())
    t = transition(8, 6, 7, R(1001, 1000))
    v1 = track(4, "video", "V1", [c1, c2], [t])
    c3 = clip(12, 2, R(0), R(0), R(3600), fconst(-3.5), graph())
    a1 = track(5, "audio", "A1 ✓", [c3], [], muted=True, locked=True)
    seq = sequence(3, "Main", NTSC, 1920, 1080, [v1, a1])
    return top(13, project(API_NAME, st, [ma, mb], [seq]))


def doc_api_empty():
    """Mirror of Project::new("", settings) with no objects: next_id 1."""
    st = settings(R(25), 720, 576, 48000, "Rec.709", "sRGB")
    return top(1, project("", st, [], []))


def doc_api_values():
    """api_built plus, through the API: every TRICKY_REALS value as constant
    float params r00.. on node 10 and every TRICKY_TEXTS value as text params
    t00.. on node 11 (see api_values in manifest.json)."""
    d = doc_api_built()
    g = d["project"]["sequences"][0]["tracks"][0]["clips"][0]["graph"]
    n2, n3 = g["nodes"][1], g["nodes"][2]
    p2 = dict(n2["params"])
    for i, v in enumerate(TRICKY_REALS):
        p2[f"r{i:02d}"] = fconst(v)
    n2["params"] = {k: p2[k] for k in sorted(p2)}
    p3 = dict(n3["params"])
    for i, t in enumerate(TRICKY_TEXTS):
        p3[f"t{i:02d}"] = ptext(t)
    n3["params"] = {k: p3[k] for k in sorted(p3)}
    return d


VALID = {
    "minimal": doc_minimal,
    "empty_lists": doc_empty_lists,
    "full": full_doc_parts,
    "reals": doc_reals,
    "text": doc_text,
    "rationals": doc_rationals,
    "id_gaps": doc_id_gaps,
    "api_template": doc_api_template,
    "api_built": doc_api_built,
    "api_empty": doc_api_empty,
    "api_values": doc_api_values,
}


# ---------------------------------------------------------------------------
# Broken documents: one per "Loading" rule
# ---------------------------------------------------------------------------

def base_broken():
    """Small valid document every broken file is derived from.
    ids: media 1, 2; sequence 3; V1 4; clips 5, 6, 7; transition 8;
    nodes 9, 10, 11 (in clip 5's graph); A1 12; audio clip 13; next_id 14."""
    gamma = fcurve(1.0, [key(R(0), 1.0, "linear"),
                         key(R(1), 2.0, "bezier", [0.25, 0.1, 0.25, 1.0]),
                         key(R(2), 0.5, "hold")])
    n9 = node(9, "core.primaries@1", {"amount": fconst(0.5), "gamma": gamma,
                                      "invert": pbool(False), "label": ptext("x")})
    n10 = node(10, "core.blur@1", {"radius": fconst(2.0), "steps": pint(3)})
    n11 = node(11, "core.mix@1", {})
    g = graph([n9, n10, n11], [conn(9, 10, 0), conn(10, 11, 0), conn(9, 11, 1)], 11)
    c5 = clip(5, 1, R(0), R(0), R(2), fconst(0.0), g)
    c6 = clip(6, 1, R(2), R(2), R(3), fconst(0.0), graph())
    c7 = clip(7, 2, R(6), R(0), R(1), fconst(0.0), graph())
    v1 = track(4, "video", "V1", [c5, c6, c7], [transition(8, 5, 6, R(1, 2))])
    c13 = clip(13, 2, R(0), R(0), R(5), fconst(0.0), graph())
    a1 = track(12, "audio", "A1", [c13], [])
    s = sequence(3, "S", R(24), 1920, 1080, [v1, a1])
    m1 = media(1, "a.mov", "/a.mov", R(10), R(24), None)
    m2 = media(2, "b.mov", "/b.mov", R(20), R(24), "Rec.709")
    return top(14, project("broken", settings(R(24), 1920, 1080, 48000, "ACEScg", "Rec.709"),
                           [m1, m2], [s]))


P = "project.sequences[0].tracks[0]"
C0, C1, C2 = P + ".clips[0]", P + ".clips[1]", P + ".clips[2]"
G = C0 + ".graph"
N0 = G + ".nodes[0]"
KEYS = N0 + ".params.gamma.curve.keys"
A = "project.sequences[0].tracks[1]"
AC0 = A + ".clips[0]"
TR0 = P + ".transitions[0]"


def at(d, path):
    """Navigate a path in the page's notation (simple identifiers only)."""
    cur = d
    for part in re.findall(r"[^.\[\]]+|\[\d+\]", path):
        cur = cur[int(part[1:-1])] if part.startswith("[") else cur[part]
    return cur


def parent_and_key(d, path):
    parts = re.findall(r"[^.\[\]]+|\[\d+\]", path)
    cur = d
    for part in parts[:-1]:
        cur = cur[int(part[1:-1])] if part.startswith("[") else cur[part]
    last = parts[-1]
    return cur, (int(last[1:-1]) if last.startswith("[") else last)


def setp(path, value):
    def f(d):
        p, k = parent_and_key(d, path)
        p[k] = value
    return f


def delp(path):
    def f(d):
        p, k = parent_and_key(d, path)
        del p[k]
    return f


def addp(path, k, value):
    def f(d):
        at(d, path)[k] = value
    return f


def seq(*fs):
    def f(d):
        for g in fs:
            g(d)
    return f


def swap(path, i, j):
    def f(d):
        lst = at(d, path)
        lst[i], lst[j] = lst[j], lst[i]
    return f


def cycle_paths(base, idxs):
    out = [G + ".connections"]
    for i in idxs:
        out += [f"{G}.connections[{i}]", f"{G}.connections[{i}].from", f"{G}.connections[{i}].to"]
    return out


def broken_cases():
    """(name, rule, mutation or raw-text function, expected error, accepted paths)."""
    cases = []

    def case(name, rule, mut, paths, error="Invalid"):
        cases.append({"name": name, "rule": rule, "mut": mut, "error": error, "paths": paths})

    def raw(name, rule, textfn):
        cases.append({"name": name, "rule": rule, "text": textfn, "error": "Parse", "paths": []})

    # --- invalid JSON
    raw("parse_trailing_comma", "invalid JSON",
        lambda t: t.replace('"next_id": 14,', '"next_id": 14,,', 1))
    raw("parse_truncated", "invalid JSON", lambda t: t[: len(t) // 2])
    raw("parse_empty", "invalid JSON", lambda t: "")
    raw("parse_raw_control_char_in_string", "invalid JSON",
        lambda t: t.replace('"name": "broken"', '"name": "bro\x01ken"', 1))
    raw("parse_bad_escape", "invalid JSON",
        lambda t: t.replace('"name": "broken"', '"name": "bro\\xken"', 1))
    raw("parse_single_quotes", "invalid JSON",
        lambda t: t.replace('"name": "broken"', "'name': 'broken'", 1))
    raw("parse_nan_literal", "invalid JSON",
        lambda t: t.replace('"value": 0.5', '"value": NaN', 1))
    raw("parse_two_documents", "invalid JSON", lambda t: t + t)

    # --- missing keys
    case("missing_key_clip_duration", "missing key", delp(C1 + ".duration"),
         [C1 + ".duration", C1])
    case("missing_key_settings_sample_rate", "missing key", delp("project.settings.sample_rate"),
         ["project.settings.sample_rate", "project.settings"])
    case("missing_key_next_id", "missing key", delp("next_id"), ["next_id"])
    case("missing_key_bezier_handles", "missing key", delp(KEYS + "[1].handles"),
         [KEYS + "[1].handles", KEYS + "[1]"])
    case("missing_key_media_color_space_null", "missing key",
         delp("project.media[0].color_space"),
         ["project.media[0].color_space", "project.media[0]"])
    case("missing_key_graph_output_null", "missing key", delp(P + ".clips[1].graph.output"),
         [P + ".clips[1].graph.output", P + ".clips[1].graph"])
    case("missing_key_param_type", "missing key", delp(N0 + ".params.amount.type"),
         [N0 + ".params.amount.type", N0 + ".params.amount"])

    # --- unknown keys
    case("unknown_key_track", "unknown key", addp(P, "colour", "red"), [P + ".colour"])
    case("unknown_key_top_level", "unknown key", lambda d: d.__setitem__("extra", 1), ["extra"])
    case("unknown_key_handles_on_linear_key", "unknown key",
         addp(KEYS + "[0]", "handles", [0.0, 0.0, 1.0, 1.0]), [KEYS + "[0].handles"])
    case("unknown_key_value_and_curve", "unknown key",
         addp(N0 + ".params.amount", "curve", {"default": 0.5, "keys": []}),
         [N0 + ".params.amount.curve", N0 + ".params.amount"])

    # --- wrong types
    case("wrong_type_width_string", "wrong type", setp("project.settings.width", "1920"),
         ["project.settings.width"])
    case("wrong_type_muted_string", "wrong type", setp(P + ".muted", "false"), [P + ".muted"])
    case("wrong_type_id_string", "wrong type", setp(AC0 + ".id", "13"), [AC0 + ".id"])
    case("wrong_type_id_float", "wrong type", setp(AC0 + ".id", 13.0), [AC0 + ".id"])
    case("wrong_type_id_negative", "wrong type", setp(AC0 + ".id", -13), [AC0 + ".id"])
    case("wrong_type_rational_as_number", "wrong type", setp(C0 + ".start", 0), [C0 + ".start"])
    case("wrong_type_real_as_string", "wrong type", setp(N0 + ".params.amount.value", "0.5"),
         [N0 + ".params.amount.value"])
    case("wrong_type_int_param_real", "wrong type",
         setp(G + ".nodes[1].params.steps.value", 3.5), [G + ".nodes[1].params.steps.value"])
    case("wrong_type_bool_param_int", "wrong type", setp(N0 + ".params.invert.value", 1),
         [N0 + ".params.invert.value"])
    case("wrong_type_text_param_null", "wrong type", setp(N0 + ".params.label.value", None),
         [N0 + ".params.label.value"])
    case("wrong_type_track_name_null", "wrong type", setp(P + ".name", None), [P + ".name"])
    case("wrong_type_node_enabled_string", "wrong type", setp(N0 + ".enabled", "yes"),
         [N0 + ".enabled"])
    case("wrong_type_clips_object", "wrong type", setp(A + ".clips", {}), [A + ".clips"])
    case("wrong_type_next_id_string", "wrong type", setp("next_id", "14"), ["next_id"])
    case("wrong_value_track_kind", "wrong type", setp(P + ".kind", "subtitle"), [P + ".kind"])
    case("wrong_value_interpolation", "wrong type", setp(KEYS + "[0].interpolation", "cubic"),
         [KEYS + "[0].interpolation"])
    case("wrong_value_param_type", "wrong type", setp(N0 + ".params.amount.type", "double"),
         [N0 + ".params.amount.type", N0 + ".params.amount"])
    case("wrong_value_transition_kind", "wrong type", setp(TR0 + ".kind", "wipe"),
         [TR0 + ".kind"])
    case("wrong_length_handles", "wrong type", setp(KEYS + "[1].handles", [0.25, 0.1, 0.25]),
         [KEYS + "[1].handles"])

    # --- rationals
    case("rational_not_lowest_terms", "rational", setp(C0 + ".duration", "4/2"),
         [C0 + ".duration"])
    case("rational_not_lowest_terms_fraction", "rational",
         setp("project.media[0].frame_rate", "48000/2002"), ["project.media[0].frame_rate"])
    case("rational_zero_denominator", "rational", setp("project.media[0].frame_rate", "24/0"),
         ["project.media[0].frame_rate"])
    case("rational_negative_denominator", "rational",
         setp("project.media[0].frame_rate", "-24/-1"), ["project.media[0].frame_rate"])
    case("rational_numerator_too_big", "rational",
         setp(KEYS + "[2].time", "9223372036854775808"), [KEYS + "[2].time"])
    case("rational_numerator_too_small", "rational",
         setp(KEYS + "[0].time", "-9223372036854775809"), [KEYS + "[0].time"])
    case("rational_denominator_too_big", "rational",
         setp(KEYS + "[0].time", "-1/9223372036854775808"), [KEYS + "[0].time"])
    case("rational_decimal_text", "rational", setp(C0 + ".start", "0.0"), [C0 + ".start"])
    case("rational_garbage", "rational", setp(C1 + ".duration", "three"), [C1 + ".duration"])

    # --- broken rules
    case("duplicate_id_same_kind", "duplicate IDs", setp("project.media[1].id", 1),
         ["project.media[1].id", "project.media[0].id"])
    case("duplicate_id_across_kinds", "duplicate IDs",
         seq(setp(G + ".nodes[1].id", 4), setp(G + ".connections[0].to", 4),
             setp(G + ".connections[1].from", 4)),
         [G + ".nodes[1].id", P + ".id"])
    case("id_equal_to_next_id", "ID >= next_id", setp("next_id", 13),
         [AC0 + ".id", "next_id"])
    case("id_above_next_id", "ID >= next_id", setp(AC0 + ".id", 40), [AC0 + ".id", "next_id"])
    case("id_zero", "IDs are positive", setp(AC0 + ".id", 0), [AC0 + ".id"])
    case("missing_ref_clip_media", "missing reference", setp(C2 + ".media", 77), [C2 + ".media"])
    case("missing_ref_transition_to_clip", "missing reference", setp(TR0 + ".to_clip", 77),
         [TR0 + ".to_clip"])
    case("missing_ref_connection_from", "missing reference", setp(G + ".connections[0].from", 77),
         [G + ".connections[0].from"])
    case("missing_ref_graph_output", "missing reference", setp(G + ".output", 77),
         [G + ".output"])
    # connection whose `from` node is in another clip's graph
    case("connection_from_other_graph", "missing reference",
         seq(lambda d: at(d, C1 + ".graph.nodes").append(node(14, "core.noop@1", {})),
             setp("next_id", 15),
             lambda d: at(d, G + ".connections").insert(1, conn(14, 10, 1))),
         [G + ".connections[1].from", G + ".connections[1]"])
    case("clips_overlap", "overlapping clips",
         seq(setp(C1 + ".start", "3/2"), setp(P + ".transitions", [])),
         [C1 + ".start", C1, C0 + ".duration"])
    case("clips_unsorted", "unsorted clips", swap(P + ".clips", 1, 2),
         [C1 + ".start", C1, C2 + ".start", C2])
    case("clip_past_media_end", "clip past media end",
         seq(setp(C2 + ".source_in", "39/2")),
         [C2 + ".source_in", C2 + ".duration", C2])
    case("clip_negative_start", "start >= 0", setp(AC0 + ".start", "-1/2"), [AC0 + ".start"])
    case("clip_negative_source_in", "source_in >= 0", setp(AC0 + ".source_in", "-1"),
         [AC0 + ".source_in"])
    case("clip_zero_duration", "duration > 0", setp(AC0 + ".duration", "0"),
         [AC0 + ".duration"])
    case("transition_not_at_cut", "bad transition", setp(C1 + ".start", "5/2"),
         [TR0 + ".to_clip", TR0 + ".from_clip", TR0, C1 + ".start"])
    case("transition_too_long", "bad transition", setp(TR0 + ".duration", "5/2"),
         [TR0 + ".duration"])
    case("transition_zero_duration", "bad transition", setp(TR0 + ".duration", "0"),
         [TR0 + ".duration"])
    case("transition_other_track", "bad transition",
         seq(setp(AC0 + ".start", "2"), setp(TR0 + ".to_clip", 13)),
         [TR0 + ".to_clip", TR0])
    case("transition_two_on_one_cut", "bad transition",
         seq(lambda d: at(d, P + ".transitions").append(transition(14, 5, 6, R(1, 4))),
             setp("next_id", 15)),
         [P + ".transitions[1]", P + ".transitions[1].from_clip",
          P + ".transitions[1].to_clip", P + ".transitions[0]"])
    case("transitions_unsorted", "bad transition",
         seq(setp(C2 + ".start", "5"),
             lambda d: at(d, P + ".transitions").insert(0, transition(14, 6, 7, R(1, 2))),
             setp("next_id", 15)),
         [P + ".transitions[0]", P + ".transitions[1]", P + ".transitions[0].from_clip",
          P + ".transitions[1].from_clip"])
    case("connection_cycle", "connection cycle",
         lambda d: at(d, G + ".connections").insert(0, conn(11, 9, 0)),
         cycle_paths(None, range(4)))
    case("connection_self_loop", "connection cycle",
         lambda d: at(d, G + ".connections").insert(0, conn(9, 9, 0)),
         cycle_paths(None, [0]))
    case("connection_duplicate_input", "one connection per (to, input)",
         lambda d: at(d, G + ".connections").append(conn(10, 11, 1)),
         [G + ".connections[3]", G + ".connections[3].input", G + ".connections[2]",
          G + ".connections[2].input"])
    case("connections_unsorted", "connections sorted", swap(G + ".connections", 0, 1),
         [G + ".connections[0]", G + ".connections[1]", G + ".connections[0].to",
          G + ".connections[1].to"])
    case("connection_negative_input", "input >= 0", setp(G + ".connections[0].input", -1),
         [G + ".connections[0].input"])
    case("keys_unsorted", "unsorted keys", swap(KEYS, 0, 1),
         [KEYS + "[0].time", KEYS + "[1].time", KEYS + "[0]", KEYS + "[1]"])
    case("keys_same_time", "unsorted keys", setp(KEYS + "[1].time", "0"),
         [KEYS + "[1].time", KEYS + "[1]", KEYS + "[0].time"])
    case("bezier_out_x_above_one", "Bezier out_x/in_x in [0, 1]",
         setp(KEYS + "[1].handles", [1.5, 0.1, 0.25, 1.0]), [KEYS + "[1].handles[0]"])
    case("bezier_in_x_below_zero", "Bezier out_x/in_x in [0, 1]",
         setp(KEYS + "[1].handles", [0.25, 0.1, -0.25, 1.0]), [KEYS + "[1].handles[2]"])
    case("settings_frame_rate_zero", "rational > 0", setp("project.settings.frame_rate", "0"),
         ["project.settings.frame_rate"])
    case("settings_width_zero", "integer > 0", setp("project.settings.width", 0),
         ["project.settings.width"])
    case("settings_sample_rate_negative", "integer > 0",
         setp("project.settings.sample_rate", -48000), ["project.settings.sample_rate"])
    case("sequence_height_zero", "integer > 0", setp("project.sequences[0].height", 0),
         ["project.sequences[0].height"])
    case("sequence_frame_rate_negative", "rational > 0",
         setp("project.sequences[0].frame_rate", "-24"), ["project.sequences[0].frame_rate"])
    case("media_frame_rate_negative", "rational > 0", setp("project.media[0].frame_rate", "-24"),
         ["project.media[0].frame_rate"])
    return cases


def version_cases():
    v1 = base_broken()
    out = []

    def case(name, doc_or_text, error, **extra):
        out.append({"name": name, "doc": doc_or_text, "error": error, **extra})

    for v in (2, 3, 999, U64_MAX):
        d = copy.deepcopy(v1)
        d["schema_version"] = v
        case(f"schema_version_{v}", d, "NewerVersion", found=v, newest=1)
    d = copy.deepcopy(v1)
    d["schema_version"] = 2
    d["project"]["future_field"] = {"anything": [1, 2, 3]}
    d["project"]["settings"]["width"] = "not checked in a newer file"
    case("schema_version_2_with_unknown_content", d, "NewerVersion", found=2, newest=1)
    d = copy.deepcopy(v1)
    d["schema_version"] = 0
    case("schema_version_0", d, "UnsupportedVersion", found=0)
    for name, doc in [
        ("not_a_project_empty_object", {}),
        ("not_a_project_array", []),
        ("not_a_project_number", 42),
        ("not_a_project_string", "reelwright-project"),
        ("not_a_project_null", None),
        ("not_a_project_wrong_format", {**v1, "format": "reelwright-projekt"}),
        ("not_a_project_format_case", {**v1, "format": "Reelwright-Project"}),
        ("not_a_project_format_number", {**v1, "format": 1}),
        ("not_a_project_format_missing", {k: v for k, v in v1.items() if k != "format"}),
    ]:
        case(name, doc, "NotAProject")
    return out


# ---------------------------------------------------------------------------
# Independent validator (self-check of the fixtures only)
# ---------------------------------------------------------------------------

RAT_RE = re.compile(r"(-?\d+)(?:/(-?\d+))?")


def check_doc(d):
    """Returns a list of problems (strings). Empty means valid per the page."""
    errs = []

    def err(path, why):
        errs.append(f"{path}: {why}")

    def keys_exact(obj, path, keys):
        if not isinstance(obj, dict):
            err(path, "not an object")
            return False
        if list(obj.keys()) != list(keys):
            err(path, f"keys {list(obj.keys())} != {list(keys)}")
            return False
        return True

    def is_int(v):
        return isinstance(v, int) and not isinstance(v, bool)

    def rational(v, path, positive=False, nonneg=False):
        if not isinstance(v, str):
            err(path, "rational not a string")
            return None
        m = RAT_RE.fullmatch(v)
        if not m:
            err(path, "rational syntax")
            return None
        n = int(m.group(1))
        dd = int(m.group(2)) if m.group(2) is not None else 1
        if dd <= 0:
            err(path, "denominator <= 0")
            return None
        if not (I64_MIN <= n <= I64_MAX and dd <= I64_MAX):
            err(path, "does not fit i64")
            return None
        f = Fraction(n, dd)
        if f.numerator != n or f.denominator != dd or (m.group(2) is not None and dd == 1):
            err(path, "not canonical")
        if positive and f <= 0:
            err(path, "must be > 0")
        if nonneg and f < 0:
            err(path, "must be >= 0")
        return f

    def real(v, path):
        if not isinstance(v, float) or v != v or v in (float("inf"), float("-inf")):
            err(path, "not a finite real")
            return False
        return True

    def text(v, path):
        if not isinstance(v, str):
            err(path, "not text")

    def boolean(v, path):
        if not isinstance(v, bool):
            err(path, "not a boolean")

    def posint(v, path):
        if not is_int(v) or v <= 0:
            err(path, "not a positive integer")

    ids = {}

    def reg_id(v, path):
        if not is_int(v) or v <= 0:
            err(path, "bad id")
            return
        if v in ids:
            err(path, f"duplicate id (also {ids[v]})")
        ids[v] = path

    if not isinstance(d, dict) or d.get("format") != "reelwright-project":
        return ["NotAProject"]
    if not keys_exact(d, "", ["format", "schema_version", "next_id", "project"]):
        return errs
    if d["schema_version"] != 1:
        return ["version"]
    next_id = d["next_id"]
    if not is_int(next_id):
        err("next_id", "not an integer")
    p = d["project"]
    if not keys_exact(p, "project", ["name", "settings", "media", "sequences"]):
        return errs
    text(p["name"], "project.name")
    s = p["settings"]
    if keys_exact(s, "project.settings", ["frame_rate", "width", "height", "sample_rate",
                                          "working_color_space", "output_color_space"]):
        rational(s["frame_rate"], "project.settings.frame_rate", positive=True)
        for k in ("width", "height", "sample_rate"):
            posint(s[k], f"project.settings.{k}")
        text(s["working_color_space"], "x")
        text(s["output_color_space"], "x")
    media_dur = {}
    if not isinstance(p["media"], list):
        err("project.media", "not a list")
    else:
        for i, m in enumerate(p["media"]):
            mp = f"project.media[{i}]"
            if not keys_exact(m, mp, ["id", "name", "path", "duration", "frame_rate",
                                      "color_space"]):
                continue
            reg_id(m["id"], mp + ".id")
            text(m["name"], mp + ".name")
            text(m["path"], mp + ".path")
            dur = rational(m["duration"], mp + ".duration", positive=True)
            rational(m["frame_rate"], mp + ".frame_rate", positive=True)
            if m["color_space"] is not None:
                text(m["color_space"], mp + ".color_space")
            media_dur[m["id"]] = dur
    clip_refs = []  # (path, media id, source_in, duration)
    graph_checks = []
    trans_checks = []
    if not isinstance(p["sequences"], list):
        err("project.sequences", "not a list")
        return errs
    for si, sq in enumerate(p["sequences"]):
        sp = f"project.sequences[{si}]"
        if not keys_exact(sq, sp, ["id", "name", "frame_rate", "width", "height", "tracks"]):
            continue
        reg_id(sq["id"], sp + ".id")
        text(sq["name"], sp + ".name")
        rational(sq["frame_rate"], sp + ".frame_rate", positive=True)
        posint(sq["width"], sp + ".width")
        posint(sq["height"], sp + ".height")
        if not isinstance(sq["tracks"], list):
            err(sp + ".tracks", "not a list")
            continue
        for ti, tr in enumerate(sq["tracks"]):
            tp = f"{sp}.tracks[{ti}]"
            if not keys_exact(tr, tp, ["id", "kind", "name", "muted", "solo", "locked", "clips",
                                       "transitions"]):
                continue
            reg_id(tr["id"], tp + ".id")
            if tr["kind"] not in ("video", "audio"):
                err(tp + ".kind", "bad kind")
            text(tr["name"], tp + ".name")
            for b in ("muted", "solo", "locked"):
                boolean(tr[b], f"{tp}.{b}")
            if not isinstance(tr["clips"], list):
                err(tp + ".clips", "not a list")
                continue
            spans = {}
            prev_end = None
            for ci, c in enumerate(tr["clips"]):
                cp = f"{tp}.clips[{ci}]"
                if not keys_exact(c, cp, ["id", "media", "start", "source_in", "duration",
                                          "gain_db", "graph"]):
                    continue
                reg_id(c["id"], cp + ".id")
                st = rational(c["start"], cp + ".start", nonneg=True)
                si_ = rational(c["source_in"], cp + ".source_in", nonneg=True)
                du = rational(c["duration"], cp + ".duration", positive=True)
                check_param(c["gain_db"], cp + ".gain_db", err, real, text, boolean, rational,
                            only_float=True)
                clip_refs.append((cp, c["media"], si_, du))
                if st is not None and du is not None:
                    if prev_end is not None and st < prev_end:
                        err(cp + ".start", "overlaps or unsorted")
                    prev_end = st + du
                    spans[c["id"]] = (st, du)
                graph_checks.append((cp + ".graph", c["graph"]))
            if not isinstance(tr["transitions"], list):
                err(tp + ".transitions", "not a list")
                continue
            for i, t in enumerate(tr["transitions"]):
                if isinstance(t, dict) and "id" in t:
                    reg_id(t["id"], f"{tp}.transitions[{i}].id")
            for c in tr["clips"]:
                if isinstance(c, dict) and isinstance(c.get("graph"), dict):
                    for ni, n in enumerate(c["graph"].get("nodes", [])):
                        if isinstance(n, dict) and "id" in n:
                            reg_id(n["id"], f"{tp}.clips[?].graph.nodes[{ni}].id")
            trans_checks.append((tp, tr["transitions"], spans))
    if is_int(next_id):
        for v, path in ids.items():
            if v >= next_id:
                err(path, "id >= next_id")
    for cp, mid, si_, du in clip_refs:
        if mid not in media_dur:
            err(cp + ".media", "missing media")
        elif None not in (si_, du, media_dur[mid]) and si_ + du > media_dur[mid]:
            err(cp + ".duration", "past media end")
    for tp, trs, spans in trans_checks:
        prev = None
        cuts = set()
        for i, t in enumerate(trs):
            xp = f"{tp}.transitions[{i}]"
            if not keys_exact(t, xp, ["id", "kind", "from_clip", "to_clip", "duration"]):
                continue
            if t["kind"] != "dissolve":
                err(xp + ".kind", "bad kind")
            du = rational(t["duration"], xp + ".duration", positive=True)
            a, b = spans.get(t["from_clip"]), spans.get(t["to_clip"])
            if a is None:
                err(xp + ".from_clip", "not a clip on this track")
                continue
            if b is None:
                err(xp + ".to_clip", "not a clip on this track")
                continue
            if b[0] != a[0] + a[1]:
                err(xp + ".to_clip", "not at the cut")
            if du is not None and du > min(a[1], b[1]):
                err(xp + ".duration", "too long")
            if (t["from_clip"], t["to_clip"]) in cuts:
                err(xp, "second transition on a cut")
            cuts.add((t["from_clip"], t["to_clip"]))
            if prev is not None and a[0] < prev:
                err(xp, "unsorted")
            prev = a[0]
    for gp, g in graph_checks:
        if not keys_exact(g, gp, ["nodes", "connections", "output"]):
            continue
        node_ids = set()
        for ni, n in enumerate(g["nodes"]):
            np_ = f"{gp}.nodes[{ni}]"
            if not keys_exact(n, np_, ["id", "kind", "enabled", "params"]):
                continue
            node_ids.add(n["id"])
            text(n["kind"], np_ + ".kind")
            boolean(n["enabled"], np_ + ".enabled")
            if not isinstance(n["params"], dict):
                err(np_ + ".params", "not an object")
                continue
            if list(n["params"]) != sorted(n["params"]):
                err(np_ + ".params", "keys not sorted")
            for k, v in n["params"].items():
                check_param(v, f"{np_}.params.{k}", err, real, text, boolean, rational)
        prev = None
        seen = set()
        edges = {}
        for ci, c in enumerate(g["connections"]):
            cp = f"{gp}.connections[{ci}]"
            if not keys_exact(c, cp, ["from", "to", "input"]):
                continue
            if c["from"] not in node_ids:
                err(cp + ".from", "not in this graph")
            if c["to"] not in node_ids:
                err(cp + ".to", "not in this graph")
            if not is_int(c["input"]) or c["input"] < 0:
                err(cp + ".input", "bad input")
                continue
            k = (c["to"], c["input"])
            if prev is not None and k < prev:
                err(cp, "unsorted")
            if k in seen:
                err(cp, "duplicate input")
            seen.add(k)
            prev = k
            edges.setdefault(c["from"], []).append(c["to"])
        # cycle check
        state = {}

        def dfs(u):
            state[u] = 1
            for v in edges.get(u, []):
                if state.get(v) == 1 or (state.get(v) is None and dfs(v)):
                    return True
            state[u] = 2
            return False

        if any(state.get(u) is None and dfs(u) for u in list(edges)):
            err(gp + ".connections", "cycle")
        if g["output"] is not None and g["output"] not in node_ids:
            err(gp + ".output", "missing node")
    return errs


def check_param(v, path, err, real, text, boolean, rational, only_float=False):
    if not isinstance(v, dict) or "type" not in v:
        err(path, "bad parameter")
        return
    t = v["type"]
    if t == "float" and list(v) == ["type", "value"]:
        real(v["value"], path + ".value")
    elif t == "float" and list(v) == ["type", "curve"]:
        cv = v["curve"]
        if not isinstance(cv, dict) or list(cv) != ["default", "keys"]:
            err(path + ".curve", "bad curve")
            return
        real(cv["default"], path + ".curve.default")
        prev = None
        for i, k in enumerate(cv["keys"]):
            kp = f"{path}.curve.keys[{i}]"
            want = ["time", "value", "interpolation"]
            if isinstance(k, dict) and k.get("interpolation") == "bezier":
                want = want + ["handles"]
            if not isinstance(k, dict) or list(k) != want:
                err(kp, "bad key")
                continue
            tm = rational(k["time"], kp + ".time")
            real(k["value"], kp + ".value")
            if k["interpolation"] not in ("linear", "hold", "bezier"):
                err(kp + ".interpolation", "bad interpolation")
            if k["interpolation"] == "bezier":
                h = k["handles"]
                if not isinstance(h, list) or len(h) != 4:
                    err(kp + ".handles", "bad handles")
                else:
                    for j, x in enumerate(h):
                        real(x, f"{kp}.handles[{j}]")
                    for j in (0, 2):
                        if isinstance(h[j], float) and not (0.0 <= h[j] <= 1.0):
                            err(f"{kp}.handles[{j}]", "x handle outside [0, 1]")
            if tm is not None:
                if prev is not None and tm <= prev:
                    err(kp + ".time", "keys unsorted or equal")
                prev = tm
    elif only_float:
        err(path, "not a float parameter")
    elif t == "int" and list(v) == ["type", "value"]:
        if not isinstance(v["value"], int) or isinstance(v["value"], bool) \
                or not (I64_MIN <= v["value"] <= I64_MAX):
            err(path + ".value", "not an integer")
    elif t == "bool" and list(v) == ["type", "value"]:
        boolean(v["value"], path + ".value")
    elif t == "text" and list(v) == ["type", "value"]:
        text(v["value"], path + ".value")
    else:
        err(path, "bad parameter")


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

def strict_reject(name):
    raise ValueError(f"{name} is not JSON")


def write(path, data: bytes):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data)


def main():
    for sub in ("valid", "invalid", "versions"):
        d = os.path.join(OUT, sub)
        if os.path.isdir(d):
            for fn in os.listdir(d):
                os.remove(os.path.join(d, fn))
    manifest = {"generator": "gen_m1_model.py", "valid": [], "invalid": [], "versions": [],
                "api_values": {"reals": [repr(v) for v in TRICKY_REALS], "texts": TRICKY_TEXTS}}
    for name, fn in VALID.items():
        doc = fn()
        problems = check_doc(doc)
        assert not problems, (name, problems)
        data = canonical(doc)
        # canonical bytes parse back to the same document
        assert json.loads(data.decode("utf-8")) == doc
        write(os.path.join(OUT, "valid", name + ".rwproj"), data)
        manifest["valid"].append({"file": f"valid/{name}.rwproj", "next_id": doc["next_id"]})

    base = base_broken()
    assert not check_doc(base), check_doc(base)
    base_text = canonical(base).decode("utf-8")
    for c in broken_cases():
        if "text" in c:
            text = c["text"](base_text)
            try:
                # strict JSON (RFC 8259): NaN / Infinity are not JSON
                json.loads(text, parse_constant=strict_reject)
                raise AssertionError(f"{c['name']} is valid JSON")
            except (json.JSONDecodeError, ValueError) as e:
                assert "is valid JSON" not in str(e)
            data = text.encode("utf-8")
        else:
            d = copy.deepcopy(base)
            c["mut"](d)
            problems = check_doc(d)
            assert problems, f"{c['name']}: validator finds nothing wrong"
            data = canonical(d)
        write(os.path.join(OUT, "invalid", c["name"] + ".rwproj"), data)
        manifest["invalid"].append({"file": f"invalid/{c['name']}.rwproj", "rule": c["rule"],
                                    "error": c["error"], "paths": c["paths"]})
    for c in version_cases():
        data = canonical(c["doc"])
        write(os.path.join(OUT, "versions", c["name"] + ".rwproj"), data)
        entry = {"file": f"versions/{c['name']}.rwproj", "error": c["error"]}
        for k in ("found", "newest"):
            if k in c:
                entry[k] = c[k]
        manifest["versions"].append(entry)
    write(os.path.join(OUT, "manifest.json"),
          (json.dumps(manifest, indent=1, ensure_ascii=False) + "\n").encode("utf-8"))
    print(f"valid {len(manifest['valid'])}, invalid {len(manifest['invalid'])}, "
          f"versions {len(manifest['versions'])} -> {OUT}")


if __name__ == "__main__":
    main()
