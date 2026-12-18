//! Every diagnostic code the tool can emit, in one table (the single source for `explain`, the
//! self-test coverage check and the docs). Codes are stable: never renumber, only add.

macro_rules! codes {
    ($( $variant:ident = $id:literal, $summary:literal; )*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Code { $( $variant, )* }

        impl Code {
            pub const ALL: &'static [Code] = &[ $( Code::$variant, )* ];

            pub fn id(self) -> &'static str {
                match self { $( Code::$variant => $id, )* }
            }

            pub fn summary(self) -> &'static str {
                match self { $( Code::$variant => $summary, )* }
            }

            pub fn from_id(id: &str) -> Option<Code> {
                Code::ALL.iter().copied().find(|c| c.id() == id)
            }
        }
    };
}

codes! {
    // P01xx: syntax.
    UnexpectedToken = "P0101", "the parser expected something else here";
    UnterminatedString = "P0102", "a string has no closing quote on its line";
    UnexpectedCharacter = "P0103", "a character the language does not use";
    MissingPackage = "P0104", "a .ports file must start with `package name@version;`";
    BadNumber = "P0105", "a number literal has an unknown suffix or is out of range";
    UnclosedDelimiter = "P0106", "a bracket was opened and never closed";
}
