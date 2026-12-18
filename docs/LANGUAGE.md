# The `.ports` language

A `.ports` file declares **ports** (capabilities, as typed functions), the **adapters** that
implement them, the **sections** every profile must contain, and the **rules** profiles must
satisfy. It is deliberately not a programming language: there is no evaluation, no functions over
values and no imports of code.

## Lexical basics

- `//` comments; `///` doc comments, carried into generated schemas and hover text.
- Identifiers may contain internal hyphens, so port names are kebab-case: `object-store`.
- Numbers may carry a unit suffix: durations `30s`, `15m`, `24h`; sizes `2MiB`.
- Strings are double-quoted, single-line, with backslash escapes.

## Grammar

```
file        = "package" qname "@" INT ";" item* ;
item        = use | type | record | enum | port | adapter | sections | rules ;
use         = "use" qname "." "{" ident ("," ident)* "}" ";" ;
type        = "type" Ident "=" typeref ";" ;
record      = "record" Ident "{" (field ",")* "}" ;
enum        = "enum" Ident "{" (Ident ("{" (field ",")* "}")? anno* ",")* "}" ;
field       = ident ":" typeref ;
typeref     = ident ("<" typeref ("," typeref)* ">")? anno* ;
anno        = "@" ident ("(" arg ("," arg)* ")")? ;
arg         = (ident ":")? value ;           // positional values after a named one belong to it
value       = STRING | NUMBER | ident | ident "(" values ")" | "[" values "]"
            | value ".." value | ("<" | "<=" | ">" | ">=" | "==" | "!=") value ;

port        = "port" ident "@" INT anno* "{" port_item* "}" ;
port_item   = anno* ("fn" | "hook") ident "(" (field ",")* ")" ("->" typeref)? ("!" Ident)? ";"
            | "facts" "{" (field ",")* "}"
            | "semantics" "{" (ident ":" free-text ";")* "}"
            | "observe" "{" signal* "}"
            | "health" "{" ("probe" ":" value ";" | "degraded_when" ":" expr ";")* "}"
            | "suite" STRING "{" (ident ":" value ",")* "}" ;
signal      = ("metric" | "saturation") otel ":" kind "<" unit ">" ("{" (field ",")* "}")? ";"
            | "span" otel ("attrs" "[" otel ("," otel)* "]")? ";"
            | "log" otel ("fields" "[" otel ("," otel)* "]")? ";" ;
otel        = ident ("." (ident | "{" ident ("," ident)* "}"))* ;

adapter     = "adapter" ident "implements" ident "@" INT ("," ident "@" INT)* anno* "{" a_item* "}" ;
a_item      = "lang" ":" ident ";" | "module" ":" STRING ";" | "vendor" ":" ident ";"
            | "params" "{" (field ",")* "}" | "secrets" "{" (IDENT anno* ",")* "}"
            | ("facts" | "provides") "{" (ident "=" value (","|";"))* "}"
            | "members" ";" | "planned" ";" ;

sections    = "profile" "sections" "{" (field ",")* "}" ;
rules       = "profile" "rules" "{" rule* "}" ;
rule        = "require" "every" "port" ";" | "distinct" "values" ";" | expr ";" ;
expr        = or ("implies" expr)? ;
or          = and ("or" and)* ;   and = not ("and" not)* ;   not = "not" not | atom ;
atom        = "(" expr ")" | operand (cmp operand | "in" "[" values "]")? ;
operand     = ident ("." ident)* | NUMBER | STRING ;
```

An adapter may implement several ports when one host or service provides all of them (for
example, one relay host type serving two protocols). It then satisfies each port's contract
separately, and a profile binds it once per port.

## Types and annotations

Primitives: `bool u8 u16 u32 u64 i64 f64 string bytes duration`. Collections: `list<T>`,
`option<T>`, `map<K, V>`, `stream<T>`. Named types: `type` aliases, `record`s and `enum`s
(variants may carry fields).

| Annotation | Where | Meaning |
|---|---|---|
| `@class(c)` | any type use | the privacy class: `secret content personal id host count enum`. **Required on every leaf**; an alias carries its class to its uses, and an enum without payloads is `enum` by nature |
| `@len(a..b)` `@range(a..b)` `@pattern("re")` `@unit("By")` | any type use | refinements, checked in profiles and emitted into the JSON Schema |
| `@deployment` | any type use | an environment-specific value: never compiled into code, and distinct between profiles |
| `@shared` | any type use | exempt from `distinct values`: the same value may appear in several profiles |
| `@optional` | adapter secrets | a profile may list it as `{ name = "…", required = false }` |
| `@hideable` | type aliases | an identifier operators may hide from telemetry per profile (`[privacy] hide`); such personal or host values may appear in spans and logs, never in metrics |
| `@retryable` / `@final` | error variants | exactly one is required on every variant of an error enum |
| `@idempotent(by: p, …)` `@ordering(per: p \| actor \| none)` `@durability(ack: durable \| eventual(<=d))` `@timeout(d)` `@delivery(at_least_once \| at_most_once \| exactly_once)` `@readonly` | operations | requirements; each needs a case `<op>.<requirement>` in the port's suite |
| `@fails_closed` | ports | Down means refuse; needs a `fails_closed` suite case |
| `@static` | ports | configuration-only; exempt from rules that require SLOs |

Every port needs an `observe` block (empty is allowed: the shared duration, active and health
family is implied) and a `suite` whose manifest (`{"cases": [...]}`) lists exactly the cases its
requirements and `semantics` rules imply.

## Profiles

A profile is TOML: `profile = 1`, `name`, one table per declared section, `[ports.<port>]` per
binding, and optionally `[privacy] hide = { <hideable type> = true }`.

```toml
[ports.object-store]
adapter = "s3"                       # an adapter that implements the port
criticality = "critical"             # critical | degradable | optional
params = { region = "eu-west-1", bucket = "shop-production-objects" }
secrets = ["S3_ACCESS_KEY", "S3_SECRET_KEY"]   # names only, each exactly once
slo = { objective = 0.9999, window = "30d", indicator = "operation.success_ratio" }
require = { put = { timeout = "10s" } }        # may tighten, never loosen
readiness = { state = "provisional", expires = 2027-06-30 }

[ports.edge]
adapter = "vps-relay"
shares = "relay"     # same adapter as [ports.relay], or a member of its composite: stated there
criticality = "optional"
```

Enum values are written in snake case (`PairingShard` becomes `pairing_shard`). A binding is
accepted only if its adapter is recorded ready for the port, or carries an unexpired provisional
readiness record. An adapter declared `planned;` has no module yet, so its module path is not
checked; a profile may bind it only with `readiness = { state = "planned", expires = … }`, and a
built adapter can never be bound as planned. `profile rules` are evaluated per binding when they mention `binding`,
`adapter` or `port`, and once per profile otherwise.

## The project file

`portolan.toml` at the project root says where everything is. Every key is required; empty
lists are written out, so nothing is on or off by default.

```toml
[project]
ports = ["ports"]                       # directories of .ports files
profiles = ["profiles"]                 # directories of profile .toml files
schema = "gen/profile.schema.json"      # where `portolan gen` writes the profile schema
max_series_per_metric = 100             # the label cardinality budget

[scan]
roots = ["src", "web"]                  # sources scanned (.rs .ts .tsx .js .jsx .mjs .cjs .mts .cts)
exclude = ["**/node_modules", "**/*.test.ts"]   # never read; `*` is one segment, `**` any number
baseline = ".portolan/baseline.json"    # pre-existing findings, counted per (code, file, value)
vendors = "vendors.json"                # the vendor registry: a JSON file, or inline tables below
forbid = [{ path = "std::process", allowed_in = ["crates/cli"] }]
```

The vendor registry has one entry per vendor an adapter declares. In a file:

```json
{ "aws": { "imports": ["aws_sdk_s3", "@aws-sdk/"], "hosts": ["amazonaws.com"], "identifiers": [] } }
```

or inline, as `[scan.vendors.aws]` with the same three keys. `imports` are crate paths and
package specifiers (a trailing `/` is a prefix), `hosts` match a literal naming the host or a
subdomain of it, and `identifiers` are names only the vendor's SDK defines. Every key is
required.

The scanner reports a vendor's imports, hosts and identifiers outside the adapter modules that
declare `vendor: <name>` (`P0401`), any deployment value from a profile written as a literal,
even inside an adapter, loopback values excepted (`P0402`), and forbidden paths outside their allowed directories
(`P0403`). Test-only items (`#[cfg(test)]`, `#[test]`) and attributes, doc comments included,
are not scanned. A file that does not parse fails (`P0405`) and can never be baselined.

`portolan baseline` records today's findings. It refuses to add entries or raise counts unless
given `--grow`, and `check` reports an entry whose count is higher than the findings that remain
(`P0404`), so a baseline only shrinks.

## Rendering

Each `[[render]]` entry renders one file from one profile. Every key is required.

```toml
[[render]]
profile = "production"
file = "deploy/wrangler.toml"
format = "toml"        # toml | json | yaml
mode = "keys"          # file: portolan writes the whole file; keys: only these keys, in place
[render.keys]
"env.production.vars.APEX" = "environment.apex"                        # a profile path
"env.production.vars.CSP_CONNECT" = "union(provides.csp_connect)"      # a list
"csp.connect_src" = 'union(provides.csp_connect, " ")'                 # joined into one string
"vars.PUBLIC_ORIGIN" = 'format("https://{environment.apex}")'          # a string with scalars filled in
"vars.INDEXED" = "text(environment.indexed)"                           # a scalar as text: "true"
"vars.RELAY_HOSTS" = 'join(ports.relay.params.hosts, ",")'             # a list of scalars as text
"vars.PRIVACY_HIDE" = "json(privacy.hide)"                             # any value as JSON text
```

`text`, `join`, `json` and `format` exist for files whose values are all strings, such as
Worker vars.

`union(provides.<key>)` collects that `provides` entry from every adapter the profile binds
(composite members included), fills `{path}` placeholders from the profile, and sorts and
de-duplicates the result. Keys mode edits TOML only and keeps everything it does not own,
comments included. A value containing `${...}` is refused (`P0503`): a missing value must fail
where it is read, never fall back. `check` and `render --check` report a rendered file that
differs from its profile at the render entry or key mapping in `portolan.toml` (`P0501`).
