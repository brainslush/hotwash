//! SQF array text as `str` writes it, the transport of `push` (the reader only).
//!
//! What `str` writes: numbers (six significant digits, `1e+06`, `-nan(ind)` or `1.#INF` when
//! not finite), strings in double quotes with `""` for a quote (any other character, newlines
//! and non-ASCII included, as is), `true` and `false`, arrays, `any` for nil.

use std::iter::Peekable;
use std::str::CharIndices;

/// Nesting deeper than this is refused rather than risking the stack.
const MAX_DEPTH: usize = 64;

/// One SQF value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// `any` (nil).
    Null,
    /// `true`, `false`.
    Bool(bool),
    /// A number, possibly not finite.
    Number(f64),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Self>),
    /// What [`parse_lenient`] could not read as a value, as written: `str` of an object, a
    /// group, a side, code, a namespace. Every reader of a value refuses it.
    Bad(String),
}

/// Text that is not one SQF value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Parses `str` output of an SQF value.
///
/// # Errors
/// [`Error`] on text that is not one value, or nesting deeper than 64.
pub fn parse(text: &str) -> Result<Value, Error> {
    parse_with(text, false)
}

/// As [`parse`], but an array item that is no value it knows (`str` of an object, a group, a
/// side, code: `B Alpha 1-1:1`, `WEST`, `{...}`) becomes [`Value::Bad`] with its text, up to
/// the `,` or `]` that ends it (strings, brackets and braces inside skipped whole), so one such
/// value spoils only the record that holds it.
///
/// # Errors
/// [`Error`] on text that is not one value even so (unclosed, trailing text), or nesting
/// deeper than 64.
pub fn parse_lenient(text: &str) -> Result<Value, Error> {
    parse_with(text, true)
}

fn parse_with(text: &str, lenient: bool) -> Result<Value, Error> {
    let mut p = Parser {
        text,
        chars: text.char_indices().peekable(),
        lenient,
    };
    let v = p.value(0)?;
    p.skip_ws();
    if let Some((i, c)) = p.chars.next() {
        return Err(Error(format!("trailing {c:?} at {i}")));
    }
    Ok(v)
}

struct Parser<'a> {
    text: &'a str,
    chars: Peekable<CharIndices<'a>>,
    lenient: bool,
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while self.chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        self.skip_ws();
        match self.chars.peek().copied() {
            None => Err(Error("unexpected end".into())),
            Some((_, '[')) => {
                self.chars.next();
                self.array(depth)
            }
            Some((_, '"')) => {
                self.chars.next();
                self.string()
            }
            // Code, with its commas: one bad item.
            Some((i, '{')) if self.lenient => {
                let end = self.skip_item()?;
                Ok(Value::Bad(self.text[i..end].trim_end().to_owned()))
            }
            Some((i, _)) => self.word(i),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, Error> {
        if depth >= MAX_DEPTH {
            return Err(Error(format!("nested deeper than {MAX_DEPTH}")));
        }
        let mut items = Vec::new();
        self.skip_ws();
        if self.chars.next_if(|(_, c)| *c == ']').is_some() {
            return Ok(Value::Array(items));
        }
        loop {
            let start = self.chars.peek().map_or(self.text.len(), |&(i, _)| i);
            items.push(self.value(depth + 1)?);
            self.skip_ws();
            if self.lenient
                && self
                    .chars
                    .peek()
                    .is_some_and(|&(_, c)| !matches!(c, ',' | ']'))
            {
                // More after the item than a value: the whole item is one bad value.
                let end = self.skip_item()?;
                items.pop();
                items.push(Value::Bad(self.text[start..end].trim_end().to_owned()));
            }
            match self.chars.next() {
                Some((_, ',')) => {}
                Some((_, ']')) => return Ok(Value::Array(items)),
                Some((i, c)) => return Err(Error(format!("expected , or ] at {i}, found {c:?}"))),
                None => return Err(Error("unclosed array".into())),
            }
        }
    }

    fn string(&mut self) -> Result<Value, Error> {
        let mut s = String::new();
        loop {
            match self.chars.next() {
                None => return Err(Error("unclosed string".into())),
                Some((_, '"')) => {
                    if self.chars.next_if(|(_, c)| *c == '"').is_none() {
                        return Ok(Value::String(s));
                    }
                    s.push('"');
                }
                Some((_, c)) => s.push(c),
            }
        }
    }

    fn word(&mut self, at: usize) -> Result<Value, Error> {
        let mut w = String::new();
        while let Some((_, c)) = self
            .chars
            .next_if(|(_, c)| !matches!(c, ',' | '[' | ']' | '"') && !c.is_whitespace())
        {
            w.push(c);
        }
        match word_value(&w) {
            Some(v) => Ok(v),
            None if self.lenient && !w.is_empty() => Ok(Value::Bad(w)),
            None => Err(Error(format!("unexpected {w:?} at {at}"))),
        }
    }

    /// Skips to the `,` or `]` that ends the current array item (not taken), strings and
    /// `[...]`, `{...}` inside skipped whole: the byte offset where it stopped.
    fn skip_item(&mut self) -> Result<usize, Error> {
        let mut depth = 0usize;
        let mut in_str = false;
        loop {
            let Some(&(i, c)) = self.chars.peek() else {
                return Err(Error("unclosed array".into()));
            };
            match c {
                '"' => in_str = !in_str,
                _ if in_str => {}
                '[' | '{' => depth += 1,
                ']' | '}' if depth > 0 => depth -= 1,
                ',' | ']' if depth == 0 => return Ok(i),
                _ => {}
            }
            self.chars.next();
        }
    }
}

fn word_value(w: &str) -> Option<Value> {
    match w {
        "true" => return Some(Value::Bool(true)),
        "false" => return Some(Value::Bool(false)),
        "any" | "nil" => return Some(Value::Null),
        _ => {}
    }
    if let Ok(n) = w.parse::<f64>() {
        return Some(Value::Number(n));
    }
    // Not finite, as the engine writes it on Linux and Windows: `-nan(ind)`, `1.#INF`.
    let lower = w.to_ascii_lowercase();
    let body = lower.trim_start_matches(['-', '+']);
    if body.starts_with("nan") || body.contains("#ind") || body.contains("#qnan") {
        return Some(Value::Number(f64::NAN));
    }
    if body.starts_with("inf") || body.contains("#inf") {
        let inf = if lower.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        return Some(Value::Number(inf));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_as_str_writes_them() {
        assert_eq!(
            parse(
                r#"[1, "a ""b"", c
Ä", true, any, [], -1.#IND]"#
            )
            .map(|v| match v {
                Value::Array(mut a) => {
                    let nan = a.pop();
                    assert!(matches!(nan, Some(Value::Number(n)) if n.is_nan()));
                    a
                }
                other => panic!("{other:?}"),
            })
            .unwrap(),
            [
                Value::Number(1.0),
                Value::String("a \"b\", c\nÄ".into()),
                Value::Bool(true),
                Value::Null,
                Value::Array(vec![]),
            ]
        );
        assert_eq!(parse("1e+06").unwrap(), Value::Number(1e6));
        for bad in ["", "[1,", "[1 2]", "\"open", "[1]x", "soon"] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn lenient_reads_an_unknown_item_as_bad_up_to_its_end() {
        assert_eq!(
            parse_lenient(r#"[1,B Alpha 1-1:1,{a, "b]", [c]},WEST,[x y],2]"#).unwrap(),
            Value::Array(vec![
                Value::Number(1.0),
                Value::Bad("B Alpha 1-1:1".into()),
                Value::Bad(r#"{a, "b]", [c]}"#.into()),
                Value::Bad("WEST".into()),
                Value::Array(vec![Value::Bad("x y".into())]),
                Value::Number(2.0),
            ])
        );
        for bad in ["", "[1,", "\"open", "[1]x", "[a"] {
            assert!(parse_lenient(bad).is_err(), "{bad:?}");
        }
    }
}
