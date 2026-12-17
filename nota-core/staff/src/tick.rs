//! StaffLayout 的单位是四分音符。所有列键都保留原谱的有理数。
use nota_score::Fraction as Rational;
use std::fmt;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fraction(Rational);

impl Fraction {
    pub fn from_whole(t: Rational) -> nota_score::Result<Self> {
        Ok(Self(t.checked_mul(Rational::new(4, 1)?)?))
    }

    pub fn checked_add(self, other: Self) -> nota_score::Result<Self> {
        Ok(Self(self.0.checked_add(other.0)?))
    }

    // 仅用于符型、连音比等整数常量。
    pub fn new(n: f64, d: f64) -> Self {
        debug_assert!(n.fract() == 0. && d.fract() == 0. && n >= 0. && d > 0.);
        Self(Rational::new(n as u64, d as u64).expect("无效的记谱比例"))
    }

    pub fn int(v: f64) -> Self {
        Self::new(v, 1.)
    }

    pub fn numerator(self) -> f64 {
        self.0.numerator() as f64
    }

    pub fn denominator(self) -> f64 {
        self.0.denominator() as f64
    }

    pub fn to_float(self) -> f64 {
        self.0.as_f64()
    }

    pub fn to_int(self) -> f64 {
        self.to_float().trunc()
    }

    pub fn compare_to(&self, other: &Self) -> i32 {
        self.cmp(other) as i32
    }

    /// 仅用于几何插值。两个合法拍位的差可能需要超过 64 位的分母。
    pub fn distance_from(self, start: Self) -> f64 {
        let a = u128::from(self.0.numerator()) * u128::from(start.0.denominator());
        let b = u128::from(start.0.numerator()) * u128::from(self.0.denominator());
        let den = u128::from(self.0.denominator()) * u128::from(start.0.denominator());
        a.saturating_sub(b) as f64 / den as f64
    }

    pub fn equals_int(self, n: f64) -> bool {
        self == Self::int(n)
    }

    pub fn checked_scale(self, n: u32, d: u32) -> nota_score::Result<Self> {
        Ok(Self(self.0.checked_mul(Rational::new(n.into(), d.into())?)?))
    }
}

impl fmt::Display for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
