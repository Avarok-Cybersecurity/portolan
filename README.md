# portolan

Portolan charts described every port: what it offered and how to enter it. **portolan** does the
same for the seams between an application and the services it runs on.

You declare each seam as a **port**: a set of typed functions with typed errors, the guarantees
each function makes (idempotency, ordering, durability, timeouts), the privacy class of every
field, and the telemetry the port must emit. Each concrete service is an **adapter** that
implements a port. A **profile** (plain TOML) states one environment completely: which adapter
backs each port, with which parameters, secret names and service-level objectives.

portolan then checks that the code and the environments agree with those declarations:

- declarations parse, resolve and type-check, and every leaf field carries a privacy class;
- every profile binds every port to an adapter that implements it, with valid parameters, and
  satisfies the project's profile rules;
- vendor imports, vendor identifiers and vendor hostnames appear only inside the adapter modules
  that declare that vendor;
- deployment values (hosts, keys, identifiers) are never compiled into application code;
- rendered deployment files are up to date with the profiles they come from.

Existing violations can be recorded in a ratchet baseline: new ones fail, fixed ones must be
removed from it. `portolan --self-test` proves each check can fail, against a built-in corpus
with one passing project and one failing edit per diagnostic code.

## Usage

```sh
portolan check                 # declarations, profiles, sources, coverage, generated and rendered files
portolan check --format sarif  # or json; text by default
portolan gen                   # write the profile JSON Schema (gen --check reports drift)
portolan render                # write the deployment files (render --check reports drift)
portolan baseline              # record existing scan findings; counts only go down without --grow
portolan fmt                   # format .ports files (fmt --check reports)
portolan --self-test           # prove this build detects every diagnostic
```

`portolan.toml` at the project root says where everything is; [docs/LANGUAGE.md](docs/LANGUAGE.md)
describes it, the `.ports` language and profiles. [examples/shop](examples/shop) is a complete
project.

## Design

- **A small language, not a programming language.** `.ports` files have no evaluation, no
  functions over values and no imports of code. Profiles stay TOML and are validated against a
  JSON Schema generated from the declarations, so TOML editors offer completion and hover.
- **A pure core.** Every library crate builds for `wasm32-unknown-unknown` and performs no I/O.
  File access, process spawning and output live in `portolan-cli`, behind traits.
- **Errors at your source.** Every diagnostic has a code, a span in the file you wrote and, where
  one exists, a fix hint. No diagnostic points at generated output.

## Status

Early development. See [docs/PROGRESS.md](docs/PROGRESS.md) for what exists and the evidence for
each milestone.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. Unless you explicitly state otherwise, any
contribution intentionally submitted for inclusion in this work, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or conditions.
