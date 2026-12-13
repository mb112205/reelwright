//! CIEDE2000 and the decoding used to turn transform outputs into CIELAB.
//!
//! ΔE2000 follows Sharma, Wu & Dalal (2005), "The CIEDE2000 Color-Difference
//! Formula: Implementation Notes...". `self_check` verifies it against pairs
//! from that paper's published test data before any measurement is trusted.

use crate::Encoding;

type V3 = [f64; 3];

/// RGB -> XYZ matrix from chromaticities (rows: X, Y, Z).
fn rgb_to_xyz(r: (f64, f64), g: (f64, f64), b: (f64, f64), w: (f64, f64)) -> [V3; 3] {
    let xyz = |(x, y): (f64, f64)| [x / y, 1.0, (1.0 - x - y) / y];
    let (pr, pg, pb, pw) = (xyz(r), xyz(g), xyz(b), xyz(w));
    let m = [
        [pr[0], pg[0], pb[0]],
        [pr[1], pg[1], pb[1]],
        [pr[2], pg[2], pb[2]],
    ];
    let s = solve3(m, pw);
    std::array::from_fn(|i| std::array::from_fn(|j| m[i][j] * s[j]))
}

fn solve3(m: [V3; 3], v: V3) -> V3 {
    let det = |m: [V3; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(m);
    std::array::from_fn(|c| {
        let mut mc = m;
        for r in 0..3 {
            mc[r][c] = v[r];
        }
        det(mc) / d
    })
}

fn mul(m: &[V3; 3], v: V3) -> V3 {
    std::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

const D65: (f64, f64) = (0.3127, 0.3290);
const ACES_WHITE: (f64, f64) = (0.32168, 0.33767);

fn acescct_to_linear(v: f64) -> f64 {
    if v <= 0.155_251_141_552_511 {
        (v - 0.072_905_534_195_835_5) / 10.540_237_741_654_5
    } else {
        (2f64).powf(v * 17.52 - 9.72)
    }
}

fn pq_to_nits(e: f64) -> f64 {
    let (m1, m2) = (2610.0 / 16384.0, 2523.0 / 4096.0 * 128.0);
    let (c1, c2, c3) = (
        3424.0 / 4096.0,
        2413.0 / 4096.0 * 32.0,
        2392.0 / 4096.0 * 32.0,
    );
    let p = e.max(0.0).powf(1.0 / m2);
    10000.0 * ((p - c1).max(0.0) / (c2 - c3 * p)).powf(1.0 / m1)
}

/// Decode an output triple to CIELAB, relative to the encoding's own white
/// (RGB 1,1,1 -> L 100; for PQ, 100 nits -> L 100).
pub fn to_lab(rgb: V3, enc: Encoding) -> V3 {
    let (m, lin) = match enc {
        Encoding::LinearAp1 => (
            rgb_to_xyz((0.713, 0.293), (0.165, 0.830), (0.128, 0.044), ACES_WHITE),
            rgb,
        ),
        Encoding::AcesCct => (
            rgb_to_xyz((0.713, 0.293), (0.165, 0.830), (0.128, 0.044), ACES_WHITE),
            rgb.map(acescct_to_linear),
        ),
        Encoding::Bt1886Rec709 => (
            rgb_to_xyz((0.64, 0.33), (0.30, 0.60), (0.15, 0.06), D65),
            rgb.map(|v| v.signum() * v.abs().powf(2.4)),
        ),
        Encoding::PqRec2020 => (
            rgb_to_xyz((0.708, 0.292), (0.170, 0.797), (0.131, 0.046), D65),
            rgb.map(|v| pq_to_nits(v) / 100.0),
        ),
    };
    let white = mul(&m, [1.0, 1.0, 1.0]);
    let xyz = mul(&m, lin);
    let f = |t: f64| {
        let d: f64 = 6.0 / 29.0;
        if t > d * d * d {
            t.cbrt()
        } else {
            t / (3.0 * d * d) + 4.0 / 29.0
        }
    };
    let (fx, fy, fz) = (
        f(xyz[0] / white[0]),
        f(xyz[1] / white[1]),
        f(xyz[2] / white[2]),
    );
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

pub fn de2000(lab1: V3, lab2: V3) -> f64 {
    use std::f64::consts::PI;
    let deg = |r: f64| r * 180.0 / PI;
    let rad = |d: f64| d * PI / 180.0;
    let [l1, a1, b1] = lab1;
    let [l2, a2, b2] = lab2;
    let c1 = a1.hypot(b1);
    let c2 = a2.hypot(b2);
    let cbar = (c1 + c2) / 2.0;
    let g = 0.5 * (1.0 - (cbar.powi(7) / (cbar.powi(7) + 25f64.powi(7))).sqrt());
    let a1p = (1.0 + g) * a1;
    let a2p = (1.0 + g) * a2;
    let c1p = a1p.hypot(b1);
    let c2p = a2p.hypot(b2);
    let hp = |b: f64, a: f64| {
        if a == 0.0 && b == 0.0 {
            0.0
        } else {
            let h = deg(b.atan2(a));
            if h < 0.0 { h + 360.0 } else { h }
        }
    };
    let h1p = hp(b1, a1p);
    let h2p = hp(b2, a2p);
    let dlp = l2 - l1;
    let dcp = c2p - c1p;
    let dhp = if c1p * c2p == 0.0 {
        0.0
    } else if (h2p - h1p).abs() <= 180.0 {
        h2p - h1p
    } else if h2p - h1p > 180.0 {
        h2p - h1p - 360.0
    } else {
        h2p - h1p + 360.0
    };
    let d_hp = 2.0 * (c1p * c2p).sqrt() * rad(dhp / 2.0).sin();
    let lbarp = (l1 + l2) / 2.0;
    let cbarp = (c1p + c2p) / 2.0;
    let hbarp = if c1p * c2p == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        (h1p + h2p) / 2.0
    } else if h1p + h2p < 360.0 {
        (h1p + h2p + 360.0) / 2.0
    } else {
        (h1p + h2p - 360.0) / 2.0
    };
    let t = 1.0 - 0.17 * rad(hbarp - 30.0).cos()
        + 0.24 * rad(2.0 * hbarp).cos()
        + 0.32 * rad(3.0 * hbarp + 6.0).cos()
        - 0.20 * rad(4.0 * hbarp - 63.0).cos();
    let dtheta = 30.0 * (-((hbarp - 275.0) / 25.0).powi(2)).exp();
    let rc = 2.0 * (cbarp.powi(7) / (cbarp.powi(7) + 25f64.powi(7))).sqrt();
    let sl = 1.0 + 0.015 * (lbarp - 50.0).powi(2) / (20.0 + (lbarp - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * cbarp;
    let sh = 1.0 + 0.015 * cbarp * t;
    let rt = -rad(2.0 * dtheta).sin() * rc;
    ((dlp / sl).powi(2) + (dcp / sc).powi(2) + (d_hp / sh).powi(2) + rt * (dcp / sc) * (d_hp / sh))
        .sqrt()
}

/// Pairs from Sharma, Wu & Dalal (2005), Table 1 (independent truth source).
const SHARMA: &[(V3, V3, f64)] = &[
    ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
    ([50.0, 3.1571, -77.2803], [50.0, 0.0, -82.7485], 2.8615),
    ([50.0, 2.8361, -74.0200], [50.0, 0.0, -82.7485], 3.4412),
    ([50.0, -1.3802, -84.2814], [50.0, 0.0, -82.7485], 1.0000),
    ([50.0, -1.1848, -84.8006], [50.0, 0.0, -82.7485], 1.0000),
    ([50.0, -0.9009, -85.5211], [50.0, 0.0, -82.7485], 1.0000),
    ([50.0, 0.0, 0.0], [50.0, -1.0, 2.0], 2.3669),
    ([50.0, -1.0, 2.0], [50.0, 0.0, 0.0], 2.3669),
    ([50.0, 2.4900, -0.0010], [50.0, -2.4900, 0.0009], 7.1792),
    ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
    ([50.0, 2.5, 0.0], [61.0, -5.0, 29.0], 22.8977),
    ([50.0, 2.5, 0.0], [56.0, -27.0, -3.0], 31.9030),
    ([50.0, 2.5, 0.0], [58.0, 24.0, 15.0], 19.4535),
    (
        [60.2574, -34.0099, 36.2677],
        [60.4626, -34.1751, 39.4387],
        1.2644,
    ),
    (
        [63.0109, -31.0961, -5.8663],
        [62.8187, -29.7946, -4.0864],
        1.2630,
    ),
    (
        [2.0776, 0.0795, -1.1350],
        [0.9033, -0.0636, -0.5514],
        0.9082,
    ),
];

pub fn self_check() {
    let mut worst: f64 = 0.0;
    for (i, (a, b, want)) in SHARMA.iter().enumerate() {
        let got = de2000(*a, *b);
        let err = (got - want).abs();
        assert!(
            err < 1e-4,
            "ΔE2000 self-check pair {i}: got {got:.5}, want {want}"
        );
        worst = worst.max(err);
    }
    // Sanity: white decodes to L=100, a=b=0 for every encoding.
    for (rgb, enc) in [
        ([1.0, 1.0, 1.0], Encoding::LinearAp1),
        ([1.0, 1.0, 1.0], Encoding::Bt1886Rec709),
        ([0.508_078_421_517_399_5; 3], Encoding::PqRec2020),
    ] {
        let lab = to_lab(rgb, enc);
        assert!(
            (lab[0] - 100.0).abs() < 1e-3 && lab[1].abs() < 1e-6 && lab[2].abs() < 1e-6,
            "white check failed for {enc:?}: {lab:?}"
        );
    }
    println!(
        "ΔE2000 self-check: {} Sharma (2005) pairs, worst error {worst:.1e}",
        SHARMA.len()
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn sharma_pairs() {
        super::self_check();
    }
}
