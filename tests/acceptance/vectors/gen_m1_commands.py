#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate the starting project for the M1-CMD acceptance tests.

The commands in the first batch cannot create clips, transitions or nodes, so
the tests start from this file, which has them. It is built with the builders
of gen_m1_model.py (format page key order) and written with
json.dumps(doc, indent=2, ensure_ascii=False) + "\\n". IDs are three-digit
numbers that are not substrings of each other, so a test can look for an ID
in a refusal reason. Written from docs/format/project-v1.md only.

Output: m1_commands/start.rwproj
"""

import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import gen_m1_model as m  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "m1_commands")


def doc_start():
    R = m.R
    media = [
        m.media(101, "a.mov", "/media/a.mov", R(60), m.NTSC, "S-Log3 S-Gamut3.Cine"),
        m.media(102, "b.wav", "/media/b.wav", R(30), R(25), None),
        m.media(103, "unused.mov", "/media/unused.mov", R(10), R(24), None),
    ]
    n501 = m.node(501, "core.primaries@1", {"exposure": m.fconst(0.5)})
    n502 = m.node(502, "core.blur@1", {"radius": m.fconst(2.0)})
    g = m.graph([n501, n502], [m.conn(501, 502, 0)], 502)
    # clip 401 uses a.mov up to 10 + 20 = 30 s; 402 up to 5 s
    c401 = m.clip(401, 101, R(0), R(10), R(20), m.fconst(0.0), g)
    c402 = m.clip(402, 101, R(20), R(0), R(5), m.fconst(0.0), m.graph())
    v1 = m.track(301, "video", "V1", [c401, c402], [m.transition(601, 401, 402, R(1))])
    c403 = m.clip(403, 102, R(0), R(0), R(30), m.fconst(-3.0), m.graph())
    a1 = m.track(302, "audio", "A1", [c403], [])
    c404 = m.clip(404, 102, R(0), R(25), R(5), m.fconst(0.0), m.graph())
    locked = m.track(303, "video", "Locked", [c404], [], locked=True)
    s201 = m.sequence(201, "Edit", m.NTSC, 1920, 1080, [v1, a1, locked])
    s202 = m.sequence(202, "Empty", R(25), 1280, 720, [])
    st = m.settings(m.NTSC, 1920, 1080, 48000, "ACEScg", "Rec.1886 Rec.709 - Display")
    return m.top(700, m.project("Commands start", st, media, [s201, s202]))


def main():
    doc = doc_start()
    problems = m.check_doc(doc)
    assert not problems, problems
    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, "start.rwproj")
    with open(path, "wb") as f:
        f.write(m.canonical(doc))
    print(path)


if __name__ == "__main__":
    main()
