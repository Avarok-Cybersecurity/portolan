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

- CI: [run 50322397012](https://github.com/Avarok-Cybersecurity/portolan/actions/runs/50322397012), green on the first run.

**Deviation, recorded:** the OTel semantic-convention YAML output listed for T2 in the design is
deferred to T5 (code generation), where the instrumentation wrappers that emit those signals are
generated from the same metric declarations.

## T3: scanners, baselines, self-test

**Built**
- `portolan-scan`: Rust sources through `syn` (with exact byte spans from `proc-macro2`), and
  TypeScript/JavaScript through `oxc` (imports, re-exports, dynamic `import()`, `require`,
  string and template literals, identifiers). Both build for wasm32-unknown-unknown. Rules:
  vendor names outside the vendor's adapters (`P0401`), deployment values as literals
  (`P0402`), forbidden module paths (`P0403`), unparsable sources failing closed (`P0405`).
- Baselines, counted per (code, file, value): new sites fail; a count higher than what
  remains is stale and fails (`P0404`); `portolan baseline` writes only shrinking changes
  unless given `--grow`.
- Every malformed number literal is now `P0105`, not only package versions (the code's summary
  promised this; the self-test found the gap).
- `portolan-selftest` and `portolan --self-test`: the example project, embedded, must check
  clean, and one edit of it per diagnostic code must make that code fire, for all 58 codes.
  CI runs the self-test on the built binary.
- Dogfood: portolan scans its own crates, and `std::fs`, `std::process`, `std::net` and
  `std::env` are forbidden outside the CLI.
- `check` also verifies that every adapter's vendor is described in `portolan.toml`.

**Evidence**
- CI: [run 50325021689](https://github.com/Avarok-Cybersecurity/portolan/actions/runs/50325021689), green on the first run.
- 95 tests. Scanner tests pair each rule with a case where it must stay silent (the vendor's
  own adapter, a sibling directory with a similar name, doc comments, test modules, a value
  that only shares a prefix) and assert the exact text each span covers.
- Negative controls, each verified applied and restored with `cmp`:
  - scanning `#[cfg(test)]` items, scanning attributes, ignoring macro bodies: the macro and
    comments test turns red (three controls);
  - matching adapter modules by string prefix instead of directory: the vendor test turns red;
  - dropping `require()` sources: the TypeScript test turns red;
  - planting `std::fs` in `portolan-gen`: dogfood fails, naming the file;
  - disabling the forbidden-path rule: `portolan --self-test` prints
    `FAIL NotDetected(ForbiddenPath, [])` and exits 1.
- End to end on a copy of the example: a vendor import, a deployment literal and a forbidden
  call each fail `check`; `baseline` refuses them without `--grow`; with `--grow` they pass;
  deleting one site makes its entry stale (`P0404` pointing at its line in the baseline).

## T4: rendering

**Built**
- `portolan-render`: `[[render]]` specs map output keys to profile paths or to
  `union(provides.<key>)` across the adapters a profile binds, with `{path}` placeholders filled
  from the profile (the CSP connect list is the worked example). Whole files in TOML, JSON or
  YAML; keys mode rewrites only the owned keys of a hand-written TOML file through `toml_edit`,
  keeping everything else and each replaced value's comment.
- `portolan render` and `render --check`; `check` includes render drift. Drift is reported at
  the render entry, or at the one key mapping, in `portolan.toml`.
- Refusals: `${...}` in any rendered value (`P0503`); unknown profiles, paths and sources, and
  keys mode outside TOML (`P0502`). The YAML writer quotes keys YAML 1.1 would read as
  booleans, nulls or numbers (`on`, `no`, `443`).
- The example renders `deploy/production.json`, `deploy/compose.production.yaml` and the owned
  vars of a hand-written `deploy/wrangler.toml`. The self-test covers all 60 codes.

**Evidence**
- CI: [run 50326013625](https://github.com/Avarok-Cybersecurity/portolan/actions/runs/50326013625), green on the first run.
- 6 render tests over the example, including the design's own check: hand-editing a rendered key
  fails `render --check`, pointing at that key's mapping line. One profile change (the apex)
  is reported in all four outputs that use it, and in no others.
- Negative controls, each verified applied and restored with `cmp`:
  - not comparing owned keys: two render tests turn red;
  - dropping a replaced value's comment: the idempotence and keys-mode tests turn red;
  - not refusing `${...}`: `--self-test` reports `NotDetected(ShellDefault)` and exits 1;
  - not quoting ambiguous YAML keys: the writer's unit test turns red;
  - not comparing whole files: two render tests turn red.

## C1 support (2026-12-18)

What adopting portolan in its first real project needed, and nothing more:

- `planned;` adapters: declared before their module exists, bindable only with a dated
  `planned` readiness record, never confused with built ones (`P0311` both ways).
- `scan.exclude` globs, pruned during the walk, so `node_modules` and `target` are never read.
- `scan.vendors` may name a JSON registry file, the single source a project's other tools can
  read too.
- Render sources `text()`, `join()`, `json()` and `format()`, for files whose values are all
  strings (Worker vars).
- `shares` may name a composite binding that has the adapter as a member: a relay chain whose
  first member also serves the edge.

Defects the adoption found, each with a test that fails without its fix:

- A lone Rust path segment (`m[stripe]`, a local) was read as an import of the `stripe` crate.
  Only `krate::item` and `::krate` count now; `use` was always caught.
- Keys mode re-inserted an owned key and lost the comment lines above it, even when the value
  was unchanged. Values are now replaced in place.
- A loopback value in a local profile (`localhost`, `127.0.0.1:3478`) made every loopback literal
  in the code a deployment leak. Loopback values name the machine, never a deployment, and are no
  longer deployment literals.

110 tests; the self-test still covers all 60 codes.
