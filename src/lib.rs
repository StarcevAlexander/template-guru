//! Go text/template-style rendering for Rust: `{{pipeline}}` actions with
//! the dot, field paths and variables, `if`/`range`/`with`/`define`/
//! `template` blocks with `else`, pipelines with `|` chaining, builtin
//! functions (`upper`, `lower`, `len`, `printf`, `join`) and user
//! functions/globals. Zero dependencies.
//!
//! ```rust,ignore
//! use template_guru::{Engine, Value};
//!
//! let mut engine = Engine::new();
//! let nodes = template_guru::parse("Hello {{.name}}! {{range .items}}[{{.}}]{{end}}").unwrap();
//! let context = Value::map([
//!     ("name", Value::String("world".to_string())),
//!     ("items", Value::list([Value::Int(1), Value::Int(2)])),
//! ]);
//! assert_eq!(engine.render(&nodes, &context), "Hello world! [1][2]");
//! ```

pub mod exec;
pub mod parser;
pub mod value;

pub use exec::Engine;
pub use parser::{Node, TemplateError, parse};
pub use value::Value;
