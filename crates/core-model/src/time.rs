//! Exact rational time. The engine never stores time as floating-point seconds.

use std::cmp::Ordering;
use std::fmt;

/// Why a time operation could not produce an exact result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeError {
    /// A fraction was built with a zero denominator.
    ZeroDenominator,
    /// The exact result does not fit in `i64` numerator and denominator.
    Overflow,
    /// Division by a zero value.
    DivideByZero,
    /// A frame rate that is zero or negative.
    InvalidRate,
}

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TimeError::ZeroDenominator => "zero denominator",
            TimeError::Overflow => "result does not fit in 64-bit numerator and denominator",
            TimeError::DivideByZero => "division by zero",
            TimeError::InvalidRate => "frame rate must be positive",
        })
    }
}

impl std::error::Error for TimeError {}

/// How [`Rational::to_frame`] maps a time between frames to a frame number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rounding {
    /// The frame that starts at or before the time.
    Floor,
    /// The nearest frame; halves round away from zero.
    Nearest,
}

/// An exact fraction, always in lowest terms with a positive denominator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rational {
    num: i64,
    den: i64,
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Rational {
    /// Zero.
    pub const ZERO: Rational = Rational { num: 0, den: 1 };

    /// `num / den`, reduced. Fails on a zero denominator, or if the reduced value does not fit.
    pub fn new(num: i64, den: i64) -> Result<Rational, TimeError> {
        if den == 0 {
            return Err(TimeError::ZeroDenominator);
        }
        Self::from_i128(num as i128, den as i128)
    }

    /// A whole number.
    pub const fn from_int(value: i64) -> Rational {
        Rational { num: value, den: 1 }
    }

    /// The numerator, in lowest terms; carries the sign.
    pub const fn num(self) -> i64 {
        self.num
    }

    /// The denominator, in lowest terms; always positive.
    pub const fn den(self) -> i64 {
        self.den
    }

    /// Reduce an `i128` fraction (`den != 0`) and fit it into `i64`.
    fn from_i128(num: i128, den: i128) -> Result<Rational, TimeError> {
        debug_assert!(den != 0);
        let g = gcd(num.unsigned_abs(), den.unsigned_abs()) as i128;
        // g >= 1 because den != 0. Dividing first keeps the sign flip below in range.
        let (mut n, mut d) = (num / g, den / g);
        if d < 0 {
            n = n.checked_neg().ok_or(TimeError::Overflow)?;
            d = d.checked_neg().ok_or(TimeError::Overflow)?;
        }
        Ok(Rational {
            num: i64::try_from(n).map_err(|_| TimeError::Overflow)?,
            den: i64::try_from(d).map_err(|_| TimeError::Overflow)?,
        })
    }

    fn parts(self) -> (i128, i128) {
        (self.num as i128, self.den as i128)
    }

    /// Exact sum, or `Overflow`.
    pub fn checked_add(self, rhs: Rational) -> Result<Rational, TimeError> {
        let ((a, b), (c, d)) = (self.parts(), rhs.parts());
        // |a·d|, |c·b| < 2^126, so the sum fits in i128.
        Self::from_i128(a * d + c * b, b * d)
    }

    /// Exact difference, or `Overflow`.
    pub fn checked_sub(self, rhs: Rational) -> Result<Rational, TimeError> {
        let ((a, b), (c, d)) = (self.parts(), rhs.parts());
        Self::from_i128(a * d - c * b, b * d)
    }

    /// Exact product, or `Overflow`.
    pub fn checked_mul(self, rhs: Rational) -> Result<Rational, TimeError> {
        let ((a, b), (c, d)) = (self.parts(), rhs.parts());
        Self::from_i128(a * c, b * d)
    }

    /// Exact quotient, `DivideByZero`, or `Overflow`.
    pub fn checked_div(self, rhs: Rational) -> Result<Rational, TimeError> {
        if rhs.num == 0 {
            return Err(TimeError::DivideByZero);
        }
        let ((a, b), (c, d)) = (self.parts(), rhs.parts());
        Self::from_i128(a * d, b * c)
    }

    /// The start time of `frame` at `rate` frames per second: exactly `frame / rate`.
    pub fn frames_to_time(frame: i64, rate: Rational) -> Result<Rational, TimeError> {
        if rate.num <= 0 {
            return Err(TimeError::InvalidRate);
        }
        Rational::from_int(frame).checked_div(rate)
    }

    /// The frame number at this time for `rate` frames per second.
    pub fn to_frame(self, rate: Rational, rounding: Rounding) -> Result<i64, TimeError> {
        if rate.num <= 0 {
            return Err(TimeError::InvalidRate);
        }
        // frames = n / d exactly, with d > 0.
        let n = (self.num as i128) * (rate.num as i128);
        let d = (self.den as i128) * (rate.den as i128);
        let frame = match rounding {
            Rounding::Floor => n.div_euclid(d),
            Rounding::Nearest => {
                // round(|n|/d) = floor((2|n| + d) / 2d), then restore the sign.
                let two_d = d.checked_mul(2).ok_or(TimeError::Overflow)?;
                let mag = n
                    .unsigned_abs()
                    .checked_mul(2)
                    .and_then(|m| m.checked_add(d as u128))
                    .ok_or(TimeError::Overflow)?
                    / two_d as u128;
                let mag = i128::try_from(mag).map_err(|_| TimeError::Overflow)?;
                if n < 0 { -mag } else { mag }
            }
        };
        i64::try_from(frame).map_err(|_| TimeError::Overflow)
    }

    /// Approximate value, for display and for interpolation weights only.
    pub fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

impl Ord for Rational {
    fn cmp(&self, other: &Self) -> Ordering {
        let ((a, b), (c, d)) = (self.parts(), other.parts());
        (a * d).cmp(&(c * b))
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: i64, d: i64) -> Rational {
        Rational::new(n, d).unwrap()
    }

    #[test]
    fn reduces_and_normalizes_sign() {
        assert_eq!((r(2, -4).num(), r(2, -4).den()), (-1, 2));
        assert_eq!(Rational::new(1, 0), Err(TimeError::ZeroDenominator));
        assert_eq!(Rational::new(i64::MIN, -1), Err(TimeError::Overflow));
        assert_eq!(r(i64::MIN, i64::MIN), Rational::from_int(1));
    }

    #[test]
    fn nearest_rounds_half_away_from_zero() {
        let rate = Rational::from_int(1);
        assert_eq!(r(5, 2).to_frame(rate, Rounding::Nearest), Ok(3));
        assert_eq!(r(-5, 2).to_frame(rate, Rounding::Nearest), Ok(-3));
        assert_eq!(r(-5, 2).to_frame(rate, Rounding::Floor), Ok(-3));
        assert_eq!(r(-1, 3).to_frame(rate, Rounding::Nearest), Ok(0));
    }
}
