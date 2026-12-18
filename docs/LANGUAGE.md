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
            | "members" ";" ;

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
