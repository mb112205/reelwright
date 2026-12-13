//! Keyframe curves: a parameter's value over time, evaluated at any rational time.

use crate::time::Rational;

/// How a curve moves from a keyframe to the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Interpolation {
    /// Straight line in time.
    Linear,
    /// Keep this key's value until the next key.
    Hold,
    /// CSS `cubic-bezier(out_x, out_y, in_x, in_y)` over the segment, in normalized time and value.
    /// `out_x` and `in_x` are clamped to [0, 1].
    Bezier {
        out_x: f64,
        out_y: f64,
        in_x: f64,
        in_y: f64,
    },
}

/// A value at a time, and how to leave it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keyframe {
    pub time: Rational,
    pub value: f64,
    pub interpolation: Interpolation,
}

/// A parameter's keyframes, kept sorted by time with at most one key per time.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    default: f64,
    keys: Vec<Keyframe>,
}

impl Curve {
    /// A curve with no keys, whose value is `default`.
    pub fn new(default: f64) -> Curve {
        Curve {
            default,
            keys: Vec::new(),
        }
    }

    /// The value when the curve has no keys.
    pub fn default_value(&self) -> f64 {
        self.default
    }

    /// Add a key, replacing any key at the same time.
    pub fn set(&mut self, key: Keyframe) {
        match self.keys.binary_search_by(|k| k.time.cmp(&key.time)) {
            Ok(i) => self.keys[i] = key,
            Err(i) => self.keys.insert(i, key),
        }
    }

    /// Remove and return the key at `time`, if there is one.
    pub fn remove(&mut self, time: Rational) -> Option<Keyframe> {
        let i = self.keys.binary_search_by(|k| k.time.cmp(&time)).ok()?;
        Some(self.keys.remove(i))
    }

    /// The keys, sorted by time.
    pub fn keys(&self) -> &[Keyframe] {
        &self.keys
    }

    /// The value at `time`.
    pub fn evaluate(&self, time: Rational) -> f64 {
        let (Some(first), Some(last)) = (self.keys.first(), self.keys.last()) else {
            return self.default;
        };
        if time <= first.time {
            return first.value;
        }
        if time >= last.time {
            return last.value;
        }
        // The segment [k0, k1) that contains `time`; first.time < time < last.time.
        let i = match self.keys.binary_search_by(|k| k.time.cmp(&time)) {
            Ok(i) => return self.keys[i].value,
            Err(i) => i - 1,
        };
        let (k0, k1) = (&self.keys[i], &self.keys[i + 1]);
        let u = Fraction::between(k0.time, time, k1.time);
        let (v0, v1) = (k0.value, k1.value);
        match k0.interpolation {
            Interpolation::Hold => v0,
            Interpolation::Linear => v0 + u.scale(v1 - v0),
            Interpolation::Bezier {
                out_x,
                out_y,
                in_x,
                in_y,
            } => {
                let y = cubic_bezier(
                    out_x.clamp(0.0, 1.0),
                    out_y,
                    in_x.clamp(0.0, 1.0),
                    in_y,
                    u.to_dd(),
                );
                v0 + (v1 - v0) * y
            }
        }
    }
}

/// The position of a time within a segment, (t - t0) / (t1 - t0), kept exact where it fits.
#[derive(Debug, Clone, Copy)]
enum Fraction {
    /// `num / den` in lowest terms, `0 < num < den`.
    Exact { num: i128, den: i128 },
    /// The exact fraction does not fit in `i128`; a close approximation.
    Approx(f64),
}

impl Fraction {
    /// For `t0 < t < t1`.
    fn between(t0: Rational, t: Rational, t1: Rational) -> Fraction {
        // Differences as exact i128 fractions: |n| < 2^127, d < 2^126.
        let diff = |a: Rational, b: Rational| {
            let n = (a.num() as i128) * (b.den() as i128) - (b.num() as i128) * (a.den() as i128);
            (n, (a.den() as i128) * (b.den() as i128))
        };
        let ((n1, d1), (n2, d2)) = (diff(t, t0), diff(t1, t0));
        let reduce = |n: i128, d: i128| {
            let g = gcd(n.unsigned_abs(), d.unsigned_abs()) as i128;
            (n / g, d / g)
        };
        let ((n1, d1), (n2, d2)) = (reduce(n1, d1), reduce(n2, d2));
        // (n1/d1) / (n2/d2) = (n1·d2) / (d1·n2); cancel across before multiplying.
        let (a, c) = reduce(n1, n2);
        let (b, e) = reduce(d2, d1);
        match (a.checked_mul(b), c.checked_mul(e)) {
            (Some(num), Some(den)) => Fraction::Exact { num, den },
            _ => Fraction::Approx(
                ((n1 as f64 / d1 as f64) / (n2 as f64 / d2 as f64)).clamp(0.0, 1.0),
            ),
        }
    }

    /// The fraction to about 32 significant digits.
    fn to_dd(self) -> Dd {
        match self {
            Fraction::Exact { num, den } => Dd::from_i128(num).div(Dd::from_i128(den)),
            Fraction::Approx(u) => Dd::from_f64(u),
        }
    }

    fn to_f64(self) -> f64 {
        match self {
            Fraction::Exact { num, den } => num as f64 / den as f64,
            Fraction::Approx(u) => u,
        }
    }

    /// `x · u`, multiplying before dividing so that exact results stay exact.
    fn scale(self, x: f64) -> f64 {
        const EXACT: i128 = 1 << 53;
        match self {
            Fraction::Exact { num, den } if num < EXACT && den < EXACT => {
                x * num as f64 / den as f64
            }
            _ => x * self.to_f64(),
        }
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// CSS cubic-bezier easing: the y at which the curve's x equals `u` (x1, x2 in [0, 1]).
///
/// Solved in double-double arithmetic: where x(s) has a vertical tangent, s moves like the cube
/// root of x, so f64 alone leaves an error near 1e-6; about 32 digits bring it below 1e-10.
fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, u: Dd) -> f64 {
    // Bernstein form 3(1-s)²s·p1 + 3(1-s)s²·p2 + s³ as a polynomial ((a·s + b)·s + c)·s.
    let poly = |p1: f64, p2: f64| {
        let c = Dd::from_f64(p1).mul_f64(3.0);
        let b = Dd::from_f64(p2).sub(Dd::from_f64(p1)).mul_f64(3.0).sub(c);
        let a = Dd::from_f64(1.0).sub(c).sub(b);
        (a, b, c)
    };
    let eval = |(a, b, c): (Dd, Dd, Dd), s: Dd| a.mul(s).add(b).mul(s).add(c).mul(s);
    let (px, py) = (poly(x1, x2), poly(y1, y2));
    // x(s) is non-decreasing on [0, 1]: bisect until the interval stops shrinking.
    let (mut lo, mut hi) = (Dd::from_f64(0.0), Dd::from_f64(1.0));
    for _ in 0..110 {
        let mid = lo.add(hi).mul_f64(0.5);
        if eval(px, mid).sub(u).is_negative() {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    eval(py, lo.add(hi).mul_f64(0.5)).to_f64()
}

/// A double-double number: an unevaluated sum `hi + lo` with |lo| ≤ ulp(hi)/2.
#[derive(Debug, Clone, Copy)]
struct Dd {
    hi: f64,
    lo: f64,
}

impl Dd {
    fn from_f64(x: f64) -> Dd {
        Dd { hi: x, lo: 0.0 }
    }

    /// Exact for |x| < 2^106, rounded beyond.
    fn from_i128(x: i128) -> Dd {
        let hi = x as f64;
        // hi is within 2^-53 relative of x, so x - hi fits in i128 when hi does not saturate.
        let lo = if hi.abs() < 1.7e38 {
            (x - hi as i128) as f64
        } else {
            0.0
        };
        Dd::quick_two_sum(hi, lo)
    }

    fn to_f64(self) -> f64 {
        self.hi + self.lo
    }

    fn is_negative(self) -> bool {
        self.hi < 0.0 || (self.hi == 0.0 && self.lo < 0.0)
    }

    fn quick_two_sum(a: f64, b: f64) -> Dd {
        let s = a + b;
        Dd {
            hi: s,
            lo: b - (s - a),
        }
    }

    fn two_sum(a: f64, b: f64) -> Dd {
        let s = a + b;
        let v = s - a;
        Dd {
            hi: s,
            lo: (a - (s - v)) + (b - v),
        }
    }

    fn two_prod(a: f64, b: f64) -> Dd {
        let p = a * b;
        Dd {
            hi: p,
            lo: a.mul_add(b, -p),
        }
    }

    fn add(self, o: Dd) -> Dd {
        let s = Dd::two_sum(self.hi, o.hi);
        let t = Dd::two_sum(self.lo, o.lo);
        let s = Dd::quick_two_sum(s.hi, s.lo + t.hi);
        Dd::quick_two_sum(s.hi, s.lo + t.lo)
    }

    fn neg(self) -> Dd {
        Dd {
            hi: -self.hi,
            lo: -self.lo,
        }
    }

    fn sub(self, o: Dd) -> Dd {
        self.add(o.neg())
    }

    fn mul(self, o: Dd) -> Dd {
        let p = Dd::two_prod(self.hi, o.hi);
        Dd::quick_two_sum(p.hi, p.lo + (self.hi * o.lo + self.lo * o.hi))
    }

    fn mul_f64(self, x: f64) -> Dd {
        self.mul(Dd::from_f64(x))
    }

    fn div(self, o: Dd) -> Dd {
        // Two Newton-style correction steps on the f64 quotient.
        let q1 = self.hi / o.hi;
        let r = self.sub(o.mul_f64(q1));
        let q2 = r.hi / o.hi;
        let r = r.sub(o.mul_f64(q2));
        let q3 = r.hi / o.hi;
        Dd::quick_two_sum(q1, q2).add(Dd::from_f64(q3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(t: i64, v: f64, interpolation: Interpolation) -> Keyframe {
        Keyframe {
            time: Rational::from_int(t),
            value: v,
            interpolation,
        }
    }

    #[test]
    fn linear_hold_and_ends() {
        let mut c = Curve::new(7.0);
        assert_eq!(c.evaluate(Rational::ZERO), 7.0);
        c.set(key(0, 0.0, Interpolation::Linear));
        c.set(key(2, 10.0, Interpolation::Hold));
        c.set(key(4, 20.0, Interpolation::Linear));
        assert_eq!(c.evaluate(Rational::from_int(-1)), 0.0);
        assert_eq!(c.evaluate(Rational::new(1, 2).unwrap()), 2.5);
        assert_eq!(c.evaluate(Rational::from_int(3)), 10.0);
        assert_eq!(c.evaluate(Rational::from_int(4)), 20.0);
        assert_eq!(c.evaluate(Rational::from_int(9)), 20.0);
    }

    #[test]
    fn bezier_linear_handles_match_linear() {
        // cubic-bezier(1/3, 1/3, 2/3, 2/3) is the identity.
        let e = cubic_bezier(
            1.0 / 3.0,
            1.0 / 3.0,
            2.0 / 3.0,
            2.0 / 3.0,
            Dd::from_f64(0.3),
        );
        assert!((e - 0.3).abs() < 1e-12, "{e}");
    }
}
