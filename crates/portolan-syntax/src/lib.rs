//! The `.ports` language front end: tokens, a lossless lexer, the parser, the formatter and the
//! diagnostics every later stage reports through. Pure: no I/O, `wasm32-unknown-unknown` clean.

pub mod ast;
mod ast_port;
pub mod codes;
pub mod diag;
pub mod fmt;
pub mod lexer;
mod number;
pub mod parser;
pub mod render;
pub mod source;
pub mod token;

pub use codes::Code;
pub use diag::{Diagnostic, FileId, Label, Severity};
pub use lexer::lex;
pub use parser::{Parsed, parse};
pub use source::{SourceFile, SourceMap};
pub use token::{Span, Token, TokenKind};
