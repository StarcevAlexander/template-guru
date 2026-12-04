//! Template values: the JSON-like data model for contexts.
use std::collections::BTreeMap;
use std::fmt;

/// A template value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// `null`
    Null,
    /// Boolean.
    Bool(bool),
    /// Integer number.
    Int(i64),
    /// Floating-point number.
    Float(f64),
    /// String.
    String(String),
    /// Ordered list of values.
    List(Vec<Value>),
    /// Field map, keyed by name.
    Map(BTreeMap<String, Value>),
}

impl Value {
    /// The truthiness used by `if`: only `false`, `0`, `""`, empty list,
    /// empty map and null are falsy (Go semantics).
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(flag) => *flag,
            Value::Int(value) => *value != 0,
            Value::Float(value) => *value != 0.0,
            Value::String(text) => !text.is_empty(),
            Value::List(list) => !list.is_empty(),
            Value::Map(map) => !map.is_empty(),
        }
    }

    /// The field value by name (maps only).
    pub fn field(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Map(map) => map.get(name),
            _ => None,
        }
    }

    /// The element by index (lists only).
    pub fn index(&self, index: usize) -> Option<&Value> {
        match self {
            Value::List(list) => list.get(index),
            _ => None,
        }
    }

    /// The rendered string used by text output (`{{.}}`).
    pub fn to_display(&self) -> String {
        match self {
            Value::Null => "<no value>".to_string(),
            Value::Bool(flag) => flag.to_string(),
            Value::Int(value) => value.to_string(),
            Value::Float(value) => {
                if value.fract() == 0.0 && value.abs() < 1e15 {
                    format!("{value:.0}")
                } else {
                    value.to_string()
                }
            }
            Value::String(text) => text.clone(),
            Value::List(list) => {
                let items: Vec<String> = list.iter().map(Value::to_display).collect();
                format!("[{}]", items.join(" "))
            }
            Value::Map(map) => {
                let items: Vec<String> = map
                    .iter()
                    .map(|(key, value)| format!("{key}:{}", value.to_display()))
                    .collect();
                format!("map[{}]", items.join(" "))
            }
        }
    }

    /// Builds a map from `name → value` pairs.
    pub fn map(pairs: impl IntoIterator<Item = (&'static str, Value)>) -> Self {
        Value::Map(
            pairs
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    /// Builds a list of values.
    pub fn list(items: impl IntoIterator<Item = Value>) -> Self {
        Value::List(items.into_iter().collect())
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_display())
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::String(value.to_string())
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Value::Int(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}
