//! Pipeline evaluation: resolves the dot, variables, field access,
//! parenthesized groups and builtin/registered functions.
use crate::parser::Node;
use crate::value::Value;
use std::collections::BTreeMap;

/// Builtin function signature: takes evaluated arguments, returns a value.
pub type Func = fn(&[Value]) -> Value;

/// The execution context: the dot plus named variables.
pub struct Scope<'a> {
    dot: Value,
    variables: BTreeMap<String, Value>,
    functions: &'a BTreeMap<String, Func>,
    globals: &'a BTreeMap<String, Value>,
    defines: &'a BTreeMap<String, Vec<Node>>,
}

impl<'a> Scope<'a> {
    fn child(&self, dot: Value, variables: BTreeMap<String, Value>) -> Scope<'a> {
        Scope {
            dot,
            variables,
            functions: self.functions,
            globals: self.globals,
            defines: self.defines,
        }
    }
}

/// Renders parsed nodes into text.
pub struct Engine {
    functions: BTreeMap<String, Func>,
    globals: BTreeMap<String, Value>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// A fresh engine with the builtin function set.
    pub fn new() -> Self {
        let mut functions: BTreeMap<String, Func> = BTreeMap::new();
        functions.insert("upper".to_string(), |args: &[Value]| {
            Value::String(
                args.first()
                    .map(|v| v.to_display().to_uppercase())
                    .unwrap_or_default(),
            )
        });
        functions.insert("lower".to_string(), |args: &[Value]| {
            Value::String(
                args.first()
                    .map(|v| v.to_display().to_lowercase())
                    .unwrap_or_default(),
            )
        });
        functions.insert("len".to_string(), |args: &[Value]| {
            let length = args
                .first()
                .map(|value| match value {
                    Value::String(text) => text.chars().count() as i64,
                    Value::List(list) => list.len() as i64,
                    Value::Map(map) => map.len() as i64,
                    _ => 0,
                })
                .unwrap_or(0);
            Value::Int(length)
        });
        functions.insert("printf".to_string(), |args: &[Value]| {
            let format = args.first().map(|v| v.to_display()).unwrap_or_default();
            let mut out = format.clone();
            for argument in args.iter().skip(1) {
                out.push(' ');
                out.push_str(&argument.to_display());
            }
            Value::String(out)
        });
        functions.insert("first".to_string(), |args: &[Value]| {
            args.first()
                .and_then(|value| match value {
                    Value::List(list) => list.first().cloned(),
                    Value::String(text) => {
                        text.chars().next().map(|c| Value::String(c.to_string()))
                    }
                    _ => None,
                })
                .unwrap_or(Value::Null)
        });
        functions.insert("last".to_string(), |args: &[Value]| {
            args.first()
                .and_then(|value| match value {
                    Value::List(list) => list.last().cloned(),
                    Value::String(text) => {
                        text.chars().last().map(|c| Value::String(c.to_string()))
                    }
                    _ => None,
                })
                .unwrap_or(Value::Null)
        });
        functions.insert("trim".to_string(), |args: &[Value]| {
            Value::String(
                args.first()
                    .map(|v| v.to_display().trim().to_string())
                    .unwrap_or_default(),
            )
        });
        functions.insert("escape".to_string(), |args: &[Value]| {
            Value::String(
                args.first()
                    .map(|v| {
                        v.to_display()
                            .replace('&', "&amp;")
                            .replace('<', "&lt;")
                            .replace('>', "&gt;")
                            .replace('"', "&quot;")
                    })
                    .unwrap_or_default(),
            )
        });
        functions.insert("join".to_string(), |args: &[Value]| {
            let separator = args.first().map(|v| v.to_display()).unwrap_or_default();
            let items = args.get(1).map(|value| match value {
                Value::List(list) => list
                    .iter()
                    .map(Value::to_display)
                    .collect::<Vec<_>>()
                    .join(&separator),
                other => other.to_display(),
            });
            Value::String(items.unwrap_or_default())
        });
        Self {
            functions,
            globals: BTreeMap::new(),
        }
    }

    /// Registers a named function callable from pipelines.
    pub fn function(&mut self, name: &str, function: Func) -> &mut Self {
        self.functions.insert(name.to_string(), function);
        self
    }

    /// Registers a named global value.
    pub fn global(&mut self, name: &str, value: Value) -> &mut Self {
        self.globals.insert(name.to_string(), value);
        self
    }

    /// Renders parsed nodes with the given context.
    pub fn render(&self, nodes: &[Node], context: &Value) -> String {
        let mut defines = BTreeMap::new();
        collect_defines(nodes, &mut defines);
        let scope = Scope {
            dot: context.clone(),
            variables: BTreeMap::new(),
            functions: &self.functions,
            globals: &self.globals,
            defines: &defines,
        };
        let mut out = String::new();
        render_nodes(nodes, &scope, &mut out);
        out
    }
}

fn render_nodes(nodes: &[Node], scope: &Scope, out: &mut String) {
    for node in nodes {
        match node {
            Node::Text(text) => out.push_str(text),
            Node::Print(pipeline) => {
                let value = evaluate(pipeline, scope);
                if value != Value::Null {
                    out.push_str(&value.to_display());
                }
            }
            Node::If {
                condition,
                body,
                else_body,
            } => {
                let value = evaluate(condition, scope);
                if value.is_truthy() {
                    render_nodes(body, scope, out);
                } else if let Some(else_body) = else_body {
                    render_nodes(else_body, scope, out);
                }
            }
            Node::Range {
                pipeline,
                variable,
                body,
                else_body,
            } => {
                let items = evaluate(pipeline, scope);
                let list = match items {
                    Value::List(list) => list,
                    _ => Vec::new(),
                };
                if list.is_empty() {
                    if let Some(else_body) = else_body {
                        render_nodes(else_body, scope, out);
                    }
                    continue;
                }
                for (index, item) in list.iter().enumerate() {
                    let mut variables = scope.variables.clone();
                    if let Some(variable) = variable {
                        variables.insert(variable.clone(), item.clone());
                        variables.insert(format!("{variable}Index"), Value::Int(index as i64));
                    }
                    let inner = scope.child(item.clone(), variables);
                    render_nodes(body, &inner, out);
                }
            }
            Node::With {
                pipeline,
                body,
                else_body,
            } => {
                let value = evaluate(pipeline, scope);
                if value.is_truthy() {
                    let inner = scope.child(value, scope.variables.clone());
                    render_nodes(body, &inner, out);
                } else if let Some(else_body) = else_body {
                    render_nodes(else_body, scope, out);
                }
            }
            Node::Define { .. } => {}
            Node::Template { name, pipeline } => {
                let dot = pipeline
                    .as_ref()
                    .map(|pipeline| evaluate(pipeline, scope))
                    .unwrap_or_else(|| scope.dot.clone());
                let Some(body) = scope.defines.get(name) else {
                    return;
                };
                let inner = scope.child(dot, scope.variables.clone());
                render_nodes(body, &inner, out);
            }
        }
    }
}

fn evaluate(pipeline: &str, scope: &Scope) -> Value {
    let trimmed = pipeline.trim();
    let Some(value) = evaluate_or_none(trimmed, scope) else {
        return Value::Null;
    };
    value
}

fn evaluate_or_none(pipeline: &str, scope: &Scope) -> Option<Value> {
    let mut segments: Vec<&str> = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut segment_start = 0usize;
    for (index, character) in pipeline.char_indices() {
        match quote {
            Some(expected) => {
                if character == expected {
                    quote = None;
                }
            }
            None => match character {
                '"' => quote = Some('"'),
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                '|' if depth == 0 => {
                    segments.push(&pipeline[segment_start..index]);
                    segment_start = index + 1;
                }
                _ => {}
            },
        }
    }
    segments.push(&pipeline[segment_start..]);

    let mut current: Option<Value> = None;
    for (index, segment) in segments.iter().enumerate() {
        let words: Vec<&str> = segment.split_whitespace().collect();
        let is_function = scope
            .functions
            .contains_key(words.first().copied().unwrap_or(""))
            && (index > 0 || words.len() > 1);
        if is_function {
            let function = words.first().copied()?;
            let mut args = Vec::new();
            if let Some(piped) = current.take() {
                args.push(piped);
            }
            for word in words.iter().skip(1) {
                args.push(evaluate_or_none(word, scope)?);
            }
            current = Some(apply_function(function, &args, scope)?);
        } else if index == 0 {
            current = Some(evaluate_segment(segment, scope)?);
        } else {
            return None;
        }
    }
    current
}

/// Оценивает один сегмент пайплайна: точка, поле, переменная, литерал или
/// имя функции без пайпа.
fn evaluate_segment(segment: &str, scope: &Scope) -> Option<Value> {
    let trimmed = segment.trim();
    if trimmed.is_empty() {
        return Some(scope.dot.clone());
    }
    if let Some(inner) = trimmed.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        return evaluate_or_none(inner, scope);
    }
    if let Some(field) = trimmed.strip_prefix('.') {
        return resolve_path(scope.dot.clone(), field);
    }
    if let Some(name) = trimmed.strip_prefix('$') {
        return scope
            .variables
            .get(name)
            .cloned()
            .or_else(|| scope.globals.get(name).cloned());
    }
    if let Some(value) = parse_literal(trimmed) {
        return Some(value);
    }
    scope.globals.get(trimmed).cloned()
}

fn resolve_path(mut value: Value, path: &str) -> Option<Value> {
    if path.is_empty() {
        return Some(value);
    }
    let mut parts: Vec<&str> = path.split('.').collect();
    while let Some(part) = parts.first().copied() {
        let (head, index_text) = match part.split_once('[') {
            Some((head, tail)) => {
                let index = tail.strip_suffix(']')?.parse::<usize>().ok()?;
                (head, Some(index))
            }
            None => (part, None),
        };
        value = value.field(head)?.clone();
        if let Some(index) = index_text {
            value = value.index(index)?.clone();
        }
        parts.remove(0);
    }
    Some(value)
}

fn parse_literal(token: &str) -> Option<Value> {
    if let Some(text) = token.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        return Some(Value::String(text.to_string()));
    }
    if token == "true" {
        return Some(Value::Bool(true));
    }
    if token == "false" {
        return Some(Value::Bool(false));
    }
    if token == "null" {
        return Some(Value::Null);
    }
    if let Ok(number) = token.parse::<i64>() {
        return Some(Value::Int(number));
    }
    token.parse::<f64>().ok().map(Value::Float)
}

fn apply_function(name: &str, args: &[Value], scope: &Scope) -> Option<Value> {
    scope.functions.get(name).map(|function| function(args))
}

/// Собирает все `{{define}}`-блоки дерева в таблицу по имени.
fn collect_defines(nodes: &[Node], defines: &mut BTreeMap<String, Vec<Node>>) {
    for node in nodes {
        match node {
            Node::Define { name, body } => {
                defines.insert(name.clone(), body.clone());
                collect_defines(body, defines);
            }
            Node::If {
                body, else_body, ..
            }
            | Node::Range {
                body, else_body, ..
            }
            | Node::With {
                body, else_body, ..
            } => {
                collect_defines(body, defines);
                if let Some(else_body) = else_body {
                    collect_defines(else_body, defines);
                }
            }
            _ => {}
        }
    }
}
