//! The `.ports` language front end: tokens, a lossless lexer, the parser, the formatter and the
//! diagnostics every later stage reports through. Pure: no I/O, `wasm32-unknown-unknown` clean.

pub mod lexer;
pub mod token;

pub use lexer::lex;
pub use token::{Span, Token, TokenKind};
