//! Tokenizer for OpenFOAM dictionary syntax.

use crate::error::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Word,
    Quoted,
    Number,
    Bool,
    Punct(char),
    /// A whole `#include ...` line, kept verbatim.
    Directive,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
}

pub fn is_bool(text: &str) -> bool {
    matches!(
        text.to_ascii_lowercase().as_str(),
        "on" | "off" | "true" | "false" | "yes" | "no"
    )
}

/// Split source into tokens, dropping comments.
pub fn tokenize(src: &str) -> Result<Vec<Token>, Error> {
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut at_line_start = true;
    let mut out = Vec::new();

    while i < n {
        let c = chars[i];

        if c == '\n' {
            line += 1;
            i += 1;
            at_line_start = true;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }

        // Comments.
        if c == '/' && i + 1 < n && chars[i + 1] == '/' {
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < n && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < n {
                if chars[i] == '*' && chars[i + 1] == '/' {
                    i += 2;
                    break;
                }
                if chars[i] == '\n' {
                    line += 1;
                    at_line_start = true;
                }
                i += 1;
            }
            continue;
        }

        // A directive is only a directive when it opens a line.
        if c == '#' && at_line_start {
            let start = i;
            let start_line = line;
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            out.push(Token {
                kind: Kind::Directive,
                text: text.trim_end().to_owned(),
                line: start_line,
            });
            at_line_start = false;
            continue;
        }

        // Quoted string: keep inner text and escapes.
        if c == '"' {
            let start_line = line;
            i += 1;
            let mut s = String::new();
            while i < n {
                let ch = chars[i];
                if ch == '\\' && i + 1 < n {
                    s.push(ch);
                    s.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                if ch == '"' {
                    i += 1;
                    break;
                }
                if ch == '\n' {
                    line += 1;
                }
                s.push(ch);
                i += 1;
            }
            out.push(Token {
                kind: Kind::Quoted,
                text: s,
                line: start_line,
            });
            at_line_start = false;
            continue;
        }

        if "{}();[]".contains(c) {
            out.push(Token {
                kind: Kind::Punct(c),
                text: c.to_string(),
                line,
            });
            i += 1;
            at_line_start = false;
            continue;
        }

        // A bare word / number.
        let start = i;
        let start_line = line;
        while i < n {
            let ch = chars[i];
            if ch.is_whitespace() || "{}();[]\"".contains(ch) {
                break;
            }
            if ch == '/' && i + 1 < n && (chars[i + 1] == '/' || chars[i + 1] == '*') {
                break;
            }
            i += 1;
        }
        if i == start {
            // Defensive: never spin on an unreadable character.
            i += 1;
            continue;
        }
        let text: String = chars[start..i].iter().collect();
        let kind = if is_bool(&text) {
            Kind::Bool
        } else if text.parse::<f64>().is_ok() {
            Kind::Number
        } else {
            Kind::Word
        };
        out.push(Token {
            kind,
            text,
            line: start_line,
        });
        at_line_start = false;
    }

    Ok(out)
}
