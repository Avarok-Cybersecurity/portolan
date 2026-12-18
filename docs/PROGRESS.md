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
