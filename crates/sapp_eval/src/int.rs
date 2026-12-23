//! Arbitrary-precision integers (ਪੂਰਨ) with a fast `i64` path.

use num_bigint::{BigInt, Sign};
use std::cmp::Ordering;
use std::rc::Rc;

/// Results larger than this many bits raise an error instead of exhausting
/// memory (golden rule 4).
pub const MAX_BITS: u64 = 1 << 24;

/// A ਪੂਰਨ value. Values that fit in `i64` are always `Small`.
#[derive(Debug, Clone)]
pub enum Int {
    /// Fits in 64 bits.
    Small(i64),
    /// Anything larger.
    Big(Rc<BigInt>),
}

/// Why an integer operation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntError {
    /// Division or modulo by zero.
    DivisionByZero,
    /// Result too large.
    TooLarge,
    /// Negative shift count.
    NegativeShift,
}

impl Int {
    /// From a big integer, normalizing to `Small` when it fits.
    pub fn from_big(b: BigInt) -> Int {
        match i64::try_from(&b) {
            Ok(i) => Int::Small(i),
            Err(_) => Int::Big(Rc::new(b)),
        }
    }

    /// As a big integer.
    pub fn to_big(&self) -> BigInt {
        match self {
            Int::Small(i) => BigInt::from(*i),
            Int::Big(b) => (**b).clone(),
        }
    }

    /// Parses ASCII decimal digits with an optional sign.
    pub fn parse(digits: &str) -> Option<Int> {
        if let Ok(i) = digits.parse::<i64>() {
            return Some(Int::Small(i));
        }
        digits.parse::<BigInt>().ok().map(Int::from_big)
    }

    /// The value as `i64`, if it fits.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Int::Small(i) => Some(*i),
            Int::Big(_) => None,
        }
    }

    /// Whether the value is zero.
    pub fn is_zero(&self) -> bool {
        matches!(self, Int::Small(0))
    }

    /// Sign as -1, 0 or 1.
    pub fn signum(&self) -> i32 {
        match self {
            Int::Small(i) => i.signum() as i32,
            Int::Big(b) => match b.sign() {
                Sign::Minus => -1,
                Sign::NoSign => 0,
                Sign::Plus => 1,
            },
        }
    }

    /// Nearest `f64`; `None` if out of range.
    pub fn to_f64(&self) -> Option<f64> {
        let f = match self {
            Int::Small(i) => *i as f64,
            Int::Big(b) => b.to_string().parse::<f64>().ok()?,
        };
        f.is_finite().then_some(f)
    }

    /// Exact integer value of a finite float (truncated toward zero).
    pub fn from_f64(f: f64) -> Option<Int> {
        if !f.is_finite() {
            return None;
        }
        let t = f.trunc();
        if t.abs() < 9.0e18 {
            return Some(Int::Small(t as i64));
        }
        // |t| >= 2^53, so it is an integer m * 2^e with e >= 0.
        let bits = t.to_bits();
        let exp = ((bits >> 52) & 0x7ff) as i64 - 1075;
        let mantissa = (bits & ((1 << 52) - 1)) | (1 << 52);
        let mut b = BigInt::from(mantissa) << (exp.max(0) as usize);
        if t < 0.0 {
            b = -b;
        }
        Some(Int::from_big(b))
    }

    fn bits(&self) -> u64 {
        match self {
            Int::Small(i) => 64 - i.unsigned_abs().leading_zeros() as u64,
            Int::Big(b) => b.bits(),
        }
    }

    fn check(b: BigInt) -> Result<Int, IntError> {
        if b.bits() > MAX_BITS {
            Err(IntError::TooLarge)
        } else {
            Ok(Int::from_big(b))
        }
    }

    /// `a + b`
    pub fn add(&self, o: &Int) -> Result<Int, IntError> {
        if let (Int::Small(a), Int::Small(b)) = (self, o) {
            if let Some(r) = a.checked_add(*b) {
                return Ok(Int::Small(r));
            }
        }
        Int::check(self.to_big() + o.to_big())
    }

    /// `a - b`
    pub fn sub(&self, o: &Int) -> Result<Int, IntError> {
        if let (Int::Small(a), Int::Small(b)) = (self, o) {
            if let Some(r) = a.checked_sub(*b) {
                return Ok(Int::Small(r));
            }
        }
        Int::check(self.to_big() - o.to_big())
    }

    /// `a * b`
    pub fn mul(&self, o: &Int) -> Result<Int, IntError> {
        if let (Int::Small(a), Int::Small(b)) = (self, o) {
            if let Some(r) = a.checked_mul(*b) {
                return Ok(Int::Small(r));
            }
        }
        if self.bits() + o.bits() > MAX_BITS {
            return Err(IntError::TooLarge);
        }
        Int::check(self.to_big() * o.to_big())
    }

    /// `-a`
    pub fn neg(&self) -> Result<Int, IntError> {
        match self {
            Int::Small(i) => match i.checked_neg() {
                Some(r) => Ok(Int::Small(r)),
                None => Ok(Int::from_big(-BigInt::from(*i))),
            },
            Int::Big(b) => Ok(Int::from_big(-(**b).clone())),
        }
    }

    /// Floor division and modulo with the sign of the divisor (SPEC §5.4).
    pub fn divmod(&self, o: &Int) -> Result<(Int, Int), IntError> {
        if o.is_zero() {
            return Err(IntError::DivisionByZero);
        }
        if let (Int::Small(a), Int::Small(b)) = (self, o) {
            if let (Some(q), Some(r)) = (a.checked_div(*b), a.checked_rem(*b)) {
                let (q, r) = if r != 0 && ((r < 0) != (*b < 0)) {
                    (q - 1, r + b)
                } else {
                    (q, r)
                };
                return Ok((Int::Small(q), Int::Small(r)));
            }
        }
        let (a, b) = (self.to_big(), o.to_big());
        let mut q = &a / &b;
        let mut r = &a % &b;
        if r.sign() != Sign::NoSign && ((r.sign() == Sign::Minus) != (b.sign() == Sign::Minus)) {
            q -= 1;
            r += &b;
        }
        Ok((Int::from_big(q), Int::from_big(r)))
    }

    /// Round to a multiple of 10^places, breaking ties towards an even multiple.
    pub fn round_decimal(&self, places: u64) -> Result<Int, IntError> {
        // 10^places >= 2^(3*places). Avoid building an enormous divisor
        // when even half of it is larger than the input.
        if places > self.bits() / 3 {
            return Ok(Int::Small(0));
        }
        let exponent = u32::try_from(places).map_err(|_| IntError::TooLarge)?;
        let scale = BigInt::from(10).pow(exponent);
        let n = self.to_big();
        let mut q = &n / &scale;
        let rem = n - &q * &scale;
        let twice = rem.magnitude() << 1usize;
        if &twice > scale.magnitude() || (&twice == scale.magnitude() && q.bit(0)) {
            q += self.signum();
        }
        Int::check(q * scale)
    }

    /// `a ** b` for `b >= 0`.
    pub fn pow(&self, exp: u64) -> Result<Int, IntError> {
        if let Int::Small(base) = self {
            if let Ok(e) = u32::try_from(exp) {
                if let Some(r) = base.checked_pow(e) {
                    return Ok(Int::Small(r));
                }
            }
            if matches!(base, 0 | 1) {
                return Ok(Int::Small(*base));
            }
            if *base == -1 {
                return Ok(Int::Small(if exp.is_multiple_of(2) { 1 } else { -1 }));
            }
        }
        if self.bits().saturating_mul(exp) > MAX_BITS {
            return Err(IntError::TooLarge);
        }
        let e = u32::try_from(exp).map_err(|_| IntError::TooLarge)?;
        Int::check(self.to_big().pow(e))
    }

    /// `a << n`
    pub fn shl(&self, n: &Int) -> Result<Int, IntError> {
        let n = match n.as_i64() {
            Some(n) if n < 0 => return Err(IntError::NegativeShift),
            Some(n) => n as u64,
            None if n.signum() < 0 => return Err(IntError::NegativeShift),
            None => return Err(IntError::TooLarge),
        };
        if self.is_zero() {
            return Ok(Int::Small(0));
        }
        if self.bits() + n > MAX_BITS {
            return Err(IntError::TooLarge);
        }
        Int::check(self.to_big() << (n as usize))
    }

    /// `a >> n` (floor, like Python).
    pub fn shr(&self, n: &Int) -> Result<Int, IntError> {
        let n = match n.as_i64() {
            Some(n) if n < 0 => return Err(IntError::NegativeShift),
            Some(n) => n as u64,
            None if n.signum() < 0 => return Err(IntError::NegativeShift),
            None => u64::MAX,
        };
        if let Int::Small(a) = self {
            return Ok(Int::Small(if n >= 64 {
                if *a < 0 {
                    -1
                } else {
                    0
                }
            } else {
                a >> n
            }));
        }
        if n >= self.bits() {
            return Ok(Int::Small(if self.signum() < 0 { -1 } else { 0 }));
        }
        Ok(Int::from_big(self.to_big() >> (n as usize)))
    }

    /// Bitwise and / or / xor.
    pub fn bitop(&self, o: &Int, op: char) -> Int {
        if let (Int::Small(a), Int::Small(b)) = (self, o) {
            return Int::Small(match op {
                '&' => a & b,
                '|' => a | b,
                _ => a ^ b,
            });
        }
        let (a, b) = (self.to_big(), o.to_big());
        Int::from_big(match op {
            '&' => a & b,
            '|' => a | b,
            _ => a ^ b,
        })
    }

    /// `~a`
    pub fn invert(&self) -> Int {
        match self {
            Int::Small(i) => Int::Small(!i),
            Int::Big(b) => Int::from_big(-(**b).clone() - 1),
        }
    }
}

impl PartialEq for Int {
    fn eq(&self, o: &Int) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}

impl Eq for Int {}

impl PartialOrd for Int {
    fn partial_cmp(&self, o: &Int) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Int {
    fn cmp(&self, o: &Int) -> Ordering {
        match (self, o) {
            (Int::Small(a), Int::Small(b)) => a.cmp(b),
            _ => self.to_big().cmp(&o.to_big()),
        }
    }
}

impl std::fmt::Display for Int {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Int::Small(i) => write!(f, "{i}"),
            Int::Big(b) => write!(f, "{b}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_goes_big_and_back() {
        let a = Int::Small(i64::MAX);
        let b = a.add(&Int::Small(1)).unwrap();
        assert!(matches!(b, Int::Big(_)));
        let c = b.sub(&Int::Small(1)).unwrap();
        assert!(matches!(c, Int::Small(i64::MAX)));
    }

    #[test]
    fn floor_divmod() {
        let d = |a: i64, b: i64| {
            let (q, r) = Int::Small(a).divmod(&Int::Small(b)).unwrap();
            (q.as_i64().unwrap(), r.as_i64().unwrap())
        };
        assert_eq!(d(7, 2), (3, 1));
        assert_eq!(d(-7, 2), (-4, 1));
        assert_eq!(d(7, -2), (-4, -1));
        assert_eq!(d(-7, -2), (3, -1));
        assert_eq!(
            Int::Small(i64::MIN)
                .divmod(&Int::Small(-1))
                .unwrap()
                .0
                .to_string(),
            "9223372036854775808"
        );
    }

    #[test]
    fn limits() {
        assert_eq!(Int::Small(10).pow(1 << 40).unwrap_err(), IntError::TooLarge);
        assert_eq!(
            Int::Small(1).shl(&Int::Small(-1)).unwrap_err(),
            IntError::NegativeShift
        );
        assert_eq!(
            Int::Small(-5).shr(&Int::Small(100)).unwrap().as_i64(),
            Some(-1)
        );
        assert_eq!(
            Int::from_f64(1e20).unwrap().to_string(),
            "100000000000000000000"
        );
        assert_eq!(Int::from_f64(-2.7).unwrap().as_i64(), Some(-2));
    }
}
