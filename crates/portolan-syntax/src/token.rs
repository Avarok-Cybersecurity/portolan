//! Tokens of the `.ports` language. The token stream is lossless: concatenating every token's
//! text reproduces the source exactly, so the formatter and diagnostics never lose a byte.

/// A half-open byte range `[start, end)` into one source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start: to_u32(start),
            end: to_u32(end),
        }
    }

    pub fn to(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    pub fn range(self) -> std::ops::Range<usize> {
        self.start as usize..self.end as usize
    }

    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// Source files larger than 4 GiB are not supported; offsets saturate instead of wrapping.
fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// Spaces, tabs and newlines.
    Whitespace,
    /// `// ...` up to (not including) the newline.
    LineComment,
    /// `/// ...` up to (not including) the newline. Carried into generated docs.
    DocComment,
    /// Letters, digits, `_`, and internal `-` (kebab-case port names are identifiers).
    Ident,
    /// Digits, optionally `.digits`, optionally an alphabetic suffix (`30s`, `2MiB`).
    Number,
    /// A double-quoted string with backslash escapes.
    Str,
    /// A string with no closing quote before the end of the line.
    UnterminatedStr,
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Lt,
    Gt,
    LtEq,
    GtEq,
    Comma,
    Semi,
    Colon,
    Dot,
    DotDot,
    At,
    Bang,
    BangEq,
    Arrow,
    Eq,
    EqEq,
    Star,
    /// Any character the language does not use. Reported by the parser where it matters, and
    /// accepted inside free-text positions such as `semantics` descriptions.
    Unknown,
}

impl TokenKind {
    pub fn is_trivia(self) -> bool {
        matches!(
            self,
            TokenKind::Whitespace | TokenKind::LineComment | TokenKind::DocComment
        )
    }

    /// How the token is named in "expected …" diagnostics.
    pub fn describe(self) -> &'static str {
        match self {
            TokenKind::Whitespace => "whitespace",
            TokenKind::LineComment => "a comment",
            TokenKind::DocComment => "a doc comment",
            TokenKind::Ident => "an identifier",
            TokenKind::Number => "a number",
            TokenKind::Str | TokenKind::UnterminatedStr => "a string",
            TokenKind::LBrace => "`{`",
            TokenKind::RBrace => "`}`",
            TokenKind::LParen => "`(`",
            TokenKind::RParen => "`)`",
            TokenKind::LBracket => "`[`",
            TokenKind::RBracket => "`]`",
            TokenKind::Lt => "`<`",
            TokenKind::Gt => "`>`",
            TokenKind::LtEq => "`<=`",
            TokenKind::GtEq => "`>=`",
            TokenKind::Comma => "`,`",
            TokenKind::Semi => "`;`",
            TokenKind::Colon => "`:`",
            TokenKind::Dot => "`.`",
            TokenKind::DotDot => "`..`",
            TokenKind::At => "`@`",
            TokenKind::Bang => "`!`",
            TokenKind::BangEq => "`!=`",
            TokenKind::Arrow => "`->`",
            TokenKind::Eq => "`=`",
            TokenKind::EqEq => "`==`",
            TokenKind::Star => "`*`",
            TokenKind::Unknown => "an unexpected character",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub fn text(self, src: &str) -> &str {
        &src[self.span.range()]
    }
}
