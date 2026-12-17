//! NotaScore is independent of the layout engine and of any text format.
mod pitch;
pub use pitch::*;
mod index;
pub use index::{Index, Location};
mod ids;
mod marks;
mod music;
mod score;
mod time;
mod validate;
pub use ids::*;
pub use marks::*;
pub use music::*;
pub use score::*;
pub use time::*;
pub type Result<T> = std::result::Result<T, String>;
pub use validate::{millimeters, valid_tempo};
