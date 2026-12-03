//! The OpenFOAM dictionary AST.
//!
//! A dictionary is an ordered list of entries. Values keep enough of their
//! original shape (word, quoted string, number text, list, nested dict) to
//! parse, edit and write a case without destroying unknown entries.

/// A named collection of entries, preserving order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dict {
    pub entries: Vec<Entry>,
}

/// One `key value;` pair, or a directive line (`#include ...`).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: String,
    pub value: Value,
}

/// A dictionary value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A bare token: `simpleFoam`, `uniform`, `PCG`.
    Word(String),
    /// A double-quoted string; the inner text, escapes preserved.
    Quoted(String),
    /// A number with its original spelling, so `1e-06` stays `1e-06`.
    Number(f64, String),
    /// `on`/`off`, `true`/`false`, `yes`/`no`.
    Bool(bool),
    /// A parenthesised list `( a b c )`.
    List(Vec<Value>),
    /// A square-bracketed list `[ 0 1 -1 0 0 0 0 ]`.
    Bracket(Vec<Value>),
    /// A nested dictionary `{ ... }`.
    Dict(Dict),
    /// Space-separated atoms with no delimiters, e.g. `uniform 0` or
    /// `hex (0 1 2 3 4 5 6 7) (20 20 1)`.
    Sequence(Vec<Value>),
    /// Text preserved verbatim (e.g. the tail of `#calc` or `#codeStream`).
    Raw(String),
}

impl Dict {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|e| e.key == key).map(|e| &e.value)
    }

    pub fn get_mut_entry(&mut self, key: &str) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.key == key)
    }

    pub fn get_dict(&self, key: &str) -> Option<&Dict> {
        match self.get(key) {
            Some(Value::Dict(d)) => Some(d),
            _ => None,
        }
    }

    pub fn get_dict_mut(&mut self, key: &str) -> Option<&mut Dict> {
        match self.get_mut_entry(key).map(|e| &mut e.value) {
            Some(Value::Dict(d)) => Some(d),
            _ => None,
        }
    }

    /// The dictionary at `key`, created if absent.
    pub fn ensure_dict(&mut self, key: &str) -> &mut Dict {
        if !matches!(self.get(key), Some(Value::Dict(_))) {
            self.set(key, Value::Dict(Dict::new()));
        }
        self.get_dict_mut(key).expect("just inserted")
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }

    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(Value::as_f64)
    }

    pub fn set(&mut self, key: &str, value: Value) {
        if let Some(entry) = self.get_mut_entry(key) {
            entry.value = value;
        } else {
            self.entries.push(Entry {
                key: key.to_owned(),
                value,
            });
        }
    }

    pub fn set_str(&mut self, key: &str, value: impl Into<String>) {
        self.set(key, Value::Word(value.into()));
    }

    pub fn set_number(&mut self, key: &str, value: f64) {
        self.set(key, Value::Number(value, format_number(value)));
    }

    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let pos = self.entries.iter().position(|e| e.key == key)?;
        Some(self.entries.remove(pos).value)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Word(s) | Value::Quoted(s) | Value::Raw(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(v, _) => Some(*v),
            Value::Word(s) | Value::Quoted(s) => s.parse().ok(),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(items) | Value::Bracket(items) | Value::Sequence(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_dict(&self) -> Option<&Dict> {
        match self {
            Value::Dict(d) => Some(d),
            _ => None,
        }
    }

    /// Render a human-readable one-line summary (used by the UI browser).
    pub fn summary(&self) -> String {
        match self {
            Value::Word(s) => s.clone(),
            Value::Quoted(s) => format!("\"{s}\""),
            Value::Number(_, s) => s.clone(),
            Value::Bool(b) => {
                if *b {
                    "on".into()
                } else {
                    "off".into()
                }
            }
            Value::List(items) => format!("({} items)", items.len()),
            Value::Bracket(items) => format!("[{} items]", items.len()),
            Value::Dict(d) => format!("{{{} entries}}", d.entries.len()),
            Value::Sequence(items) => items
                .iter()
                .map(Value::summary)
                .collect::<Vec<_>>()
                .join(" "),
            Value::Raw(s) => {
                if s.len() > 40 {
                    format!("{}…", &s[..40])
                } else {
                    s.clone()
                }
            }
        }
    }
}

/// Format a float without a trailing `.0` for whole numbers.
pub fn format_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        // Shortest representation that round-trips.
        format!("{v}")
    }
}
