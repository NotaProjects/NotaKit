use super::Fraction;
use crate::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Duration {
    pub unit: u16,
    pub dots: u8,
}

impl Default for Duration {
    fn default() -> Self {
        Self { unit: 4, dots: 0 }
    }
}

impl Duration {
    pub fn value(self) -> Result<Fraction> {
        if !self.unit.is_power_of_two() || self.unit > 128 {
            return Err("基本时值分母须为 1 至 128 之间的 2 的幂".into());
        }
        if self.dots > 2 {
            return Err("时值最多有两个附点".into());
        }
        let factor = 1u64 << self.dots;
        Fraction::new(2 * factor - 1, factor * self.unit as u64)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Meter {
    #[default]
    None,
    Free,
    Fixed {
        groups: Vec<u16>,
        unit: u16,
    },
}

impl Meter {
    pub const MAX_BEATS: u32 = 128;

    pub(crate) fn numerator(groups: &[u16]) -> Result<u32> {
        if groups.is_empty() {
            return Err("拍号须包含至少一个分子".into());
        }
        let mut sum = 0;
        for &group in groups {
            if group == 0 {
                return Err("拍号各项须为正整数".into());
            }
            sum += u32::from(group);
            if sum > Self::MAX_BEATS {
                return Err(format!("拍号分子总和不能超过 {}", Self::MAX_BEATS));
            }
        }
        Ok(sum)
    }

    pub fn capacity(&self) -> Result<Option<Fraction>> {
        let Self::Fixed { groups, unit } = self else {
            return Ok(None);
        };
        if !unit.is_power_of_two() || *unit > 128 {
            return Err("拍号分母须为 1 至 128 之间的 2 的幂".into());
        }
        Fraction::new(Self::numerator(groups)?.into(), (*unit).into()).map(Some)
    }

    /// 返回各拍组长度，保留混合拍子的分组顺序。
    pub fn beats(&self) -> Result<Vec<Fraction>> {
        let Self::Fixed { groups, unit } = self else {
            return Ok(vec![]);
        };
        self.capacity()?;
        match groups.as_slice() {
            [count] => {
                let size = if *unit == 8 && matches!(count, 6 | 9 | 12) {
                    3
                } else {
                    1
                };
                Ok(vec![
                    Fraction::new(size.into(), (*unit).into())?;
                    (count / size) as usize
                ])
            }
            _ => groups
                .iter()
                .map(|n| Fraction::new((*n).into(), (*unit).into()))
                .collect(),
        }
    }
}
