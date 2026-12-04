# template-guru

**Go text/template-style rendering for Rust** — `{{pipeline}}` actions with the dot, field paths and variables, `if`/`range`/`with`/`define`/`template` blocks with `else`, pipelines with `|` chaining, builtin functions and user functions/globals. Zero dependencies.

## Install

```toml
[dependencies]
template-guru = "0.1"
```

## Render

```rust,ignore
use template_guru::{parse, Engine, Value};

let mut engine = Engine::new();
let nodes = parse("Hello {{.name}}! {{range .items}}[{{.}}]{{end}}").unwrap();
let context = Value::map([
    ("name", Value::String("world".to_string())),
    ("items", Value::list([Value::Int(1), Value::Int(2)])),
]);
assert_eq!(engine.render(&nodes, &context), "Hello world! [1][2]");
```

## What is covered

- **Actions**: `{{pipeline}}` prints with the dot, `.field.paths`, `$variables`, string/number/bool literals, parenthesized pipelines and `|` chaining.
- **Blocks**: `if`/`else`, `range` with `$var` and `else`, `with` shadowing, `{{define "name"}}` + `{{template "name" .}}`, `else` on all block kinds.
- **Functions**: builtin `upper`, `lower`, `len`, `printf`, `join`; user `function(name, fn)` and named `global`s.
- **Errors**: unclosed actions, stray `{{end}}`/`{{else}}` and bad actions are typed `TemplateError`s.
