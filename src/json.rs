//! Strict bounded RFC 8259 JSON parser and canonical serializer.
//! Enforces payload size, nesting depth, collection length, total node count,
//! duplicate-key rejection, and finite-number validation.

use std::collections::BTreeMap;
use std::fmt::{self, Write as FmtWrite};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseLimits {
    pub max_bytes: usize,
    pub max_depth: usize,
    pub max_array_len: usize,
    pub max_object_keys: usize,
    pub max_total_nodes: usize,
}

impl Default for ParseLimits {
    fn default() -> Self {
        Self {
            max_bytes: 4 * 1024 * 1024,
            max_depth: 16,
            max_array_len: 16_384,
            max_object_keys: 4_096,
            max_total_nodes: 500_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i64),
    Uint(u64),
    Float(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    pub fn as_object(&self) -> Option<&BTreeMap<String, JsonValue>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(arr) => Some(arr),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Uint(u) => Some(*u),
            Self::Int(i) if *i >= 0 => Some(*i as u64),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(*i),
            Self::Uint(u) => i64::try_from(*u).ok(),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(f) if f.is_finite() => Some(*f),
            Self::Int(i) => Some(*i as f64),
            Self::Uint(u) => Some(*u as f64),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub fn req_field<'a>(&'a self, key: &str) -> Result<&'a JsonValue, String> {
        let obj = self
            .as_object()
            .ok_or_else(|| format!("expected JSON object while reading field `{key}`"))?;
        obj.get(key)
            .ok_or_else(|| format!("missing required field `{key}`"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonError {
    PayloadTooLarge { size: usize, max: usize },
    MaxDepthExceeded { max: usize },
    MaxArrayLenExceeded { max: usize },
    MaxObjectKeysExceeded { max: usize },
    MaxNodesExceeded { max: usize },
    DuplicateKey(String),
    NonStandardFloat(String),
    TrailingData(usize),
    UnexpectedEof,
    InvalidUtf8,
    InvalidSyntax(String),
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PayloadTooLarge { size, max } => {
                write!(f, "JSON payload size {size} exceeds limit {max}")
            }
            Self::MaxDepthExceeded { max } => write!(f, "JSON nesting depth exceeds limit {max}"),
            Self::MaxArrayLenExceeded { max } => {
                write!(f, "JSON array length exceeds limit {max}")
            }
            Self::MaxObjectKeysExceeded { max } => {
                write!(f, "JSON object key count exceeds limit {max}")
            }
            Self::MaxNodesExceeded { max } => write!(f, "JSON node count exceeds limit {max}"),
            Self::DuplicateKey(key) => write!(f, "duplicate JSON object key `{key}`"),
            Self::NonStandardFloat(tok) => write!(f, "non-standard or non-finite float `{tok}`"),
            Self::TrailingData(pos) => write!(f, "trailing data after JSON value at byte {pos}"),
            Self::UnexpectedEof => write!(f, "unexpected end of JSON input"),
            Self::InvalidUtf8 => write!(f, "JSON input is not valid UTF-8"),
            Self::InvalidSyntax(msg) => write!(f, "invalid JSON syntax: {msg}"),
        }
    }
}

struct Parser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
    limits: ParseLimits,
    nodes: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str, limits: ParseLimits) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
            limits,
            nodes: 0,
        }
    }

    fn bump_node(&mut self) -> Result<(), JsonError> {
        self.nodes += 1;
        if self.nodes > self.limits.max_total_nodes {
            return Err(JsonError::MaxNodesExceeded {
                max: self.limits.max_total_nodes,
            });
        }
        Ok(())
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        self.skip_ws();
        self.bump_node()?;
        let Some(b) = self.peek() else {
            return Err(JsonError::UnexpectedEof);
        };
        match b {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(JsonValue::String),
            b't' => self.parse_literal(b"true", JsonValue::Bool(true)),
            b'f' => self.parse_literal(b"false", JsonValue::Bool(false)),
            b'n' => self.parse_literal(b"null", JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            b'N' | b'I' => self.reject_nonstandard_float(),
            b'+' => Err(JsonError::NonStandardFloat("+".into())),
            other => Err(JsonError::InvalidSyntax(format!(
                "unexpected byte 0x{other:02x} at position {}",
                self.pos
            ))),
        }
    }

    fn reject_nonstandard_float(&self) -> Result<JsonValue, JsonError> {
        let rest = &self.bytes[self.pos..];
        if rest.starts_with(b"NaN") {
            return Err(JsonError::NonStandardFloat("NaN".into()));
        }
        if rest.starts_with(b"Infinity") {
            return Err(JsonError::NonStandardFloat("Infinity".into()));
        }
        Err(JsonError::InvalidSyntax(format!(
            "unexpected token at position {}",
            self.pos
        )))
    }

    fn parse_literal(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, JsonError> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(JsonError::InvalidSyntax(format!(
                "invalid literal at position {}",
                self.pos
            )))
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        if depth > self.limits.max_depth {
            return Err(JsonError::MaxDepthExceeded {
                max: self.limits.max_depth,
            });
        }
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(JsonError::InvalidSyntax(format!(
                    "expected object key string at position {}",
                    self.pos
                )));
            }
            let key = self.parse_string()?;
            if map.contains_key(&key) {
                return Err(JsonError::DuplicateKey(key));
            }
            if map.len() >= self.limits.max_object_keys {
                return Err(JsonError::MaxObjectKeysExceeded {
                    max: self.limits.max_object_keys,
                });
            }
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(JsonError::InvalidSyntax(format!(
                    "expected `:` after object key at position {}",
                    self.pos
                )));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                Some(_) => {
                    return Err(JsonError::InvalidSyntax(format!(
                        "expected `,` or `}}` at position {}",
                        self.pos
                    )))
                }
                None => return Err(JsonError::UnexpectedEof),
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        if depth > self.limits.max_depth {
            return Err(JsonError::MaxDepthExceeded {
                max: self.limits.max_depth,
            });
        }
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            if items.len() >= self.limits.max_array_len {
                return Err(JsonError::MaxArrayLenExceeded {
                    max: self.limits.max_array_len,
                });
            }
            let val = self.parse_value(depth)?;
            items.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                Some(_) => {
                    return Err(JsonError::InvalidSyntax(format!(
                        "expected `,` or `]` at position {}",
                        self.pos
                    )))
                }
                None => return Err(JsonError::UnexpectedEof),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        self.pos += 1; // opening '"'
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b < 0x20 {
                return Err(JsonError::InvalidSyntax(format!(
                    "unescaped control character 0x{b:02x} in string"
                )));
            }
            if b == b'\\' {
                self.pos += 1;
                let Some(&esc) = self.bytes.get(self.pos) else {
                    return Err(JsonError::UnexpectedEof);
                };
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                return Err(JsonError::InvalidSyntax(
                                    "unpaired high surrogate".into(),
                                ));
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(JsonError::InvalidSyntax(
                                    "invalid low surrogate".into(),
                                ));
                            }
                            let combined =
                                0x10000 + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                            let ch = char::from_u32(combined).ok_or_else(|| {
                                JsonError::InvalidSyntax("invalid unicode scalar".into())
                            })?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err(JsonError::InvalidSyntax("unpaired low surrogate".into()));
                        } else {
                            let ch = char::from_u32(code as u32).ok_or_else(|| {
                                JsonError::InvalidSyntax("invalid unicode scalar".into())
                            })?;
                            out.push(ch);
                        }
                    }
                    _ => {
                        return Err(JsonError::InvalidSyntax(format!(
                            "invalid escape sequence `\\{}`",
                            esc as char
                        )))
                    }
                }
            } else if b < 0x80 {
                out.push(b as char);
                self.pos += 1;
            } else {
                // Safe and O(1) because `self.input` is valid UTF-8 and `self.pos` is on a char boundary.
                let ch = self.input[self.pos..]
                    .chars()
                    .next()
                    .ok_or(JsonError::UnexpectedEof)?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(JsonError::UnexpectedEof)
    }

    fn parse_hex4(&mut self) -> Result<u16, JsonError> {
        let Some(slice) = self.bytes.get(self.pos..self.pos + 4) else {
            return Err(JsonError::UnexpectedEof);
        };
        let mut val: u16 = 0;
        for &b in slice {
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u16,
                b'a'..=b'f' => (b - b'a' + 10) as u16,
                b'A'..=b'F' => (b - b'A' + 10) as u16,
                _ => return Err(JsonError::InvalidSyntax("invalid hex escape".into())),
            };
            val = (val << 4) | digit;
        }
        self.pos += 4;
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<JsonValue, JsonError> {
        let start = self.pos;
        let negative = if self.peek() == Some(b'-') {
            self.pos += 1;
            if self.bytes[self.pos..].starts_with(b"Infinity") {
                return Err(JsonError::NonStandardFloat("-Infinity".into()));
            }
            if self.bytes[self.pos..].starts_with(b"NaN") {
                return Err(JsonError::NonStandardFloat("-NaN".into()));
            }
            true
        } else {
            false
        };

        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(JsonError::InvalidSyntax(
                        "leading zero not allowed in JSON number".into(),
                    ));
                }
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(JsonError::InvalidSyntax(format!(
                    "expected digit in number at position {}",
                    self.pos
                )))
            }
        }

        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(JsonError::InvalidSyntax(
                    "expected digit after decimal point".into(),
                ));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(JsonError::InvalidSyntax(
                    "expected digit in exponent".into(),
                ));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }

        let token = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| JsonError::InvalidUtf8)?;
        if is_float {
            let val: f64 = token
                .parse()
                .map_err(|_| JsonError::NonStandardFloat(token.into()))?;
            if !val.is_finite() {
                return Err(JsonError::NonStandardFloat(token.into()));
            }
            Ok(JsonValue::Float(val))
        } else if negative {
            let val: i64 = token
                .parse()
                .map_err(|_| JsonError::InvalidSyntax(format!("integer overflow `{token}`")))?;
            Ok(JsonValue::Int(val))
        } else {
            let val: u64 = token
                .parse()
                .map_err(|_| JsonError::InvalidSyntax(format!("integer overflow `{token}`")))?;
            Ok(JsonValue::Uint(val))
        }
    }
}

pub fn parse_bounded_bytes(input: &[u8], limits: ParseLimits) -> Result<JsonValue, JsonError> {
    if input.len() > limits.max_bytes {
        return Err(JsonError::PayloadTooLarge {
            size: input.len(),
            max: limits.max_bytes,
        });
    }
    let text = std::str::from_utf8(input).map_err(|_| JsonError::InvalidUtf8)?;
    parse_bounded(text, limits)
}

pub fn parse_bounded(input: &str, limits: ParseLimits) -> Result<JsonValue, JsonError> {
    if input.len() > limits.max_bytes {
        return Err(JsonError::PayloadTooLarge {
            size: input.len(),
            max: limits.max_bytes,
        });
    }
    let mut parser = Parser::new(input, limits);
    let value = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(JsonError::TrailingData(parser.pos));
    }
    Ok(value)
}

pub fn escape_json_str(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch <= '\u{1f}' => {
                write!(out, "\\u{:04x}", ch as u32).expect("String write");
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn write_value(out: &mut String, val: &JsonValue, indent: Option<usize>, level: usize) {
    match val {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Int(i) => write!(out, "{i}").expect("String write"),
        JsonValue::Uint(u) => write!(out, "{u}").expect("String write"),
        JsonValue::Float(f) => {
            assert!(f.is_finite(), "cannot serialize non-finite float");
            if *f == 0.0 {
                out.push_str("0.0");
            } else {
                let s = format!("{f}");
                out.push_str(&s);
                if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                    out.push_str(".0");
                }
            }
        }
        JsonValue::String(s) => out.push_str(&escape_json_str(s)),
        JsonValue::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                if let Some(step) = indent {
                    out.push('\n');
                    for _ in 0..((level + 1) * step) {
                        out.push(' ');
                    }
                }
                write_value(out, item, indent, level + 1);
            }
            if let Some(step) = indent {
                out.push('\n');
                for _ in 0..(level * step) {
                    out.push(' ');
                }
            }
            out.push(']');
        }
        JsonValue::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (idx, (k, v)) in map.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                if let Some(step) = indent {
                    out.push('\n');
                    for _ in 0..((level + 1) * step) {
                        out.push(' ');
                    }
                }
                out.push_str(&escape_json_str(k));
                out.push(':');
                if indent.is_some() {
                    out.push(' ');
                }
                write_value(out, v, indent, level + 1);
            }
            if let Some(step) = indent {
                out.push('\n');
                for _ in 0..(level * step) {
                    out.push(' ');
                }
            }
            out.push('}');
        }
    }
}

pub fn to_canonical_string(val: &JsonValue) -> String {
    let mut out = String::new();
    write_value(&mut out, val, None, 0);
    out
}

pub fn to_pretty_string(val: &JsonValue) -> String {
    let mut out = String::new();
    write_value(&mut out, val, Some(2), 0);
    out.push('\n');
    out
}

pub fn req_str(v: &JsonValue, key: &str) -> Result<String, String> {
    v.req_field(key)?
        .as_str()
        .map(ToString::to_string)
        .ok_or_else(|| format!("field `{key}` must be a string"))
}

pub fn req_bool(v: &JsonValue, key: &str) -> Result<bool, String> {
    v.req_field(key)?
        .as_bool()
        .ok_or_else(|| format!("field `{key}` must be a bool"))
}

pub fn req_u64(v: &JsonValue, key: &str) -> Result<u64, String> {
    v.req_field(key)?
        .as_u64()
        .ok_or_else(|| format!("field `{key}` must be a u64"))
}

pub fn req_i64(v: &JsonValue, key: &str) -> Result<i64, String> {
    v.req_field(key)?
        .as_i64()
        .ok_or_else(|| format!("field `{key}` must be an i64"))
}

pub fn req_nonneg_f64(v: &JsonValue, key: &str) -> Result<f64, String> {
    let x = v
        .req_field(key)?
        .as_f64()
        .ok_or_else(|| format!("field `{key}` must be a number"))?;
    if !x.is_finite() || x < 0.0 {
        return Err(format!(
            "field `{key}` must be a finite non-negative number"
        ));
    }
    Ok(x)
}

pub fn req_usize(v: &JsonValue, key: &str) -> Result<usize, String> {
    usize::try_from(req_u64(v, key)?).map_err(|_| format!("field `{key}` overflows usize"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_duplicate_keys_nonstandard_floats_depth_and_size() {
        let lim = ParseLimits {
            max_bytes: 64,
            max_depth: 3,
            ..ParseLimits::default()
        };
        assert!(matches!(
            parse_bounded("{\"a\": 1, \"a\": 2}", lim),
            Err(JsonError::DuplicateKey(_))
        ));
        assert!(matches!(
            parse_bounded("{\"x\": NaN}", lim),
            Err(JsonError::NonStandardFloat(_))
        ));
        assert!(matches!(
            parse_bounded("{\"x\": Infinity}", lim),
            Err(JsonError::NonStandardFloat(_))
        ));
        assert!(matches!(
            parse_bounded("{\"x\": -Infinity}", lim),
            Err(JsonError::NonStandardFloat(_))
        ));
        assert!(matches!(
            parse_bounded("{\"x\": 1e400}", lim),
            Err(JsonError::NonStandardFloat(_))
        ));
        assert!(matches!(
            parse_bounded("[[[[]]]]", lim),
            Err(JsonError::MaxDepthExceeded { max: 3 })
        ));
        assert!(matches!(
            parse_bounded(&" ".repeat(65), lim),
            Err(JsonError::PayloadTooLarge { size: 65, max: 64 })
        ));
        assert!(matches!(
            parse_bounded("{\"a\":1} trailing", lim),
            Err(JsonError::TrailingData(_))
        ));
    }
}
