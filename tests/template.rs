use template_guru::{Engine, Value, parse};

fn render(source: &str, context: &Value) -> String {
    let nodes = parse(source).unwrap();
    let engine = Engine::new();
    engine.render(&nodes, context)
}

#[test]
fn prints_the_dot_fields_and_literals() {
    let context = Value::map([
        ("name", Value::String("world".to_string())),
        ("items", Value::list([Value::Int(1), Value::Int(2)])),
    ]);
    let out = render(
        "Hello {{.name}}! {{range .items}}[{{.}}]{{end}} {{42}} {{\"lit\"}}",
        &context,
    );
    assert_eq!(out, "Hello world! [1][2] 42 lit");
}

#[test]
fn if_with_else_branches() {
    let context = Value::map([("online", Value::Bool(true)), ("count", Value::Int(0))]);
    let out = render(
        "{{if .online}}on{{else}}off{{end}}/{{if .count}}full{{else}}empty{{end}}",
        &context,
    );
    assert_eq!(out, "on/empty");
}

#[test]
fn range_with_variable_and_else() {
    let context = Value::list([
        Value::String("a".to_string()),
        Value::String("b".to_string()),
    ]);
    let out = render("{{range .}}<{{.}}>{{end}}", &context);
    assert_eq!(out, "<a><b>");

    let numbered = render("{{range $item := .}}{{$item}}{{end}}", &context);
    assert_eq!(numbered, "ab");

    let empty = Value::list(Vec::new());
    let fallback = render("{{range .}}x{{else}}none{{end}}", &empty);
    assert_eq!(fallback, "none");
}

#[test]
fn with_shadows_the_dot() {
    let context = Value::map([
        ("outer", Value::String("O".to_string())),
        (
            "inner",
            Value::map([("name", Value::String("N".to_string()))]),
        ),
    ]);
    let out = render("{{.outer}}/{{with .inner}}{{.name}}{{end}}", &context);
    assert_eq!(out, "O/N");
    let falsy = render("{{with .missing}}x{{else}}fallback{{end}}", &context);
    assert_eq!(falsy, "fallback");
}

#[test]
fn pipelines_chain_functions() {
    let context = Value::String("hello".to_string());
    let out = render("{{. | upper}}/{{. | upper | lower}}", &context);
    assert_eq!(out, "HELLO/hello");
    let len = render("{{len .}}", &Value::String("abcd".to_string()));
    assert_eq!(len, "4");
}

#[test]
fn field_paths_and_indexed_lists() {
    let context = Value::map([(
        "user",
        Value::map([
            ("name", Value::String("Ann".to_string())),
            ("tags", Value::list([Value::String("x".to_string())])),
        ]),
    )]);
    let out = render("{{.user.name}}", &context);
    assert_eq!(out, "Ann");
    let tags = render("{{range .user.tags}}{{.}}{{end}}", &context);
    assert_eq!(tags, "x");
}

#[test]
fn define_and_template_blocks() {
    let source = "{{define \"row\"}}<li>{{.}}</li>{{end}}<ul>{{range .items}}{{template \"row\" .}}{{end}}</ul>";
    let context = Value::map([(
        "items",
        Value::list([
            Value::String("a".to_string()),
            Value::String("b".to_string()),
        ]),
    )]);
    assert_eq!(render(source, &context), "<ul><li>a</li><li>b</li></ul>");
}

#[test]
fn parse_errors_are_typed() {
    assert!(parse("{{if .x}}no end").is_err());
    assert!(parse("{{end}}").is_err());
    assert!(parse("{{else}}").is_err());
    assert!(parse("{{range .}}{{bad").is_err());
}

#[test]
fn user_functions_and_globals() {
    let mut engine = Engine::new();
    engine.function("shout", |args: &[Value]| {
        Value::String(format!(
            "{}!",
            args.first()
                .map(|v| v.to_display())
                .unwrap_or_default()
                .to_uppercase()
        ))
    });
    engine.global("version", Value::String("1.0".to_string()));
    let nodes = parse("{{. | shout}} v{{$version}}").unwrap();
    let out = engine.render(&nodes, &Value::String("hi".to_string()));
    assert_eq!(out, "HI! v1.0");
}

#[test]
fn first_last_trim_and_escape_builtins() {
    let context = Value::list([
        Value::String("alpha".to_string()),
        Value::String("beta".to_string()),
    ]);
    let from_list = render("{{first .}}/{{last .}}", &context);
    assert_eq!(from_list, "alpha/beta");

    let from_string = render(
        "{{first .}}|{{last .}}|{{trim . | escape}}",
        &Value::String("  <b>  ".to_string()),
    );
    assert_eq!(from_string, " | |&lt;b&gt;");
}
