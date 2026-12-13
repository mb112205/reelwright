#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate expected values for M1-TIME-010 to M1-TIME-016.

Truth sources (docs/requirements/m1.md, .claude/skills/qa/reference/truth-sources.md):
  * exact rational arithmetic: Python `fractions.Fraction` (arbitrary-precision ints)
  * floor / rounding: `math.floor` on Fractions
  * linear and hold keys: analytic formula, evaluated exactly with Fraction
  * Bezier keys: CSS Easing Functions Level 1 cubic-bezier(), solved with
    mpmath at 50 significant digits by bisection on x(s) = u.

Written from the requirement text only; it never runs Reelwright.
Output: m1_time_vectors.json next to this script. Regenerate with the command
in README.md. The output is deterministic (fixed seed, sorted keys).
"""

import json
import math
import os
import random
from fractions import Fraction

import mpmath

mpmath.mp.dps = 50

I64_MAX = 2**63 - 1
I64_MIN = -(2**63)
SEED = 20261213
NTSC = Fraction(24000, 1001)


def fits(f: Fraction) -> bool:
    """A value is representable when its lowest-terms numerator is an i64
    and its positive denominator is an i64 (1..=i64::MAX)."""
    return I64_MIN <= f.numerator <= I64_MAX and 1 <= f.denominator <= I64_MAX


def uses_min(*fs) -> bool:
    return any(f.numerator == I64_MIN for f in fs)


def rat(f: Fraction) -> dict:
    assert fits(f), f
    return {"num": str(f.numerator), "den": str(f.denominator)}


def raw(n: int, d: int) -> dict:
    """An un-normalised (num, den) pair passed to Rational::new as written."""
    assert I64_MIN <= n <= I64_MAX and I64_MIN <= d <= I64_MAX
    return {"num": str(n), "den": str(d)}


def fl(x: float) -> str:
    """f64 written as the shortest decimal that round-trips (Python repr)."""
    assert isinstance(x, float)
    return repr(x)


# --------------------------------------------------------------------------
# M1-TIME-010: construction, lowest terms, positive denominator
# --------------------------------------------------------------------------

def gen_new():
    inputs = [
        (2, -4), (-2, 4), (-2, -4), (2, 4), (6, -4), (0, 1), (0, -5), (0, I64_MAX),
        (0, I64_MIN), (1, 1), (-1, -1), (7, 7), (24000, 1001), (48000, 2002),
        (-48000, -2002), (1001, -24000), (I64_MAX, I64_MAX), (I64_MAX, -I64_MAX),
        (I64_MIN, I64_MIN), (I64_MIN, 2), (2, I64_MIN), (I64_MIN, 4), (I64_MIN, -2),
        (I64_MAX, 1), (-I64_MAX, 1), (I64_MAX, -1), (1, I64_MAX), (1, -I64_MAX),
        (I64_MAX - 1, I64_MAX - 1), (I64_MAX - 1, 2), (2**62, 2**61), (3**39, 3**38),
        (I64_MAX, 49), (49, I64_MAX), (-49, I64_MAX),
        # results that need numerator i64::MIN (kept apart, see uses_i64_min)
        (I64_MIN, 1), (I64_MIN, 3), (I64_MIN, I64_MAX), (I64_MIN, -I64_MAX),
        # results that do not fit in i64: Overflow (owner decision 2026-12-13)
        (I64_MIN, -1), (1, I64_MIN), (-1, I64_MIN), (3, I64_MIN), (I64_MIN, -3),
        # zero denominators
        (0, 0), (1, 0), (-1, 0), (I64_MAX, 0), (I64_MIN, 0),
    ]
    out = []
    for n, d in inputs:
        case = {"input": raw(n, d)}
        if d == 0:
            case["expect"] = {"err": "ZeroDenominator"}
            case["uses_i64_min"] = False
        else:
            f = Fraction(n, d)
            if fits(f):
                case["expect"] = {"ok": rat(f)}
                case["uses_i64_min"] = uses_min(f)
            else:
                case["expect"] = {"err": "Overflow"}
                case["uses_i64_min"] = False
        out.append(case)
    return out


def gen_display():
    cases = [(2, -4), (4, 2), (0, -3), (-6, 3), (24000, 1001), (1001, -24000),
             (I64_MAX, 1), (1, I64_MAX), (-I64_MAX, 7)]
    out = []
    for n, d in cases:
        f = Fraction(n, d)
        text = str(f.numerator) if f.denominator == 1 else f"{f.numerator}/{f.denominator}"
        out.append({"input": raw(n, d), "expect": text})
    return out


# --------------------------------------------------------------------------
# M1-TIME-011: checked arithmetic
# --------------------------------------------------------------------------

def operands():
    p = 9223372036854775783  # largest prime below 2**63
    base = [
        Fraction(0), Fraction(1), Fraction(-1), Fraction(1, 2), Fraction(-1, 3),
        Fraction(2, 3), NTSC, 1 / NTSC, Fraction(30000, 1001), Fraction(-7, 5),
        Fraction(I64_MAX), Fraction(-I64_MAX), Fraction(1, I64_MAX), Fraction(-1, I64_MAX),
        Fraction(I64_MAX - 1, I64_MAX), Fraction(I64_MAX, I64_MAX - 1),
        Fraction(p), Fraction(1, p), Fraction(p, I64_MAX), Fraction(2**62), Fraction(3**39),
        Fraction(1, 3**39), Fraction(2**62, 3**39), Fraction(3**39, 2**62),
        Fraction(I64_MAX // 49), Fraction(49, I64_MAX), Fraction(2**31 - 1, 2**31),
        Fraction(2**32 + 1, 2**32 - 1), Fraction(I64_MAX, 2), Fraction(-I64_MAX, 3),
    ]
    with_min = [Fraction(I64_MIN), Fraction(I64_MIN, 3), Fraction(I64_MIN, I64_MAX),
                Fraction(I64_MIN + 1)]
    for f in base + with_min:
        assert fits(f), f
    return base, with_min


def random_operands(rng, count):
    out = []
    while len(out) < count:
        nb = rng.choice([4, 16, 31, 32, 33, 48, 53, 62, 63])
        db = rng.choice([1, 4, 16, 31, 32, 33, 48, 53, 62, 63])
        n = rng.randrange(-(2**nb) + 1, 2**nb)
        d = rng.randrange(1, 2**db)
        f = Fraction(n, d)
        if fits(f):
            out.append(f)
    return out


def apply(op, a, b):
    if op == "add":
        return a + b
    if op == "sub":
        return a - b
    if op == "mul":
        return a * b
    if op == "div":
        return None if b == 0 else a / b
    raise ValueError(op)


def gen_arith():
    rng = random.Random(SEED)
    base, with_min = operands()
    rand = random_operands(rng, 40)
    pairs = []
    pool = base + with_min
    for a in pool:
        for b in pool:
            pairs.append((a, b))
    for _ in range(400):
        pairs.append((rng.choice(rand + base), rng.choice(rand + base)))
    # results that fit only after cancelling a huge intermediate value
    pairs += [
        (Fraction(I64_MAX, 2), Fraction(2, I64_MAX)),
        (Fraction(I64_MAX - 1, I64_MAX), Fraction(1, I64_MAX)),
        (Fraction(1, I64_MAX), Fraction(-1, I64_MAX)),
        (Fraction(3**39, 2**62), Fraction(2**62, 3**39)),
        (Fraction(I64_MAX), Fraction(I64_MAX)),
    ]
    out = []
    for a, b in pairs:
        for op in ("add", "sub", "mul", "div"):
            r = apply(op, a, b)
            case = {"op": op, "a": rat(a), "b": rat(b)}
            if r is None:
                case["expect"] = {"err": "DivideByZero"}
                case["uses_i64_min"] = uses_min(a, b)
            elif fits(r):
                case["expect"] = {"ok": rat(r)}
                case["uses_i64_min"] = uses_min(a, b, r)
            else:
                case["expect"] = {"err": "Overflow"}
                case["uses_i64_min"] = uses_min(a, b)
            out.append(case)
    return out


# --------------------------------------------------------------------------
# M1-TIME-012: ordering, equality, hashing
# --------------------------------------------------------------------------

def gen_compare():
    base, _ = operands()
    rng = random.Random(SEED + 1)
    rand = random_operands(rng, 30)
    special = [
        (Fraction(1, 3), Fraction(333333333, 999999998)),
        (Fraction(2**53 + 1, 2**53), Fraction(1)),           # equal as f64
        (Fraction(2**62 + 1, 2**62), Fraction(2**62 + 2, 2**62 + 1)),
        (Fraction(I64_MAX - 1, I64_MAX), Fraction(I64_MAX - 2, I64_MAX - 1)),
        (Fraction(-(I64_MAX - 1), I64_MAX), Fraction(-(I64_MAX - 2), I64_MAX - 1)),
        (Fraction(I64_MAX, I64_MAX - 1), Fraction(I64_MAX - 1, I64_MAX - 2)),
        (Fraction(1, I64_MAX), Fraction(1, I64_MAX - 1)),
        (Fraction(-1, I64_MAX), Fraction(0)),
        (Fraction(3**39, 2**62), Fraction(3**39 - 1, 2**62 - 1)),
        (NTSC, Fraction(23976, 1000)),
        (Fraction(I64_MAX), Fraction(I64_MAX - 1)),
    ]
    pairs = []
    pool = base + rand
    for a in pool:
        for b in pool:
            pairs.append((a, b))
    for a, b in special:
        pairs += [(a, b), (b, a)]
    out = []
    for a, b in pairs:
        ordv = (a > b) - (a < b)
        out.append({"a": rat(a), "b": rat(b), "ord": ordv})
    return out


def gen_equal_groups():
    """Groups of raw (num, den) inputs that are the same fraction."""
    groups = [
        [(1, 2), (2, 4), (-1, -2), (-3, -6), (2**61, 2**62), (I64_MAX // 7 * 1, I64_MAX // 7 * 2)],
        [(0, 1), (0, -5), (0, I64_MAX), (0, I64_MIN)],
        [(1, 1), (I64_MAX, I64_MAX), (I64_MIN, I64_MIN), (-7, -7)],
        [(-3, 2), (3, -2), (-6, 4), (6, -4), (-(3 * 2**61), 2**62)],
        [(24000, 1001), (48000, 2002), (-24000, -1001), (24000 * 9214498435000, 1001 * 9214498435000)],
        [(1, 3), (333333333, 999999999), (3**38, 3**39)],
    ]
    out = []
    for g in groups:
        vals = {Fraction(n, d) for n, d in g}
        assert len(vals) == 1, g
        out.append([raw(n, d) for n, d in g])
    return out


# --------------------------------------------------------------------------
# M1-TIME-013: frames <-> time
# --------------------------------------------------------------------------

RATES = [NTSC, Fraction(24), Fraction(25), Fraction(30000, 1001), Fraction(60000, 1001),
         Fraction(48), Fraction(120000, 1001), Fraction(1, 2), Fraction(7, 3),
         Fraction(I64_MAX), Fraction(1, I64_MAX)]
BAD_RATES = [Fraction(0), Fraction(-24), -NTSC, Fraction(-1, I64_MAX), Fraction(-I64_MAX)]


def nearest_half_away(x: Fraction) -> int:
    if x >= 0:
        return math.floor(x + Fraction(1, 2))
    return -math.floor(-x + Fraction(1, 2))


def gen_frames_to_time():
    frames = [0, 1, -1, 2, 1001, -1001, 24000, 86400, 86486, 86487, 2071926, -2071926,
              86400 * 1001, I64_MAX, I64_MIN + 1, I64_MAX // 1001, I64_MAX // 1001 + 1,
              -(I64_MAX // 1001), 1000 * 1001, 2**53 + 1]
    out = []
    for r in RATES:
        for f in frames:
            t = Fraction(f) / r
            case = {"frame": str(f), "rate": rat(r)}
            case["expect"] = {"ok": rat(t)} if fits(t) else {"err": "Overflow"}
            out.append(case)
    for r in BAD_RATES:
        for f in [0, 1, -1, 24, 86400]:
            out.append({"frame": str(f), "rate": rat(r), "expect": {"err": "InvalidRate"}})
    return out


def gen_to_frame():
    rng = random.Random(SEED + 2)
    times = [Fraction(0), Fraction(1), Fraction(-1), Fraction(1, 2), Fraction(-1, 2),
             Fraction(1001, 24000), Fraction(-1001, 24000), Fraction(1001, 48000),
             Fraction(-1001, 48000), Fraction(3 * 1001, 48000), Fraction(-3 * 1001, 48000),
             Fraction(1001, 24000) * Fraction(5, 2), -Fraction(1001, 24000) * Fraction(5, 2),
             Fraction(1001, 24000) * Fraction(12, 5), -Fraction(1001, 24000) * Fraction(12, 5),
             Fraction(1001, 24000) * Fraction(13, 5), -Fraction(1001, 24000) * Fraction(13, 5),
             Fraction(1, 48), Fraction(-1, 48), Fraction(1, 50), Fraction(-1, 50),
             Fraction(3600), Fraction(-3600), Fraction(86400), Fraction(1, 3), Fraction(-1, 3),
             Fraction(1001, 24000000), Fraction(-1001, 24000000),
             Fraction(I64_MAX), Fraction(-I64_MAX), Fraction(I64_MAX, 24), Fraction(I64_MAX, 1001),
             Fraction(I64_MAX, 24000), Fraction(1, I64_MAX), Fraction(-1, I64_MAX),
             Fraction(I64_MAX - 1, I64_MAX)]
    times += random_operands(rng, 25)
    out = []
    for r in RATES:
        for t in times:
            x = t * r
            for mode, val in (("Floor", math.floor(x)), ("Nearest", nearest_half_away(x))):
                case = {"time": rat(t), "rate": rat(r), "rounding": mode,
                        "product": {"num": str(x.numerator), "den": str(x.denominator)}}
                if I64_MIN <= val <= I64_MAX:
                    case["expect"] = {"ok": str(val)}
                else:
                    case["expect"] = {"err": "Overflow"}
                out.append(case)
    for r in BAD_RATES:
        for t in [Fraction(0), Fraction(1), Fraction(-1, 2), Fraction(3600)]:
            for mode in ("Floor", "Nearest"):
                out.append({"time": rat(t), "rate": rat(r), "rounding": mode,
                            "expect": {"err": "InvalidRate"}})
    return out


def gen_round_trip():
    frames = [0, 1, -1, 1000, 1001, 86399, 86400, 86401, 86486, 86487, 86400 * 1001 // 1000,
              86400 * 1001, -86400 * 1001, 2071926, 2071927, -2071926, 24 * 3600 * 24,
              10**12, -(10**12), 2**53 + 1]
    out = []
    for r in RATES[:8]:
        for f in frames:
            t = Fraction(f) / r
            if not fits(t):
                continue
            # truth: floor and nearest of (f / r) * r are both f
            assert math.floor(t * r) == f and nearest_half_away(t * r) == f
            out.append({"frame": str(f), "rate": rat(r), "time": rat(t)})
    return out


# --------------------------------------------------------------------------
# M1-TIME-014 / 015 / 016: curves
# --------------------------------------------------------------------------

def clamp01(x):
    return min(max(x, 0.0), 1.0)


def css_cubic_bezier(x1, y1, x2, y2, u: Fraction):
    """CSS Easing Functions Level 1, cubic-bezier(x1, y1, x2, y2) at input u in
    [0, 1]. x1 and x2 are clamped to [0, 1] (per M1-TIME-015). Returns
    (y, dx/ds, dy/ds) at the solution, all mpf. |dy/ds| much larger than
    |dx/ds| means a (near) vertical tangent of the easing curve, where y is
    ill-conditioned in u."""
    x1 = mpmath.mpf(clamp01(x1))
    x2 = mpmath.mpf(clamp01(x2))
    y1 = mpmath.mpf(y1)
    y2 = mpmath.mpf(y2)
    target = mpmath.mpf(u.numerator) / mpmath.mpf(u.denominator)
    if u == 0:
        return mpmath.mpf(0), mpmath.mpf(1), mpmath.mpf(0)
    if u == 1:
        return mpmath.mpf(1), mpmath.mpf(1), mpmath.mpf(0)

    def bx(s):
        return 3 * (1 - s) ** 2 * s * x1 + 3 * (1 - s) * s ** 2 * x2 + s ** 3

    def by(s):
        return 3 * (1 - s) ** 2 * s * y1 + 3 * (1 - s) * s ** 2 * y2 + s ** 3

    lo, hi = mpmath.mpf(0), mpmath.mpf(1)
    for _ in range(200):  # 2**-200 << 10**-50
        mid = (lo + hi) / 2
        if bx(mid) < target:
            lo = mid
        else:
            hi = mid
    sol = (lo + hi) / 2
    dxds = 3 * (1 - sol) ** 2 * x1 + 6 * (1 - sol) * sol * (x2 - x1) + 3 * sol ** 2 * (1 - x2)
    dyds = 3 * (1 - sol) ** 2 * y1 + 6 * (1 - sol) * sol * (y2 - y1) + 3 * sol ** 2 * (1 - y2)
    return by(sol), dxds, dyds


def linear_steps_exact(a: float, b: float, u: Fraction, exact: Fraction) -> bool:
    """True when the exact linear value is an f64 and every intermediate step of
    the usual f64 forms, a + (b - a) * u and a * (1 - u) + b * u (with u
    converted to f64), is exact too. Only then is bit-exact comparison fair
    without an owner-approved tolerance for linear keys."""
    uf = float(u)
    if Fraction(uf) != u or Fraction(float(exact)) != exact:
        return False

    def ok(x: float, want: Fraction) -> bool:
        return Fraction(x) == want

    A, B, U = Fraction(a), Fraction(b), Fraction(uf)
    d = b - a
    if not ok(d, B - A) or not ok(d * uf, (B - A) * U) or not ok(a + d * uf, exact):
        return False
    one_minus = 1.0 - uf
    if not ok(one_minus, 1 - U) or not ok(a * one_minus, A * (1 - U)) or not ok(b * uf, B * U):
        return False
    return ok(a * one_minus + b * uf, exact)


# A Bezier query where |dy/dx| = |dy/ds| / |dx/ds| exceeds this sits at (or
# next to) a vertical tangent of the easing curve. There y changes like a cube root of
# (u - u0), so an f64 solver cannot reach 1e-9 there; such queries are written
# with "ill_conditioned": true and checked by a separate test (owner question).
ILL_CONDITIONED_SLOPE = 1e6
ILL_CONDITIONED = []


def frac_of_float(x: float) -> Fraction:
    return Fraction(x)


def evaluate_reference(keys, default, t: Fraction):
    """Return (expected_value_string, exact: bool, segment_range_float).

    Linear and hold results are computed exactly; `exact` is True when the exact
    value is representable as an f64 (only those queries are emitted)."""
    if not keys:
        return fl(default), True, 0.0, False
    if t <= keys[0]["t"]:
        return fl(keys[0]["v"]), True, 0.0, False
    if t >= keys[-1]["t"]:
        return fl(keys[-1]["v"]), True, 0.0, False
    for i in range(len(keys) - 1):
        k0, k1 = keys[i], keys[i + 1]
        if k0["t"] <= t < k1["t"]:
            break
    else:
        raise AssertionError("unreachable")
    if t == k0["t"]:
        return fl(k0["v"]), True, 0.0, False
    u = (t - k0["t"]) / (k1["t"] - k0["t"])
    kind = k0["interp"]["kind"]
    if kind == "Hold":
        return fl(k0["v"]), True, 0.0, False
    v0, v1 = frac_of_float(k0["v"]), frac_of_float(k1["v"])
    if kind == "Linear":
        exact = v0 + (v1 - v0) * u
        if not linear_steps_exact(k0["v"], k1["v"], u, exact):
            return None  # some f64 step would round; caller skips the query
        return fl(float(exact)), True, 0.0, False
    if kind == "Bezier":
        ip = k0["interp"]
        y, dxds, dyds = css_cubic_bezier(ip["out_x"], ip["out_y"], ip["in_x"], ip["in_y"], u)
        if abs(dyds) > ILL_CONDITIONED_SLOPE * abs(dxds):
            ILL_CONDITIONED.append(1)
            return mpmath.nstr(
                mpmath.mpf(k0["v"]) + (mpmath.mpf(k1["v"]) - mpmath.mpf(k0["v"])) * y,
                45, strip_zeros=False), False, abs(k1["v"] - k0["v"]), True
        val = mpmath.mpf(k0["v"]) + (mpmath.mpf(k1["v"]) - mpmath.mpf(k0["v"])) * y
        rng_ = abs(k1["v"] - k0["v"])
        assert rng_ > 0, "flat Bezier segments are not emitted (see README questions)"
        return mpmath.nstr(val, 45, strip_zeros=False), False, rng_, False
    raise ValueError(kind)


def lin():
    return {"kind": "Linear"}


def hold():
    return {"kind": "Hold"}


def bez(ox, oy, ix, iy):
    return {"kind": "Bezier", "out_x": float(ox), "out_y": float(oy),
            "in_x": float(ix), "in_y": float(iy)}


def key(t, v, interp):
    return {"t": Fraction(t), "v": float(v), "interp": interp}


def queries_for(keys, extra=()):
    """Key times, points between keys at dyadic fractions, just before/after
    keys, outside the key range, plus extras."""
    qs = set(extra)
    if keys:
        ts = [k["t"] for k in keys]
        span = max(ts[-1] - ts[0], Fraction(1))
        qs |= {ts[0] - span, ts[0] - Fraction(1, 10**9), ts[-1] + Fraction(1, 10**9),
               ts[-1] + span, ts[-1] + 1000}
        for i, t in enumerate(ts):
            qs.add(t)
            if i + 1 < len(ts):
                d = ts[i + 1] - t
                for k in range(1, 16):
                    qs.add(t + d * Fraction(k, 16))
                qs |= {t + d * Fraction(1, 3), t + d * Fraction(2, 3), t + d / 1000,
                       ts[i + 1] - d / 10**6, ts[i + 1] - d / 1024}
    else:
        qs |= {Fraction(0), Fraction(-5, 2), Fraction(1, 3), Fraction(10**9)}
    return sorted(qs)


def curve_case(name, requirement, default, keys, extra_queries=()):
    keys_sorted = sorted(keys, key=lambda k: k["t"])
    assert len({k["t"] for k in keys}) == len(keys)
    queries = []
    for t in queries_for(keys_sorted, extra_queries):
        if not fits(t):
            continue
        res = evaluate_reference(keys_sorted, default, t)
        if res is None:
            continue
        val, exact, rng_, ill = res
        q = {"time": rat(t), "expect": val, "exact": exact}
        if not exact:
            q["range"] = fl(rng_)
            q["ill_conditioned"] = ill
        queries.append(q)
    out_keys = []
    # keys are emitted in a scrambled insertion order so the test also checks sorting
    order = list(range(len(keys)))
    random.Random(SEED + len(name)).shuffle(order)
    for i in order:
        k = keys[i]
        ki = dict(k["interp"])
        for f in ("out_x", "out_y", "in_x", "in_y"):
            if f in ki:
                ki[f] = fl(ki[f])
        out_keys.append({"time": rat(k["t"]), "value": fl(k["v"]), "interp": ki})
    return {"name": name, "requirement": requirement, "default": fl(float(default)),
            "keys": out_keys, "queries": queries}


# Normalized times around the vertical tangent at u = 1/2.
VERTICAL_U = [Fraction(1, 2), Fraction(1, 2) + Fraction(1, 10**12), Fraction(1, 2) - Fraction(1, 10**12),
              Fraction(1, 2) + Fraction(1, 10**9), Fraction(1, 2) - Fraction(1, 10**9),
              Fraction(1, 2) + Fraction(1, 10**6), Fraction(1, 2) - Fraction(1, 10**6),
              Fraction(4999, 10000), Fraction(5001, 10000), Fraction(1, 3), Fraction(2, 3),
              Fraction(1, 7), Fraction(6, 7)]


def gen_curves():
    frame = 1 / NTSC  # one frame at 24000/1001 fps, in seconds
    sub = frame / 1000  # 1/1000 of a frame
    far = Fraction(2_000_000) * frame  # about 23 hours in
    curves = [
        curve_case("no_keys_default", "M1-TIME-014", 3.25, []),
        curve_case("no_keys_negative_default", "M1-TIME-014", -0.1, []),
        curve_case("single_linear_key", "M1-TIME-014", 0.0, [key(Fraction(5, 2), 7.5, lin())]),
        curve_case("single_hold_key_negative_time", "M1-TIME-014", 1.0,
                   [key(Fraction(-7, 3), -0.1, hold())]),
        curve_case("two_linear_keys", "M1-TIME-014", 99.0,
                   [key(0, 0.0, lin()), key(1, 16.0, lin())]),
        curve_case("linear_decreasing_negative_times", "M1-TIME-014", 0.0,
                   [key(-4, 64.0, lin()), key(-2, -64.0, lin())]),
        curve_case("hold_keys", "M1-TIME-014", 5.0,
                   [key(Fraction(1, 3), 0.1, hold()), key(Fraction(2, 3), 0.7, hold()),
                    key(Fraction(5, 3), -2.5, hold())]),
        curve_case("mixed_linear_hold", "M1-TIME-014", 0.0,
                   [key(-1, 8.0, lin()), key(0, 0.0, hold()), key(Fraction(1, 2), 0.25, lin()),
                    key(Fraction(3, 2), 2.0, hold()), key(4, -1.0, lin())]),
        curve_case("linear_ntsc_frames", "M1-TIME-014", 0.0,
                   [key(0, 0.0, lin()), key(16 * frame, 256.0, lin()),
                    key(48 * frame, -256.0, hold()), key(64 * frame, 1.0, lin())]),
        # M1-TIME-015
        curve_case("bezier_ease", "M1-TIME-015", 0.0,
                   [key(0, 0.0, bez(0.25, 0.1, 0.25, 1.0)), key(1, 1.0, lin())]),
        curve_case("bezier_ease_in_out_scaled", "M1-TIME-015", 0.0,
                   [key(Fraction(-3, 2), 10.0, bez(0.42, 0.0, 0.58, 1.0)),
                    key(Fraction(7, 3), -6.0, hold())]),
        curve_case("bezier_identity_handles", "M1-TIME-015", 0.0,
                   [key(0, 2.0, bez(0.0, 0.0, 1.0, 1.0)), key(3, 5.0, lin())]),
        curve_case("bezier_overshoot", "M1-TIME-015", 0.0,
                   [key(0, 100.0, bez(0.68, -0.55, 0.265, 1.55)), key(2, 200.0, lin())]),
        curve_case("bezier_clamped_x_handles", "M1-TIME-015", 0.0,
                   [key(0, 0.0, bez(-0.5, 0.2, 1.5, 0.9)), key(1, 1.0, lin())]),
        curve_case("bezier_clamped_equivalent", "M1-TIME-015", 0.0,
                   [key(0, 0.0, bez(0.0, 0.2, 1.0, 0.9)), key(1, 1.0, lin())]),
        curve_case("bezier_clamped_crossed", "M1-TIME-015", 0.0,
                   [key(0, -1.0, bez(2.0, 1.0, -1.0, 0.0)), key(Fraction(1, 7), 3.0, lin())]),
        curve_case("bezier_clamped_far_out", "M1-TIME-015", 0.0,
                   [key(0, 0.0, bez(-1e300, 0.3, 1e300, 0.7)), key(1, 1.0, lin())]),
        curve_case("bezier_steep_middle", "M1-TIME-015", 0.0,
                   [key(0, 0.0, bez(1.0, 0.0, 0.0, 1.0)), key(1, 1.0, lin())]),
        # Vertical tangents (owner decision 2026-12-13: 1e-9 applies here too).
        # With x1 = 1 and x2 = 0 (after clamping), dx/ds = 3(1 - 2s)^2 vanishes at
        # s = 1/2, where x = 1/2; the 0.9999999 / 1e-7 handles come within 2e-7.
        curve_case("bezier_vertical_tangent_1_03_0_07", "M1-TIME-015", 0.0,
                   [key(0, 0.0, bez(1.0, 0.3, 0.0, 0.7)), key(1, 1.0, lin())],
                   extra_queries=VERTICAL_U),
        curve_case("bezier_vertical_tangent_clamped_ntsc", "M1-TIME-015", 0.0,
                   [key(0, -3.0, bez(1.5, 0.1, -0.25, 0.95)), key(7 * frame, 11.0, lin())],
                   extra_queries=[u * 7 * frame for u in VERTICAL_U]),
        curve_case("bezier_near_vertical_tangent", "M1-TIME-015", 0.0,
                   [key(Fraction(-1, 3), 2.0, bez(0.9999999, 0.2, 1e-7, 0.8)),
                    key(Fraction(2, 3), -5.0, lin())],
                   extra_queries=[u - Fraction(1, 3) for u in VERTICAL_U]),
        curve_case("bezier_flat_middle", "M1-TIME-015", 0.0,
                   [key(0, 0.0, bez(0.0, 1.0, 1.0, 0.0)), key(1, 1.0, lin())]),
        curve_case("bezier_chain_mixed", "M1-TIME-015", 0.0,
                   [key(0, 0.0, bez(0.1, 0.6, 0.7, 0.2)), key(frame * 24, 50.0, lin()),
                    key(frame * 48, 25.0, bez(0.9, -0.3, 0.2, 1.3)),
                    key(frame * 72, -25.0, hold()), key(frame * 96, 5.0, lin())]),
        # M1-TIME-016: sub-frame and far-out times
        curve_case("subframe_linear_ntsc", "M1-TIME-016", 0.0,
                   [key(0, 0.0, lin()), key(1024 * sub, 1024.0, lin())],
                   extra_queries=[sub * k for k in (1, 2, 3, 500, 1000, 1023)]),
        curve_case("subframe_linear_far_out", "M1-TIME-016", 0.0,
                   [key(far, -512.0, lin()), key(far + 1024 * sub, 512.0, hold())],
                   extra_queries=[far + sub * k for k in (1, 2, 3, 511, 512, 513, 1023)]),
        curve_case("subframe_hold_far_out", "M1-TIME-016", 0.0,
                   [key(far, 1.5, hold()), key(far + sub, 2.5, hold())],
                   extra_queries=[far + sub / 2, far + sub - sub / 10**6]),
        curve_case("subframe_bezier_ntsc", "M1-TIME-016", 0.0,
                   [key(0, 0.0, bez(0.25, 0.1, 0.25, 1.0)), key(frame, 1.0, lin())],
                   extra_queries=[sub * k for k in (1, 7, 333, 999)]),
        curve_case("subframe_bezier_far_out", "M1-TIME-016", 0.0,
                   [key(far, 10.0, bez(0.42, 0.0, 0.58, 1.0)), key(far + frame, 20.0, lin())],
                   extra_queries=[far + sub * k for k in (1, 7, 333, 999)]),
    ]
    return curves


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    vectors = {
        "generator": "gen_m1_time.py",
        "seed": SEED,
        "mpmath_dps": mpmath.mp.dps,
        "new": gen_new(),
        "display": gen_display(),
        "arith": gen_arith(),
        "compare": gen_compare(),
        "equal_groups": gen_equal_groups(),
        "frames_to_time": gen_frames_to_time(),
        "to_frame": gen_to_frame(),
        "round_trip": gen_round_trip(),
        "curves": gen_curves(),
    }
    path = os.path.join(here, "m1_time_vectors.json")
    with open(path, "w", encoding="utf-8") as f:
        json.dump(vectors, f, indent=0, sort_keys=True, separators=(",", ":"))
        f.write("\n")
    counts = {k: len(v) for k, v in vectors.items() if isinstance(v, list)}
    print(path, counts, "ill-conditioned Bezier queries:", len(ILL_CONDITIONED))


if __name__ == "__main__":
    main()
