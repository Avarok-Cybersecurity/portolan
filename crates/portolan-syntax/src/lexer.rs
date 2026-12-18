//! A hand-written, total lexer: every input, valid or not, produces a token stream that covers
//! every byte exactly once. Errors are tokens (`Unknown`, `UnterminatedStr`); the parser decides
//! what they mean in context, so the lexer never needs to report anything itself.

use crate::token::{Span, Token, TokenKind};

pub fn lex(src: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut cur = Cursor { src, pos: 0 };
    while let Some(c) = cur.peek() {
        let start = cur.pos;
        let kind = cur.token(c);
        debug_assert!(cur.pos > start, "the lexer must always advance");
        out.push(Token {
            kind,
            span: Span::new(start, cur.pos),
        });
    }
    out
}

struct Cursor<'a> {
    src: &'a str,
    pos: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.src[self.pos..].chars().nth(n)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    fn eat_while(&mut self, f: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&f) {
            self.bump();
        }
    }

    fn token(&mut self, c: char) -> TokenKind {
        if c.is_whitespace() {
            self.eat_while(char::is_whitespace);
            return TokenKind::Whitespace;
        }
        if c == '/' && self.peek_at(1) == Some('/') {
            return self.comment();
        }
        if is_ident_start(c) {
            self.ident();
            return TokenKind::Ident;
        }
        if c.is_ascii_digit() {
            self.number();
            return TokenKind::Number;
        }
        if c == '"' {
            return self.string();
        }
        self.bump();
        self.punct(c)
    }

    fn comment(&mut self) -> TokenKind {
        let rest = &self.src[self.pos..];
        let is_doc = rest.starts_with("///") && !rest.starts_with("////");
        self.eat_while(|c| c != '\n');
        if is_doc {
            TokenKind::DocComment
        } else {
            TokenKind::LineComment
        }
    }

    /// `[A-Za-z_][A-Za-z0-9_]*` with internal single hyphens: `object-store`, `pairing-shard`.
    fn ident(&mut self) {
        self.eat_while(is_ident_continue);
        while self.peek() == Some('-') && self.peek_at(1).is_some_and(is_ident_continue) {
            self.bump();
            self.eat_while(is_ident_continue);
        }
    }

    fn number(&mut self) {
        self.eat_while(|c| c.is_ascii_digit() || c == '_');
        if self.peek() == Some('.') && self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            self.eat_while(|c| c.is_ascii_digit() || c == '_');
        }
        self.eat_while(|c| c.is_ascii_alphabetic());
    }

    fn string(&mut self) -> TokenKind {
        self.bump();
        while let Some(c) = self.peek() {
            match c {
                '"' => {
                    self.bump();
                    return TokenKind::Str;
                }
                '\\' => {
                    self.bump();
                    if self.peek().is_some_and(|c| c != '\n') {
                        self.bump();
                    }
                }
                '\n' => return TokenKind::UnterminatedStr,
                _ => {
                    self.bump();
                }
            }
        }
        TokenKind::UnterminatedStr
    }

    fn punct(&mut self, c: char) -> TokenKind {
        match c {
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ',' => TokenKind::Comma,
            ';' => TokenKind::Semi,
            ':' => TokenKind::Colon,
            '@' => TokenKind::At,
            '*' => TokenKind::Star,
            '<' if self.eat('=') => TokenKind::LtEq,
            '<' => TokenKind::Lt,
            '>' if self.eat('=') => TokenKind::GtEq,
            '>' => TokenKind::Gt,
            '!' if self.eat('=') => TokenKind::BangEq,
            '!' => TokenKind::Bang,
            '=' if self.eat('=') => TokenKind::EqEq,
            '=' => TokenKind::Eq,
            '.' if self.eat('.') => TokenKind::DotDot,
            '.' => TokenKind::Dot,
            '-' if self.eat('>') => TokenKind::Arrow,
            _ => TokenKind::Unknown,
        }
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
