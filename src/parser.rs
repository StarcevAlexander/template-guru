//! Template text parser: splits the source into literal and action nodes.
use std::fmt;

/// One parsed node of the template body.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// Literal text between actions.
    Text(String),
    /// `{{pipeline}}` — print the pipeline result.
    Print(String),
    /// `{{if pipeline}} ... {{else}} ... {{end}}`.
    If {
        /// The condition pipeline.
        condition: String,
        /// The then-branch body.
        body: Vec<Node>,
        /// The else-branch body, when present.
        else_body: Option<Vec<Node>>,
    },
    /// `{{range $x := pipeline}} ... {{else}} ... {{end}}`.
    Range {
        /// The iteration pipeline.
        pipeline: String,
        /// Optional loop variable name.
        variable: Option<String>,
        /// The body per element.
        body: Vec<Node>,
        /// The body for empty collections.
        else_body: Option<Vec<Node>>,
    },
    /// `{{with pipeline}} ... {{else}} ... {{end}}` — shadow the dot.
    With {
        /// The pipeline whose value replaces the dot.
        pipeline: String,
        /// The body with the shadowed dot.
        body: Vec<Node>,
        /// The else-branch body, when present.
        else_body: Option<Vec<Node>>,
    },
    /// `{{define "name"}} ... {{end}}` — named block for `template`.
    Define {
        /// The block name.
        name: String,
        /// The block body.
        body: Vec<Node>,
    },
    /// `{{template "name" pipeline?}}` — include a defined block.
    Template {
        /// The block name.
        name: String,
        /// The pipeline whose value becomes the block's dot.
        pipeline: Option<String>,
    },
}

/// Errors produced while parsing template text.
#[derive(Debug, Clone, PartialEq)]
pub enum TemplateError {
    /// An `{{end}}` or `{{else}}` appeared without a matching opener.
    UnexpectedEnd {
        /// The rejected action.
        action: String,
    },
    /// The opener was never closed with `{{end}}`.
    Unclosed {
        /// The unclosed action.
        action: String,
    },
    /// An action could not be understood.
    BadAction {
        /// The rejected action text.
        action: String,
    },
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TemplateError::UnexpectedEnd { action } => {
                write!(f, "unexpected {{{{{action}}}}}")
            }
            TemplateError::Unclosed { action } => write!(f, "unclosed {{{{{action}}}}}"),
            TemplateError::BadAction { action } => write!(f, "bad action {action:?}"),
        }
    }
}

impl std::error::Error for TemplateError {}

/// Parses template text into a node list.
pub fn parse(source: &str) -> Result<Vec<Node>, TemplateError> {
    let mut position = 0usize;
    let (nodes, terminator) = parse_nodes(source, &mut position, &[])?;
    if !terminator.is_empty() {
        return Err(TemplateError::UnexpectedEnd { action: terminator });
    }
    Ok(nodes)
}

/// Разбирает узлы до конца входа или до завершающего действия из `stop`;
/// возвращает узлы и текст завершителя (пустая строка — конец входа).
fn parse_nodes(
    source: &str,
    position: &mut usize,
    stop: &[&str],
) -> Result<(Vec<Node>, String), TemplateError> {
    let mut nodes = Vec::new();
    while *position < source.len() {
        let rest = &source[*position..];
        let Some(open) = rest.find("{{") else {
            nodes.push(Node::Text(rest.to_string()));
            *position = source.len();
            break;
        };
        if open > 0 {
            nodes.push(Node::Text(rest[..open].to_string()));
            *position += open;
        }
        let after = &source[*position + 2..];
        let Some(close) = after.find("}}") else {
            return Err(TemplateError::Unclosed {
                action: after.trim().to_string(),
            });
        };
        let action = after[..close].trim().to_string();
        *position += 2 + close + 2;
        let keyword = action.split_whitespace().next().unwrap_or("");

        match keyword {
            "end" | "else" => {
                if stop.contains(&keyword) {
                    return Ok((nodes, action));
                }
                if action == "end" {
                    return Err(TemplateError::UnexpectedEnd { action });
                }
                return Err(TemplateError::UnexpectedEnd { action });
            }
            "if" | "range" | "with" | "define" => {
                let tail = action
                    .split_once(' ')
                    .map(|(_, tail)| tail.trim().to_string())
                    .unwrap_or_default();
                let (head, stop_words) = match keyword {
                    "define" => (define_head(&action)?, &["end"][..]),
                    "range" => (range_pipeline(&tail), &["end", "else"][..]),
                    _ => (tail, &["end", "else"][..]),
                };
                let (body, terminator) = parse_nodes(source, position, stop_words)?;
                let node = match keyword {
                    "if" => Node::If {
                        condition: head,
                        body,
                        else_body: else_branch(&terminator, source, position, stop_words)?,
                    },
                    "range" => {
                        let variable = range_variable(&action);
                        let else_body = else_branch(&terminator, source, position, stop_words)?;
                        Node::Range {
                            pipeline: head,
                            variable,
                            body,
                            else_body,
                        }
                    }
                    "with" => Node::With {
                        pipeline: head,
                        body,
                        else_body: else_branch(&terminator, source, position, stop_words)?,
                    },
                    _ => Node::Define { name: head, body },
                };
                nodes.push(node);
            }
            "template" => {
                let (name, pipeline) =
                    split_name_pipeline(action.strip_prefix("template").unwrap_or("").trim());
                nodes.push(Node::Template { name, pipeline });
            }
            _ => nodes.push(Node::Print(action)),
        }
    }
    if !stop.is_empty() {
        return Err(TemplateError::Unclosed {
            action: stop.first().copied().unwrap_or("block").to_string(),
        });
    }
    Ok((nodes, String::new()))
}

fn else_branch(
    terminator: &str,
    source: &str,
    position: &mut usize,
    stop_words: &[&str],
) -> Result<Option<Vec<Node>>, TemplateError> {
    if terminator == "else" {
        let (body, _) = parse_nodes(source, position, stop_words)?;
        return Ok(Some(body));
    }
    Ok(None)
}

fn define_head(action: &str) -> Result<String, TemplateError> {
    let name = action.strip_prefix("define").unwrap_or("").trim();
    let name = name.trim_matches('"').trim();
    if name.is_empty() {
        return Err(TemplateError::BadAction {
            action: action.to_string(),
        });
    }
    Ok(name.to_string())
}

fn range_variable(action: &str) -> Option<String> {
    let tail = action.strip_prefix("range")?.trim();
    let rest = tail.strip_prefix('$')?.trim();
    let (name, pipeline) = rest.split_once(":=")?;
    if pipeline.trim().is_empty() {
        return None;
    }
    Some(name.trim().to_string())
}

fn split_name_pipeline(tail: &str) -> (String, Option<String>) {
    let tail = tail.trim();
    if let Some(rest) = tail.strip_prefix('"')
        && let Some(end) = rest.find('"')
    {
        let name = rest[..end].to_string();
        let pipeline = rest[end + 1..].trim().to_string();
        return (name, (!pipeline.is_empty()).then_some(pipeline));
    }
    (tail.to_string(), None)
}

/// Пайплайн range: после `$name :=` если есть, иначе хвост целиком.
fn range_pipeline(tail: &str) -> String {
    let tail = tail.trim();
    if let Some((_, pipeline)) = tail
        .strip_prefix('$')
        .and_then(|rest| rest.split_once(":="))
    {
        return pipeline.trim().to_string();
    }
    tail.to_string()
}
