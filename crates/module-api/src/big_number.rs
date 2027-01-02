//! Signed approximate decimal quantities using groups of three decimal digits.
use std::{
    cmp::Ordering,
    fmt,
    ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign},
};

use serde_json::{Value, json};

/// A finite mantissa multiplied by 1000 raised to a signed exponent.
///
/// Values are approximate. Operations can round away terms smaller than the
/// available mantissa precision. Use checked methods for untrusted arithmetic.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BigNumber {
    mantissa: f64,
    exponent: i32,
}

impl BigNumber {
    pub const ZERO: Self = Self {
        mantissa: 0.,
        exponent: 0,
    };
    pub const ONE: Self = Self {
        mantissa: 1.,
        exponent: 0,
    };

    pub fn new(mantissa: f64, exponent: i32) -> Option<Self> {
        Self::normalize(mantissa, i64::from(exponent))
    }

    fn normalize(mut mantissa: f64, mut exponent: i64) -> Option<Self> {
        if !mantissa.is_finite() {
            return None;
        }
        if mantissa == 0. {
            return Some(Self::ZERO);
        }
        while mantissa.abs() >= 1000. {
            mantissa /= 1000.;
            exponent += 1;
        }
        while mantissa.abs() < 1. {
            mantissa *= 1000.;
            exponent -= 1;
        }
        Some(Self {
            mantissa,
            exponent: i32::try_from(exponent).ok()?,
        })
    }

    pub fn mantissa(self) -> f64 {
        self.mantissa
    }
    pub fn exponent(self) -> i32 {
        self.exponent
    }
    pub fn to_json(self) -> Value {
        json!([self.mantissa, self.exponent])
    }
    pub fn from_json(value: &Value) -> Option<Self> {
        let values = value.as_array()?;
        let [mantissa, exponent] = values.as_slice() else {
            return None;
        };
        Self::new(mantissa.as_f64()?, i32::try_from(exponent.as_i64()?).ok()?)
    }
    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        if self == Self::ZERO {
            return Some(rhs);
        }
        if rhs == Self::ZERO {
            return Some(self);
        }
        let (large, small) = if self.exponent >= rhs.exponent {
            (self, rhs)
        } else {
            (rhs, self)
        };
        let gap = i64::from(large.exponent) - i64::from(small.exponent);
        if gap > 6 {
            return Some(large);
        }
        Self::new(
            large.mantissa + small.mantissa * 1000f64.powi(-(gap as i32)),
            large.exponent,
        )
    }
    pub fn checked_sub(self, rhs: Self) -> Option<Self> {
        self.checked_add(-rhs)
    }
    pub fn checked_mul(self, rhs: Self) -> Option<Self> {
        if self == Self::ZERO || rhs == Self::ZERO {
            return Some(Self::ZERO);
        }
        Self::normalize(
            self.mantissa * rhs.mantissa,
            i64::from(self.exponent) + i64::from(rhs.exponent),
        )
    }
    pub fn checked_div(self, rhs: Self) -> Option<Self> {
        if rhs == Self::ZERO {
            return None;
        }
        if self == Self::ZERO {
            return Some(Self::ZERO);
        }
        Self::normalize(
            self.mantissa / rhs.mantissa,
            i64::from(self.exponent) - i64::from(rhs.exponent),
        )
    }
    pub fn checked_pow(self, mut exponent: u32) -> Option<Self> {
        let mut base = self;
        let mut result = Self::ONE;
        while exponent != 0 {
            if exponent & 1 == 1 {
                result = result.checked_mul(base)?;
            }
            exponent >>= 1;
            if exponent != 0 {
                base = base.checked_mul(base)?;
            }
        }
        Some(result)
    }
}
impl From<i32> for BigNumber {
    fn from(value: i32) -> Self {
        Self::new(f64::from(value), 0).unwrap()
    }
}
impl From<i64> for BigNumber {
    fn from(value: i64) -> Self {
        Self::new(value as f64, 0).unwrap()
    }
}
impl Eq for BigNumber {}
impl PartialOrd for BigNumber {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}
impl Ord for BigNumber {
    fn cmp(&self, rhs: &Self) -> Ordering {
        if self.mantissa == 0.
            || rhs.mantissa == 0.
            || self.mantissa.is_sign_negative() != rhs.mantissa.is_sign_negative()
        {
            return self.mantissa.total_cmp(&rhs.mantissa);
        }
        let exponents = self.exponent.cmp(&rhs.exponent);
        if exponents == Ordering::Equal {
            self.mantissa.total_cmp(&rhs.mantissa)
        } else if self.mantissa < 0. {
            exponents.reverse()
        } else {
            exponents
        }
    }
}
impl Neg for BigNumber {
    type Output = Self;
    fn neg(self) -> Self {
        if self == Self::ZERO {
            self
        } else {
            Self {
                mantissa: -self.mantissa,
                ..self
            }
        }
    }
}
impl Add for BigNumber {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("big number addition overflow")
    }
}
impl Sub for BigNumber {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs)
            .expect("big number subtraction overflow")
    }
}
impl Mul for BigNumber {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        self.checked_mul(rhs)
            .expect("big number multiplication overflow")
    }
}
impl Div for BigNumber {
    type Output = Self;
    fn div(self, rhs: Self) -> Self {
        self.checked_div(rhs).expect("invalid big number division")
    }
}
impl AddAssign for BigNumber {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}
impl SubAssign for BigNumber {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl fmt::Display for BigNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut value = self.mantissa;
        let mut exponent = self.exponent;
        if (-2..=0).contains(&exponent) {
            value *= 1000f64.powi(exponent);
            if value.abs() < 999.995 && (value.abs() >= 0.01 || value == 0.) {
                return write!(
                    f,
                    "{}",
                    format!("{value:.2}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                );
            }
        }
        if self.mantissa.abs() >= 999.995 && exponent < i32::MAX {
            exponent += 1;
            value = self.mantissa.signum();
        } else {
            value = self.mantissa;
        }
        let number = format!("{value:.2}");
        let number = number.trim_end_matches('0').trim_end_matches('.');
        match exponent {
            1..=4 => write!(
                f,
                "{number}{}",
                ["k", "m", "b", "t"][(exponent - 1) as usize]
            ),
            5..=680 => {
                // aa through zz
                let index = (exponent - 5) as u32;
                write!(
                    f,
                    "{number}{}{}",
                    char::from(b'a' + (index / 26) as u8),
                    char::from(b'a' + (index % 26) as u8)
                )
            }
            _ => write!(f, "{number}e{}", i64::from(exponent) * 3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signs_and_comparison() {
        let a = BigNumber::from(3);
        let b = BigNumber::from(5);
        assert_eq!(a - b, BigNumber::from(-2));
        assert!(-b < -a && -a < BigNumber::ZERO && a < b);
        assert!(BigNumber::new(-2., 30).unwrap() < -b);
        assert_eq!(a + -a, BigNumber::ZERO);
        assert_eq!(-BigNumber::ZERO, BigNumber::ZERO);
    }
    #[test]
    fn arithmetic_and_exponent_limits() {
        assert_eq!(BigNumber::from(1000).exponent(), 1);
        let huge = BigNumber::from(10).checked_pow(360).unwrap();
        assert_eq!(huge.exponent(), 120);
        assert_eq!(huge + BigNumber::ONE, huge);
        assert_eq!(huge / huge, BigNumber::ONE);
        assert_eq!(
            BigNumber::from(9) * BigNumber::from(-8),
            BigNumber::from(-72)
        );
        assert!(huge.checked_div(BigNumber::ZERO).is_none());
        assert!(BigNumber::new(1000., i32::MAX).is_none());
        assert!(BigNumber::new(0.1, i32::MIN).is_none());
        assert!(BigNumber::new(f64::INFINITY, 0).is_none());
        assert_eq!(BigNumber::new(0.5, 0).unwrap().to_string(), "0.5");
    }
    #[test]
    fn normalization_after_arithmetic_at_exponent_limits() {
        let tiny = BigNumber::new(500., i32::MIN).unwrap();
        assert_eq!(
            tiny.checked_mul(BigNumber::new(5., -1).unwrap()),
            BigNumber::new(2.5, i32::MIN)
        );
        let large = BigNumber::new(1., i32::MAX).unwrap();
        assert_eq!(
            large.checked_div(BigNumber::new(10., -1).unwrap()),
            BigNumber::new(100., i32::MAX)
        );
        assert!(large.checked_mul(BigNumber::from(1000)).is_none());
        assert!(tiny.checked_div(BigNumber::from(1000)).is_none());
        assert_eq!(large.checked_mul(BigNumber::ZERO), Some(BigNumber::ZERO));
    }

    #[test]
    fn format_and_json() {
        assert_eq!(BigNumber::from(0).to_string(), "0");
        assert_eq!(BigNumber::from(-12345).to_string(), "-12.35k");
        assert_eq!(BigNumber::new(999.999, 1).unwrap().to_string(), "1m");
        assert_eq!(BigNumber::new(3., 5).unwrap().to_string(), "3aa");
        let value = BigNumber::new(-1.234, i32::MAX).unwrap();
        assert_eq!(BigNumber::from_json(&value.to_json()), Some(value));
        assert!(BigNumber::from_json(&json!([3., "2"])).is_none());
        assert!(BigNumber::from_json(&json!([1, 2147483648_i64])).is_none());
    }
}
