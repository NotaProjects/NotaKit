//! 简谱与五线谱共享的样式解析、主题、单位和纸张设置。
//! [jianpu::jianpu_style_of] 和 [staff::apply_staff_style] 分别将样式转换为各视图的排版参数。

pub mod book;
pub mod cascade;
pub mod fonts;
pub mod header;
pub mod jianpu;
pub mod jianpudefault;
pub mod jianpustyle;
pub mod keys;
pub mod paper;
pub mod sheet;
pub mod ss;
pub mod staff;
pub mod template;
pub mod themes;
pub mod units;
pub mod value;
