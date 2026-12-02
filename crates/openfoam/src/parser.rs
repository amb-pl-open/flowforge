//! Recursive-descent parser for OpenFOAM dictionaries.

use crate::ast::{Dict, Entry, Value};
use crate::error::Error;
use crate::lexer::{tokenize, Kind, Token};

/// Parse a dictionary from source text.
pub fn parse(src: &str) -> Result<Dict, Error> {
    let tokens = tokenize(src)?;
    let mut parser = Parser { tokens, pos: 0 };
    parser.parse_dict()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_kind(&self) -> Option<Kind> {
        self.peek().map(|t| t.kind)
    }

    fn bump(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    fn is_punct(&self, c: char) -> bool {
        matches!(self.peek_kind(), Some(Kind::Punct(p)) if p == c)
    }

    fn line(&self) -> usize {
        self.peek().map(|t| t.line).unwrap_or(0)
    }

    fn expect_punct(&mut self, c: char) -> Result<(), Error> {
        match self.peek() {
            Some(t) if matches!(t.kind, Kind::Punct(p) if p == c) => {
                self.bump();
                Ok(())
            }
            Some(t) => Err(Error::parse(
                t.line,
                format!("expected '{c}', found '{}'", t.text),
            )),
            None => Err(Error::parse(
                self.line(),
                format!("expected '{c}', found end of file"),
            )),
        }
    }

    fn parse_dict(&mut self) -> Result<Dict, Error> {
        let mut dict = Dict::new();
        loop {
            let token = match self.peek() {
                Some(t) => t.clone(),
                None => break,
            };
            if matches!(token.kind, Kind::Punct('}')) {
                break;
            }
            if matches!(token.kind, Kind::Punct(';')) {
                self.bump();
                continue;
            }
            if matches!(token.kind, Kind::Directive) {
                self.bump();
                dict.entries.push(Entry {
                    key: token.text,
                    value: Value::Raw(String::new()),
                });
                continue;
            }

            let key = match token.kind {
                Kind::Word | Kind::Quoted | Kind::Number | Kind::Bool => token.text.clone(),
                Kind::Punct(_) => {
                    return Err(Error::parse(
                        token.line,
                        format!("unexpected '{}' where a key was expected", token.text),
                    ))
                }
                Kind::Directive => unreachable!("handled above"),
            };
            self.bump();

            let value = if self.is_punct('{') {
                self.bump();
                let nested = self.parse_dict()?;
                self.expect_punct('}')?;
                if self.is_punct(';') {
                    self.bump();
                }
                Value::Dict(nested)
            } else if self.is_punct(';') {
                self.bump();
                Value::Sequence(Vec::new())
            } else {
                self.parse_value_sequence()?
            };
            dict.entries.push(Entry { key, value });
        }
        Ok(dict)
    }

    fn parse_value_sequence(&mut self) -> Result<Value, Error> {
        let mut atoms = Vec::new();
        loop {
            let token = match self.peek() {
                Some(t) => t.clone(),
                None => break,
            };
            match token.kind {
                Kind::Punct(';') => {
                    self.bump();
                    break;
                }
                Kind::Punct(')') | Kind::Punct('}') => break,
                Kind::Word if token.text.starts_with('#') => {
                    let raw = self.read_raw_value()?;
                    atoms.push(Value::Raw(raw));
                    break;
                }
                _ => atoms.push(self.parse_atom()?),
            }
        }
        Ok(match atoms.len() {
            1 => atoms.pop().expect("length checked"),
            _ => Value::Sequence(atoms),
        })
    }

    /// Consume tokens until the entry's `;`, preserving code-like values.
    fn read_raw_value(&mut self) -> Result<String, Error> {
        let mut depth = 0i32;
        let mut parts = Vec::new();
        while let Some(token) = self.peek().cloned() {
            match token.kind {
                Kind::Punct('{') | Kind::Punct('(') | Kind::Punct('[') => depth += 1,
                Kind::Punct('}') | Kind::Punct(')') | Kind::Punct(']') => depth -= 1,
                Kind::Punct(';') if depth <= 0 => {
                    self.bump();
                    break;
                }
                _ => {}
            }
            self.bump();
            match token.kind {
                Kind::Quoted => parts.push(format!("\"{}\"", token.text)),
                _ => parts.push(token.text),
            }
        }
        Ok(parts.join(" "))
    }

    fn parse_atom(&mut self) -> Result<Value, Error> {
        let token = self
            .bump()
            .ok_or_else(|| Error::parse(self.line(), "unexpected end of file"))?;
        Ok(match token.kind {
            Kind::Word => Value::Word(token.text),
            Kind::Quoted => Value::Quoted(token.text),
            Kind::Number => {
                let value = token.text.parse::<f64>().unwrap_or(0.0);
                Value::Number(value, token.text)
            }
            Kind::Bool => Value::Bool(matches!(
                token.text.to_ascii_lowercase().as_str(),
                "on" | "true" | "yes"
            )),
            Kind::Punct('(') => Value::List(self.parse_list(')')?),
            Kind::Punct('[') => Value::Bracket(self.parse_list(']')?),
            Kind::Punct('{') => {
                let dict = self.parse_dict()?;
                self.expect_punct('}')?;
                Value::Dict(dict)
            }
            Kind::Directive => Value::Raw(token.text),
            Kind::Punct(c) => {
                return Err(Error::parse(
                    token.line,
                    format!("unexpected '{c}' where a value was expected"),
                ))
            }
        })
    }

    fn parse_list(&mut self, close: char) -> Result<Vec<Value>, Error> {
        let mut items = Vec::new();
        loop {
            let token = match self.peek() {
                Some(t) => t.clone(),
                None => break,
            };
            if matches!(token.kind, Kind::Punct(c) if c == close) {
                self.bump();
                break;
            }
            if matches!(token.kind, Kind::Punct(';')) {
                self.bump();
                continue;
            }
            items.push(self.parse_atom()?);
        }
        Ok(items)
    }
}
