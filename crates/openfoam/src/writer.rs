//! Canonical OpenFOAM dictionary writer.

use crate::ast::{Dict, Entry, Value};

/// Write a dictionary in canonical OpenFOAM formatting.
pub fn write(dict: &Dict) -> String {
    let mut out = String::new();
    write_dict(dict, 0, &mut out);
    out
}

/// Build the standard `FoamFile` header entry for a new file.
pub fn header(class: &str, object: &str) -> Entry {
    let mut d = Dict::new();
    d.set("version", Value::Number(2.0, "2.0".into()));
    d.set_str("format", "ascii");
    d.set_str("class", class);
    d.set_str("object", object);
    Entry {
        key: "FoamFile".into(),
        value: Value::Dict(d),
    }
}

fn pad(level: usize) -> String {
    "    ".repeat(level)
}

/// Render a single value on one line (used by the UI for summaries).
pub fn value_string(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, &mut out);
    out
}

/// Characters the lexer treats as punctuation/delimiters (see `lexer.rs`'s
/// `"{}();[]\"".contains(c)` check) or whitespace. A key containing any of
/// these cannot round-trip as a bare word — e.g. a snappyHexMesh regex key
/// like `(blades|hub|shroud).*` lexes as `Punct('('), Word("blades|hub|
/// shroud"), Punct(')'), Word(".*")` when written unquoted, which fails to
/// re-parse as a single key. Quoting it is what makes the lexer hand it
/// back as one `Quoted` token instead.
const KEY_NEEDS_QUOTING: &str = "{}();[]\" \t\n\r";

fn write_key(key: &str, out: &mut String) {
    if key.is_empty() || key.chars().any(|c| KEY_NEEDS_QUOTING.contains(c)) {
        out.push('"');
        out.push_str(key);
        out.push('"');
    } else {
        out.push_str(key);
    }
}

fn write_dict(dict: &Dict, level: usize, out: &mut String) {
    let indent = pad(level);
    for entry in &dict.entries {
        if is_directive(entry) {
            out.push_str(&indent);
            out.push_str(&entry.key);
            out.push('\n');
            continue;
        }
        match &entry.value {
            Value::Dict(nested) => {
                out.push_str(&indent);
                write_key(&entry.key, out);
                out.push('\n');
                out.push_str(&indent);
                out.push_str("{\n");
                write_dict(nested, level + 1, out);
                out.push_str(&indent);
                out.push_str("}\n");
            }
            Value::Sequence(items) if items.is_empty() => {
                out.push_str(&indent);
                write_key(&entry.key, out);
                out.push_str(";\n");
            }
            value => {
                out.push_str(&indent);
                write_key(&entry.key, out);
                out.push(' ');
                write_value(value, out);
                out.push_str(";\n");
            }
        }
    }
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Word(s) => out.push_str(s),
        Value::Quoted(s) => {
            out.push('"');
            out.push_str(s);
            out.push('"');
        }
        Value::Number(_, text) => out.push_str(text),
        Value::Bool(b) => out.push_str(if *b { "on" } else { "off" }),
        Value::List(items) => write_sequence(items, '(', ')', out),
        Value::Bracket(items) => write_sequence(items, '[', ']', out),
        Value::Dict(dict) => write_inline_dict(dict, out),
        Value::Sequence(items) => {
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_value(item, out);
            }
        }
        Value::Raw(s) => out.push_str(s),
    }
}

fn write_sequence(items: &[Value], open: char, close: char, out: &mut String) {
    out.push(open);
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        write_value(item, out);
    }
    out.push(close);
}

fn write_inline_dict(dict: &Dict, out: &mut String) {
    let mut body = String::new();
    for entry in &dict.entries {
        if is_directive(entry) {
            body.push_str(&entry.key);
            body.push(' ');
            continue;
        }
        write_key(&entry.key, &mut body);
        body.push(' ');
        match &entry.value {
            Value::Dict(nested) => {
                write_inline_dict(nested, &mut body);
                body.push(' ');
            }
            Value::Sequence(items) if items.is_empty() => {
                body.push_str("; ");
            }
            value => {
                write_value(value, &mut body);
                body.push_str("; ");
            }
        }
    }
    let body = body.trim_end();
    if body.is_empty() {
        out.push_str("{}");
    } else {
        out.push_str("{ ");
        out.push_str(body);
        out.push_str(" }");
    }
}

fn is_directive(entry: &Entry) -> bool {
    entry.key.starts_with('#') && matches!(&entry.value, Value::Raw(s) if s.is_empty())
}

#[cfg(test)]
mod key_quoting_tests {
    use super::write_key;

    fn quoted(key: &str) -> String {
        let mut out = String::new();
        write_key(key, &mut out);
        out
    }

    #[test]
    fn bare_word_with_dot_stays_unquoted() {
        // blades.stl is a real, unquoted geometry key in snappyHexMeshDict.
        assert_eq!(quoted("blades.stl"), "blades.stl");
    }

    #[test]
    fn regex_key_with_parens_and_pipe_gets_quoted() {
        assert_eq!(quoted("(blades|hub|shroud).*"), "\"(blades|hub|shroud).*\"");
    }

    #[test]
    fn key_with_whitespace_gets_quoted() {
        assert_eq!(quoted("a b"), "\"a b\"");
    }
}
