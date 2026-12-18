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
- CLI: `fmt --check` exits 1 and names the file; `fmt` rewrites; a syntax error exits 1 with the
  rendered diagnostic.
