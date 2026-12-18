# Progress

Each milestone records what was built and the evidence that it works: the tests, the negative
controls (a deliberate break that must turn the check red, then a restore that must turn it green
again), and the CI run.

## T0: repository, licence, CI skeleton, fuzz harness

**Built**
- Cargo workspace (`crates/*`), edition 2024, toolchain pinned in `rust-toolchain.toml` (CI reads
  the version from that file only).
- Dual licence: `LICENSE-MIT`, `LICENSE-APACHE`.
- `portolan-syntax`: the token set and a total, lossless lexer (errors are tokens; every byte is
  covered exactly once).
- `portolan-cli`: the `portolan` binary (`--version` only so far).
- `fuzz/`: a cargo-fuzz harness with a `lex` target asserting losslessness.
- CI (`.github/workflows/ci.yml`): `cargo fmt --check`; `clippy --all-targets -D warnings`;
  `cargo test`; a `wasm32-unknown-unknown` build of every crate except the CLI; 60 s of fuzzing
  per target on nightly.

**Evidence**
- 7 lexer tests, two of them property tests (lossless and contiguous for any input).
- Negative control: making the lexer drop whitespace tokens turns both property tests red;
  restoring the file (checked byte-identical with `cmp`) turns them green.
- Local fuzz run: 2.27 million executions in 21 s, no failure.
- CI: [run 50317480005](https://github.com/Avarok-Cybersecurity/portolan/actions/runs/50317480005), green on the first run (fuzz: 1.75 million executions in 61 s).

## T1: syntax, parser, formatter, diagnostics

**Built** (`portolan-syntax`, no dependencies, wasm-clean)
- The full grammar of `docs/LANGUAGE.md`: packages, `use`, type aliases, records, enums with
  payload variants, ports (operations and hooks with annotations, `facts`, `semantics`,
  `observe` with metric/saturation/span/log signals and OTel name alternation, `health`, `suite`),
  adapters (including adapters implementing several ports), `profile sections` and `profile
  rules` with a non-Turing expression language.
- A recursive-descent parser with error recovery at item and member level: one pass reports every
  problem, and a broken member does not lose the members after it.
- Diagnostics with stable codes (`P0101`-`P0106` so far, in one table: `codes.rs`), a primary span
  in the user's file, related spans and fix hints; rendered in the familiar compiler layout. A
  missing token at a line end is reported just after the previous token; an unclosed `{` names
  where it was opened.
- A conservative formatter (`portolan fmt [--check]`): keeps line breaks and comments, normalises
  indentation, spacing and blank lines, refuses files with syntax errors.

**Evidence**
- 22 tests in `portolan-syntax` (lexer 7, parser 8, formatter 7), including property tests:
  generated valid sources parse cleanly, format idempotently and keep every significant token;
  the parser never panics on arbitrary text or on `.ports`-shaped noise.
- Negative control: inverting the formatter's default spacing rule turns 4 formatter tests red
  (idempotence and token preservation among them); the restored file (`cmp`-identical) is green.
- Fuzzing: a second target, `parse_fmt` (parse; when clean, format twice and require
  idempotence): 2.59 million executions in 61 s locally, no failure. CI fuzzes both targets.
- CI: [run 50319164589](https://github.com/Avarok-Cybersecurity/portolan/actions/runs/50319164589), green on the first run.
- CLI: `fmt --check` exits 1 and names the file; `fmt` rewrites; a syntax error exits 1 with the
  rendered diagnostic.

## T2: model, checker, JSON Schema

**Built**
- `portolan-model`: name resolution across packages (`use`), types, privacy-class propagation
  (explicit, from an alias, from a collection's element; an unclassified leaf is an error),
  operation requirements, error-enum discipline, telemetry rules (metric labels must be bounded
  enums, with a cardinality budget from `portolan.toml`; `content`/`secret` never enter
  telemetry; `personal`/`host` only in spans and logs and only for `@hideable` types, which is
  how operators keep or hide identifiers per profile), adapters (including adapters that
  implement several ports, so one host type can serve two ports), facts, sections and rules.
  Codes `P0201`-`P0225`.
- `portolan-check`: profiles parsed with spans; schema validation against the declarations
  (missing and unknown keys, types, refinements, placeholders and shell defaults); bindings
  (adapter implements the port, params, every secret named exactly once, SLO shape, tightening
  only, composite members, `shares` for multi-port adapters, readiness or unexpired provisional
  record); a non-Turing interpreter for `profile rules`; `require every port`; `distinct values`
  across profiles; coverage (every port has an adapter, every adapter module exists, suite
  manifests match the declared requirements in both directions). Codes `P0301`-`P0315`,
  `P0601`-`P0605`.
- `portolan-gen`: the profile JSON Schema (draft 2020-12), one closed alternative per adapter,
  with docs carried into descriptions.
- `portolan-project`: the `check` and `gen` pipelines, pure over a `SourceTree` trait (the CLI
  implements it over the filesystem, tests over memory); `portolan.toml` (every key required,
  `P0001`); generated-file drift reported against the project file, never the output (`P0501`);
  text, JSON and SARIF reports.
- CLI: `portolan check [--format text|json|sarif] [--today]`, `portolan gen [--check]`.
- `examples/shop`: four ports, seven adapters, two profiles, suite manifests; CI checks it.

**Evidence**
- 77 tests across the workspace. Every declaration and profile code has a test that applies one
  edit to the passing example and asserts that exactly that code fires; each edit asserts it
  applied, so a stale pattern cannot pass vacuously.
- Schema agreement: the example profiles validate against the generated schema with an
  independent validator (`jsonschema`), and 11 structural mutations the checker refuses are
  refused by the schema too. The committed schema must equal the generated one.
- Negative controls on the implementation: forcing every binding "ready" turns the readiness
  test red; making `implies` always true turns the rules test red; each restore was verified
  byte-identical (`cmp`) and turned green. A pattern that failed to apply was reported as
  "applied: NO", not as a pass.
- Gate-level control through the binary: hand-editing one value in the generated schema makes
  `gen --check` exit 1 with a diagnostic at `portolan.toml`; regenerating makes it exit 0.

**Deviation, recorded:** the OTel semantic-convention YAML output listed for T2 in the design is
deferred to T5 (code generation), where the instrumentation wrappers that emit those signals are
generated from the same metric declarations.
