//! 操作对象始终由谱内 ID 指定。命令只修改待提交的副本，校验通过后才对外可见。
mod apply;
mod bars;
mod command;
mod copy;
mod events;
mod intents;
mod locate;
mod parts;
mod references;
mod relations;
mod session;
mod timing;

pub use command::*;
pub use copy::{CopySelection, MusicClip};
pub use intents::*;
pub use relations::*;
pub use session::*;
