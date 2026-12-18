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
    // P00xx: the project file (portolan.toml).
    BadConfig = "P0001", "a project file (portolan.toml or the scan baseline) is missing, malformed, or has a missing, unknown or mistyped key";
    // P01xx: syntax.
    UnexpectedToken = "P0101", "the parser expected something else here";
    UnterminatedString = "P0102", "a string has no closing quote on its line";
    UnexpectedCharacter = "P0103", "a character the language does not use";
    MissingPackage = "P0104", "a .ports file must start with `package name@version;`";
    BadNumber = "P0105", "a number literal has an unknown suffix or is out of range";
    UnclosedDelimiter = "P0106", "a bracket was opened and never closed";
    // P02xx: declarations (names, types, classes, requirements, telemetry).
    UnclassifiedLeaf = "P0201", "every leaf value needs a privacy class; there is no default";
    UnknownType = "P0202", "a type name that is not declared or imported";
    ErrorNotEnum = "P0203", "an operation's error type must be an enum";
    BadAnnotation = "P0204", "an unknown annotation, one in the wrong place, or bad arguments";
    UnknownParam = "P0205", "a requirement names a parameter the operation does not have";
    ErrorVariantClass = "P0206", "each error variant must be exactly one of @retryable or @final";
    BadMetricKind = "P0207", "a metric kind other than counter, updown, gauge or histogram";
    LabelNotEnum = "P0208", "a metric label must be an enum, so its cardinality is bounded";
    ClassNotAllowedInTelemetry = "P0209", "a value of this privacy class may not enter telemetry";
    CardinalityOverBudget = "P0210", "a metric's label combinations exceed the series budget";
    UnknownAttribute = "P0211", "a span or log attribute that names no declared field";
    SpanNamesUnknownOp = "P0212", "a `port.<port>.<op>` span names an operation that does not exist";
    BadProbe = "P0213", "a health probe must call a read-only operation of the same port";
    MissingSuite = "P0214", "every port needs a contract suite";
    MissingObserve = "P0215", "every port needs an observe declaration, even an empty one";
    BadSuite = "P0216", "a suite needs `runner` and `manifest`";
    DuplicateDefinition = "P0217", "the same name is declared twice";
    UnknownPort = "P0218", "an adapter implements a port or version that is not declared";
    AdapterMissingEntry = "P0219", "an adapter is missing `lang`, `module` or `vendor`";
    BadFact = "P0220", "an adapter's facts do not match the facts its port declares";
    SecretNotSecretClass = "P0221", "an adapter secret must be @class(secret)";
    UnknownImport = "P0222", "a `use` names a package or type that does not exist";
    BadRulePath = "P0223", "a rule path starts with an unknown root";
    BadPattern = "P0224", "a @pattern is not a valid regular expression";
    DuplicateEntry = "P0225", "an entry appears twice where it may appear once";
    // P03xx: profiles.
    ProfileSyntax = "P0301", "a profile is not valid TOML";
    MissingKey = "P0302", "a required profile key is missing; there are no defaults";
    UnknownKey = "P0303", "a profile key that nothing declares (a typo is an error, not ignored)";
    WrongType = "P0304", "a profile value has the wrong type";
    RefinementViolated = "P0305", "a profile value breaks a declared length, range or pattern";
    Placeholder = "P0306", "a placeholder or shell default where a real value is required";
    BadAdapter = "P0307", "a binding names an adapter that does not implement the port";
    BadSecrets = "P0308", "a binding must name each adapter secret exactly once";
    LoosenedRequirement = "P0309", "a profile may tighten an operation's requirements, never loosen them";
    BadMembers = "P0310", "composite members must be other adapters of the same port";
    NotReady = "P0311", "a binding's adapter is not ready and has no unexpired provisional record";
    RuleViolated = "P0312", "a profile breaks one of the declared profile rules";
    PortNotBound = "P0313", "a declared port is not bound by the profile";
    ValueReused = "P0314", "a deployment value of one profile appears in another";
    UnknownHideable = "P0315", "a privacy hide override names a type that is not @hideable";
    // P04xx: source scanning.
    VendorOutsideAdapter = "P0401", "a vendor's import, identifier or host appears outside the adapter modules declaring that vendor";
    DeploymentLiteral = "P0402", "a deployment value from a profile is written as a literal in source code";
    ForbiddenPath = "P0403", "a forbidden module path is used outside the directories allowed to use it";
    StaleBaseline = "P0404", "a baseline entry allows more sites than remain; lower it";
    UnparsedSource = "P0405", "a scanned source file does not parse, so it cannot be checked";
    // P05xx: generated and rendered outputs.
    OutputDrift = "P0501", "a generated or rendered file differs from what its sources produce";
    BadRenderSpec = "P0502", "a render spec names an unknown profile, path, format or source, or asks for keys mode outside TOML";
    ShellDefault = "P0503", "a rendered value contains `${...}`; a missing value must fail, never fall back";
    // P06xx: suites and adapter coverage.
    PortWithoutAdapter = "P0601", "a declared port has no adapter";
    BadManifest = "P0602", "a suite manifest is missing or is not `{\"cases\": [...]}` JSON";
    MissingCase = "P0603", "a declared requirement has no case in the port's suite";
    UnbackedCase = "P0604", "a suite case backs no declared requirement";
    MissingModule = "P0605", "an adapter's module path does not exist";
}
