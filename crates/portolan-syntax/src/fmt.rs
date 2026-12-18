//! `portolan fmt`: a conservative formatter. It keeps the author's line breaks and comments, and
//! normalises indentation (two spaces per open bracket), spacing around punctuation, trailing
//! whitespace and runs of blank lines. It never reorders or drops a token, and is idempotent.
//! A file with syntax errors is refused, so formatting never hides a mistake.

use crate::diag::{Diagnostic, FileId};
use crate::lexer::lex;
use crate::parser::parse;
use crate::token::{Token, TokenKind as K};

const INDENT: &str = "  ";

pub fn format(src: &str) -> Result<String, Vec<Diagnostic>> {
    let parsed = parse(src, FileId(0));
    if !parsed.diagnostics.is_empty() {
        return Err(parsed.diagnostics);
    }
    Ok(format_tokens(src, &lex(src)))
}

fn format_tokens(src: &str, toks: &[Token]) -> String {
    let mut out = String::new();
    let mut depth: usize = 0;
    let mut tight: Vec<bool> = Vec::new();
    let mut prev: Option<Token> = None;
    let mut newlines = 0usize;
    let mut had_ws = false;
    for &t in toks {
        if t.kind == K::Whitespace {
            newlines += t.text(src).matches('\n').count();
            had_ws = true;
            continue;
        }
        match prev {
            None => {}
            Some(_) if newlines > 0 => {
                trim_line_end(&mut out);
                out.push('\n');
                if newlines > 1 {
                    out.push('\n');
                }
            }
            Some(p) if space_between(p.kind, t.kind, had_ws, tight.last().copied()) => {
                out.push(' ');
            }
            Some(_) => {}
        }
        if prev.is_none() || newlines > 0 {
            let dedent = usize::from(is_closer(t.kind));
            out.push_str(&INDENT.repeat(depth.saturating_sub(dedent)));
        }
        out.push_str(t.text(src).trim_end());
        match t.kind {
            K::LBrace => {
                let is_tight = prev.is_some_and(|p| matches!(p.kind, K::Dot | K::Lt));
                tight.push(is_tight);
                depth += 1;
            }
            K::LParen | K::LBracket => {
                tight.push(false);
                depth += 1;
            }
            K::RBrace | K::RParen | K::RBracket => {
                tight.pop();
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
        prev = Some(t);
        newlines = 0;
        had_ws = false;
    }
    trim_line_end(&mut out);
    out.push('\n');
    out
}

fn is_closer(k: K) -> bool {
    matches!(k, K::RBrace | K::RParen | K::RBracket)
}

/// Whether one space separates two tokens on the same line. Rules that do not force a choice
/// keep whether the source had whitespace, which is what makes the formatter idempotent.
fn space_between(prev: K, next: K, had_ws: bool, in_tight: Option<bool>) -> bool {
    if matches!(next, K::LineComment | K::DocComment) {
        return true;
    }
    if matches!(
        next,
        K::Comma | K::Semi | K::RParen | K::RBracket | K::Colon
    ) {
        return false;
    }
    if matches!(prev, K::LParen | K::LBracket) {
        return false;
    }
    if prev == K::LBrace && next == K::RBrace {
        return had_ws;
    }
    let tight = in_tight == Some(true);
    if next == K::LBrace {
        return !matches!(prev, K::Dot | K::Lt);
    }
    if prev == K::LBrace || next == K::RBrace {
        return !tight;
    }
    if matches!(prev, K::Comma | K::Colon | K::Semi) {
        return !tight || had_ws;
    }
    had_ws
}

fn trim_line_end(out: &mut String) {
    let trimmed = out.trim_end_matches([' ', '\t']).len();
    out.truncate(trimmed);
}
