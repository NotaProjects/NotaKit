//! Native NotaScript 1.0 adapter. Layout and editing operate on NotaScore.
mod header;
mod lex;
mod read;
mod rules;
mod write;

pub use lex::{equivalent, ParseError};
pub use read::parse;
pub use write::{write, write_validated, write_with_header};
