use crate::Result;
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, fmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "Parts")]
pub struct Fraction {
    num: u64,
    den: u64,
}

#[derive(Deserialize)]
struct Parts {
    num: u64,
    den: u64,
}

impl TryFrom<Parts> for Fraction {
    type Error = String;
    fn try_from(parts: Parts) -> Result<Self> {
        Self::new(parts.num, parts.den)
    }
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

const OVERFLOW: &str = "时值超出精确表示范围";

impl Fraction {
    pub const ZERO: Self = Self { num: 0, den: 1 };
    pub const ONE: Self = Self { num: 1, den: 1 };

    pub fn new(num: u64, den: u64) -> Result<Self> {
        if den == 0 {
            return Err("时值分母必须为正".into());
        }
        let g = gcd(num, den);
        Ok(Self {
            num: num / g,
            den: den / g,
        })
    }

    pub fn numerator(self) -> u64 {
        self.num
    }
    pub fn denominator(self) -> u64 {
        self.den
    }
    pub fn as_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }

    pub fn checked_add(self, other: Self) -> Result<Self> {
        self.combine(other, false)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self> {
        self.combine(other, true)
    }

    // 两个既约分数通分后，分子与分母之间剩余的公因子一定整除原分母的 gcd。
    fn combine(self, other: Self, subtract: bool) -> Result<Self> {
        let g = gcd(self.den, other.den);
        let a = self.num as u128 * (other.den / g) as u128;
        let b = other.num as u128 * (self.den / g) as u128;
        let num = if subtract {
            a.checked_sub(b).ok_or("时值差为负")?
        } else {
            a.checked_add(b).ok_or(OVERFLOW)?
        };
        let h = gcd((num % g as u128) as u64, g);
        Ok(Self {
            num: (num / h as u128).try_into().map_err(|_| OVERFLOW)?,
            den: (self.den / g).checked_mul(other.den / h).ok_or(OVERFLOW)?,
        })
    }

    pub fn checked_mul(self, other: Self) -> Result<Self> {
        let a = gcd(self.num, other.den);
        let b = gcd(other.num, self.den);
        Ok(Self {
            num: (self.num / a).checked_mul(other.num / b).ok_or(OVERFLOW)?,
            den: (self.den / b).checked_mul(other.den / a).ok_or(OVERFLOW)?,
        })
    }

    pub fn checked_div(self, other: Self) -> Result<Self> {
        if other.num == 0 {
            return Err("不能除以零时值".into());
        }
        self.checked_mul(Self {
            num: other.den,
            den: other.num,
        })
    }
}

impl Default for Fraction {
    fn default() -> Self {
        Self::ZERO
    }
}

impl Ord for Fraction {
    fn cmp(&self, other: &Self) -> Ordering {
        // u64 × u64 在 u128 内精确可比。
        (self.num as u128 * other.den as u128).cmp(&(other.num as u128 * self.den as u128))
    }
}

impl PartialOrd for Fraction {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}
