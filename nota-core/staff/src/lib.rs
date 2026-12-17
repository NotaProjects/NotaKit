//! 五线谱及简五对照。沿用 Dolce 提取的字形、间距与装页算法，直接读取 NotaScore。
//!
//! read 将原对象引用、拍位和排版结果放入 model 的各张表。表间引用均为局部下标，
//! 音符与记号对外使用 NotaScore ID。pass 计算谱行与间距，render 和 overlay 绘制。

pub mod jprow;
pub mod model;
pub mod overlay;
pub mod pages;
pub mod pass;
pub mod prims;
pub mod read;
pub mod render;
pub mod tick;
