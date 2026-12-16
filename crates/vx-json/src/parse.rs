//! Strict (RFC 8259) and lenient JSON parsing.
//!
//! The parser is iterative (an explicit stack, no recursion), so the nesting depth is limited
//! only by [`ParseOptions::max_depth`], never by the thread's stack.

use crate::pointer::escape_token;
use crate::{Map, Number, Value};
use std::fmt;

/// Default for [`ParseOptions::max_depth`].
pub const DEFAULT_MAX_DEPTH: usize = 128;

/// Parser configuration. [`ParseOptions::strict`] (the default) accepts exactly RFC 8259 JSON;
/// [`ParseOptions::lenient`] adds comments, trailing commas, duplicate keys and a leading BOM.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseOptions {
    /// Accept `// line` and `/* block */` comments wherever whitespace is allowed.
    /// Block comments do not nest.
    pub allow_comments: bool,
    /// Accept one comma after the last element of a non-empty array or object (`[1,]`).
    pub allow_trailing_commas: bool,
    /// Accept repeated object keys; the last value wins and the key keeps its first position
    /// (the behaviour of JavaScript's `JSON.parse` and Python's `json`). When `false`, a repeated
    /// key is an error.
    pub allow_duplicate_keys: bool,
    /// Skip a UTF-8 byte order mark (EF BB BF) at the very start of the input.
    pub allow_bom: bool,
    /// Maximum number of nested arrays/objects: `[]` has depth 1, `[[]]` depth 2, a scalar 0.
    pub max_depth: usize,
}

impl ParseOptions {
    /// RFC 8259 only: no comments, no trailing commas, no duplicate keys, no BOM, depth 128.
    pub const fn strict() -> ParseOptions {
        ParseOptions {
            allow_comments: false,
            allow_trailing_commas: false,
            allow_duplicate_keys: false,
            allow_bom: false,
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }

    /// Config-file friendly: comments, trailing commas, duplicate keys (last wins) and a leading
    /// BOM are accepted; depth 128. Numbers, strings and literals are exactly as strict.
    pub const fn lenient() -> ParseOptions {
        ParseOptions {
            allow_comments: true,
            allow_trailing_commas: true,
            allow_duplicate_keys: true,
            allow_bom: true,
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }

    /// The same options with a different depth limit.
    pub const fn with_max_depth(mut self, max_depth: usize) -> ParseOptions {
        self.max_depth = max_depth;
        self
    }
}

impl Default for ParseOptions {
    fn default() -> ParseOptions {
        ParseOptions::strict()
    }
}

/// What went wrong while parsing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// The input ended where more was required.
    UnexpectedEnd,
    /// A character that cannot appear here.
    UnexpectedCharacter(char),
    /// Something starting like `true`, `false` or `null` that is not.
    InvalidLiteral,
    /// `NaN`, `Infinity` or `-Infinity`, which JSON does not allow.
    NonFiniteNumber,
    /// A malformed number; the text says which part.
    InvalidNumber(&'static str),
    /// An integer part with a superfluous leading zero (`01`, `-00`).
    LeadingZero,
    /// A number whose magnitude overflows `f64` (`1e400`).
    NumberOutOfRange,
    /// An unescaped control character (U+0000..U+001F) inside a string.
    ControlCharacterInString(u8),
    /// A backslash escape other than `\" \\ \/ \b \f \n \r \t \uXXXX`.
    InvalidEscape,
    /// `\u` not followed by four hexadecimal digits.
    InvalidUnicodeEscape,
    /// A UTF-16 surrogate escape (`\uD800`..`\uDFFF`) that is not part of a valid pair.
    LoneSurrogate(u16),
    /// A string without a closing quote (the offset is the opening quote).
    UnterminatedString,
    /// Bytes that are not valid UTF-8.
    InvalidUtf8,
    /// A comment while comments are not allowed.
    CommentNotAllowed,
    /// A `/*` comment without `*/` (the offset is the comment start).
    UnterminatedComment,
    /// A comma before `]` or `}` while trailing commas are not allowed (the offset is the comma).
    TrailingCommaNotAllowed,
    /// A repeated object key while duplicates are not allowed (the offset is the second key).
    DuplicateKey(String),
    /// More nested arrays/objects than [`ParseOptions::max_depth`] (the limit is included).
    DepthLimitExceeded(usize),
    /// Non-whitespace after the end of the top-level value.
    TrailingCharacters,
    /// An object key not followed by `:`.
    ExpectedColon,
    /// A value inside an array (`]`) or object (`}`) not followed by `,` or the closing bracket.
    ExpectedCommaOrEnd(char),
    /// Something other than a string where an object key is required.
    ExpectedKey,
    /// A byte order mark while [`ParseOptions::allow_bom`] is off.
    ByteOrderMark,
}

impl fmt::Display for ParseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ParseErrorKind::*;
        match self {
            UnexpectedEnd => write!(f, "unexpected end of input"),
            UnexpectedCharacter(c) => write!(f, "unexpected character {c:?}"),
            InvalidLiteral => write!(f, "invalid literal (expected true, false or null)"),
            NonFiniteNumber => write!(f, "NaN and Infinity are not valid JSON numbers"),
            InvalidNumber(what) => write!(f, "invalid number: {what}"),
            LeadingZero => write!(f, "invalid number: leading zeros are not allowed"),
            NumberOutOfRange => write!(f, "number is too large for a 64-bit float"),
            ControlCharacterInString(b) => {
                write!(f, "unescaped control character U+{b:04X} in string")
            }
            InvalidEscape => write!(f, "invalid escape sequence"),
            InvalidUnicodeEscape => write!(f, "invalid \\u escape (expected four hex digits)"),
            LoneSurrogate(u) => write!(f, "lone UTF-16 surrogate \\u{u:04X}"),
            UnterminatedString => write!(f, "unterminated string"),
            InvalidUtf8 => write!(f, "invalid UTF-8"),
            CommentNotAllowed => write!(f, "comments are not allowed in strict mode"),
            UnterminatedComment => write!(f, "unterminated /* comment"),
            TrailingCommaNotAllowed => write!(f, "trailing commas are not allowed in strict mode"),
            DuplicateKey(k) => write!(f, "duplicate object key {k:?}"),
            DepthLimitExceeded(n) => write!(f, "nesting depth limit of {n} exceeded"),
            TrailingCharacters => write!(f, "trailing characters after the JSON value"),
            ExpectedColon => write!(f, "expected ':' after object key"),
            ExpectedCommaOrEnd(c) => write!(f, "expected ',' or '{c}'"),
            ExpectedKey => write!(f, "expected a string object key"),
            ByteOrderMark => write!(f, "byte order mark is not allowed in strict mode"),
        }
    }
}

/// A parse failure with its location.
///
/// `line` and `column` are 1-based; `column` counts Unicode scalar values from the start of the
/// line (lines end at `\n`). `offset` is the 0-based byte offset into the input. `path` is the
/// RFC 6901 JSON Pointer of the value being parsed when the error occurred (`""` for the root):
/// for an error inside a member it includes that member (`/a/2`), for an error between members
/// (a missing comma, a bad key) it is the enclosing container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// What went wrong.
    pub kind: ParseErrorKind,
    /// 1-based line number.
    pub line: usize,
    /// 1-based column, in Unicode scalar values.
    pub column: usize,
    /// 0-based byte offset.
    pub offset: usize,
    /// JSON Pointer to the failing value.
    pub path: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at line {}, column {} (byte {}), path {:?}",
            self.kind, self.line, self.column, self.offset, self.path
        )
    }
}

impl std::error::Error for ParseError {}

/// Parse strict RFC 8259 JSON.
pub fn parse(text: &str) -> Result<Value, ParseError> {
    parse_with(text.as_bytes(), &ParseOptions::strict())
}

/// Parse with [`ParseOptions::lenient`] (comments, trailing commas, duplicate keys, BOM).
pub fn parse_lenient(text: &str) -> Result<Value, ParseError> {
    parse_with(text.as_bytes(), &ParseOptions::lenient())
}

/// Parse UTF-8 bytes with the given options. Invalid UTF-8 anywhere is an error.
pub fn parse_with(input: &[u8], options: &ParseOptions) -> Result<Value, ParseError> {
    Parser { src: input, pos: 0, opts: options, stack: Vec::new() }.run()
}

/// Compute the 1-based line and column (in Unicode scalar values) of byte `offset`.
fn line_col(src: &[u8], offset: usize) -> (usize, usize) {
    let before = &src[..offset.min(src.len())];
    let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
    let line_start = before.iter().rposition(|&b| b == b'\n').map_or(0, |p| p + 1);
    let column = before[line_start..].iter().filter(|&&b| (b & 0xC0) != 0x80).count() + 1;
    (line, column)
}

/// Whether an error path includes the member currently being parsed in the innermost container.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    /// The value at the current member position (or the root when no container is open).
    Member,
    /// The innermost open container itself.
    Container,
}

enum Frame {
    Array(Vec<Value>),
    /// The object built so far and the key of the member being parsed.
    Object(Map, String),
}

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
    opts: &'a ParseOptions,
    stack: Vec<Frame>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn err(&self, kind: ParseErrorKind, offset: usize, at: At) -> ParseError {
        let mut path = String::new();
        let n = self.stack.len();
        for (i, frame) in self.stack.iter().enumerate() {
            if i + 1 == n && at == At::Container {
                break;
            }
            path.push('/');
            match frame {
                Frame::Array(items) => path.push_str(&items.len().to_string()),
                Frame::Object(_, key) => path.push_str(&escape_token(key)),
            }
        }
        let (line, column) = line_col(self.src, offset);
        ParseError { kind, line, column, offset, path }
    }

    /// The error for an unexpected byte at `self.pos` (decoding a non-ASCII character).
    fn unexpected(&self, at: At) -> ParseError {
        let rest = &self.src[self.pos..];
        let width = match rest[0] {
            0x00..=0x7F => 1,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            _ => 4,
        };
        match std::str::from_utf8(&rest[..width.min(rest.len())]) {
            Ok(s) => match s.chars().next() {
                Some(c) => self.err(ParseErrorKind::UnexpectedCharacter(c), self.pos, at),
                None => self.err(ParseErrorKind::UnexpectedEnd, self.pos, at),
            },
            Err(_) => self.err(ParseErrorKind::InvalidUtf8, self.pos, at),
        }
    }

    fn check_utf8(&self, start: usize, end: usize, at: At) -> Result<(), ParseError> {
        match std::str::from_utf8(&self.src[start..end]) {
            Ok(_) => Ok(()),
            Err(e) => Err(self.err(ParseErrorKind::InvalidUtf8, start + e.valid_up_to(), at)),
        }
    }

    /// Skip whitespace and (when allowed) comments.
    fn skip_ws(&mut self) -> Result<(), ParseError> {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\n' | b'\r') => self.pos += 1,
                Some(b'/') => {
                    let start = self.pos;
                    match self.src.get(start + 1) {
                        Some(b'/' | b'*') if !self.opts.allow_comments => {
                            return Err(self.err(ParseErrorKind::CommentNotAllowed, start, At::Container));
                        }
                        Some(b'/') => {
                            let mut end = start + 2;
                            while end < self.src.len() && self.src[end] != b'\n' {
                                end += 1;
                            }
                            self.check_utf8(start, end, At::Container)?;
                            self.pos = end;
                        }
                        Some(b'*') => {
                            let body = &self.src[start + 2..];
                            match body.windows(2).position(|w| w == b"*/") {
                                Some(p) => {
                                    let end = start + 2 + p;
                                    self.check_utf8(start, end, At::Container)?;
                                    self.pos = end + 2;
                                }
                                None => {
                                    return Err(self.err(
                                        ParseErrorKind::UnterminatedComment,
                                        start,
                                        At::Container,
                                    ));
                                }
                            }
                        }
                        // A lone '/': let the caller report it as an unexpected character.
                        _ => return Ok(()),
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn run(mut self) -> Result<Value, ParseError> {
        if self.src.starts_with(&[0xEF, 0xBB, 0xBF]) {
            if !self.opts.allow_bom {
                return Err(self.err(ParseErrorKind::ByteOrderMark, 0, At::Member));
            }
            self.pos = 3;
        }
        self.skip_ws()?;
        let root = 'value: loop {
            // Parse the start of a value at `self.pos` (whitespace already skipped).
            let mut v = match self.peek() {
                None => return Err(self.err(ParseErrorKind::UnexpectedEnd, self.pos, At::Member)),
                Some(open @ (b'[' | b'{')) => {
                    if self.stack.len() >= self.opts.max_depth {
                        return Err(self.err(
                            ParseErrorKind::DepthLimitExceeded(self.opts.max_depth),
                            self.pos,
                            At::Member,
                        ));
                    }
                    self.pos += 1;
                    self.skip_ws()?;
                    if open == b'[' {
                        if self.peek() == Some(b']') {
                            self.pos += 1;
                            Value::Array(Vec::new())
                        } else {
                            self.stack.push(Frame::Array(Vec::new()));
                            continue 'value;
                        }
                    } else if self.peek() == Some(b'}') {
                        self.pos += 1;
                        Value::Object(Map::new())
                    } else {
                        self.stack.push(Frame::Object(Map::new(), String::new()));
                        self.parse_key()?;
                        continue 'value;
                    }
                }
                Some(b'"') => Value::String(self.parse_string(At::Member)?),
                Some(b'-' | b'0'..=b'9') => Value::Number(self.parse_number()?),
                Some(b't') => self.parse_literal(b"true", Value::Bool(true))?,
                Some(b'f') => self.parse_literal(b"false", Value::Bool(false))?,
                Some(b'n') => self.parse_literal(b"null", Value::Null)?,
                Some(b'N' | b'I')
                    if self.src[self.pos..].starts_with(b"NaN")
                        || self.src[self.pos..].starts_with(b"Infinity") =>
                {
                    return Err(self.err(ParseErrorKind::NonFiniteNumber, self.pos, At::Member));
                }
                Some(_) => return Err(self.unexpected(At::Member)),
            };
            // Attach completed values to their containers, closing containers as they end.
            loop {
                match self.stack.last_mut() {
                    None => break 'value v,
                    Some(Frame::Array(items)) => items.push(v),
                    Some(Frame::Object(map, key)) => {
                        // Duplicates were handled when the key was read.
                        map.insert(std::mem::take(key), v);
                    }
                }
                let is_array = matches!(self.stack.last(), Some(Frame::Array(_)));
                let close = if is_array { b']' } else { b'}' };
                self.skip_ws()?;
                match self.peek() {
                    Some(b',') => {
                        let comma = self.pos;
                        self.pos += 1;
                        self.skip_ws()?;
                        if self.peek() == Some(close) {
                            if !self.opts.allow_trailing_commas {
                                return Err(self.err(
                                    ParseErrorKind::TrailingCommaNotAllowed,
                                    comma,
                                    At::Container,
                                ));
                            }
                            self.pos += 1;
                            v = self.pop_container();
                            continue;
                        }
                        if !is_array {
                            self.parse_key()?;
                        }
                        continue 'value;
                    }
                    Some(c) if c == close => {
                        self.pos += 1;
                        v = self.pop_container();
                    }
                    None => {
                        return Err(self.err(ParseErrorKind::UnexpectedEnd, self.pos, At::Container));
                    }
                    Some(_) => {
                        return Err(self.err(
                            ParseErrorKind::ExpectedCommaOrEnd(close as char),
                            self.pos,
                            At::Container,
                        ));
                    }
                }
            }
        };
        self.skip_ws()?;
        if self.pos < self.src.len() {
            return Err(self.err(ParseErrorKind::TrailingCharacters, self.pos, At::Member));
        }
        Ok(root)
    }

    fn pop_container(&mut self) -> Value {
        match self.stack.pop() {
            Some(Frame::Array(items)) => Value::Array(items),
            Some(Frame::Object(map, _)) => Value::Object(map),
            // Only called with an open container on the stack.
            None => Value::Null,
        }
    }

    /// Read an object key and the following `:`. The innermost frame is an object.
    fn parse_key(&mut self) -> Result<(), ParseError> {
        match self.peek() {
            Some(b'"') => {}
            None => return Err(self.err(ParseErrorKind::UnexpectedEnd, self.pos, At::Container)),
            Some(_) => return Err(self.err(ParseErrorKind::ExpectedKey, self.pos, At::Container)),
        }
        let key_start = self.pos;
        let key = self.parse_string(At::Container)?;
        let mut duplicate = false;
        if let Some(Frame::Object(map, current)) = self.stack.last_mut() {
            duplicate = map.contains_key(&key);
            *current = key;
        }
        if duplicate && !self.opts.allow_duplicate_keys {
            let key = match self.stack.last() {
                Some(Frame::Object(_, k)) => k.clone(),
                _ => String::new(),
            };
            return Err(self.err(ParseErrorKind::DuplicateKey(key), key_start, At::Member));
        }
        self.skip_ws()?;
        match self.peek() {
            Some(b':') => self.pos += 1,
            None => return Err(self.err(ParseErrorKind::UnexpectedEnd, self.pos, At::Member)),
            Some(_) => return Err(self.err(ParseErrorKind::ExpectedColon, self.pos, At::Member)),
        }
        self.skip_ws()
    }

    fn parse_literal(&mut self, word: &[u8], v: Value) -> Result<Value, ParseError> {
        if self.src[self.pos..].starts_with(word) {
            self.pos += word.len();
            Ok(v)
        } else {
            Err(self.err(ParseErrorKind::InvalidLiteral, self.pos, At::Member))
        }
    }

    fn skip_digits(&mut self) {
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
    }

    fn parse_number(&mut self) -> Result<Number, ParseError> {
        let start = self.pos;
        let negative = self.peek() == Some(b'-');
        if negative {
            self.pos += 1;
        }
        let int_start = self.pos;
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.err(ParseErrorKind::LeadingZero, start, At::Member));
                }
            }
            Some(b'1'..=b'9') => self.skip_digits(),
            _ if negative && self.src[self.pos..].starts_with(b"Infinity") => {
                return Err(self.err(ParseErrorKind::NonFiniteNumber, start, At::Member));
            }
            _ => {
                return Err(self.err(
                    ParseErrorKind::InvalidNumber("expected a digit"),
                    self.pos,
                    At::Member,
                ));
            }
        }
        let int_end = self.pos;
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err(
                    ParseErrorKind::InvalidNumber("expected a digit after '.'"),
                    self.pos,
                    At::Member,
                ));
            }
            self.skip_digits();
            is_float = true;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err(
                    ParseErrorKind::InvalidNumber("expected a digit in the exponent"),
                    self.pos,
                    At::Member,
                ));
            }
            self.skip_digits();
            is_float = true;
        }
        if !is_float {
            let mut magnitude: u64 = 0;
            let mut overflow = false;
            for &d in &self.src[int_start..int_end] {
                match magnitude.checked_mul(10).and_then(|m| m.checked_add(u64::from(d - b'0'))) {
                    Some(m) => magnitude = m,
                    None => {
                        overflow = true;
                        break;
                    }
                }
            }
            if !overflow {
                if !negative {
                    return Ok(Number::from_u64(magnitude));
                }
                if magnitude <= 1u64 << 63 {
                    return Ok(Number::from_i64((-(magnitude as i128)) as i64));
                }
            }
            // Integers outside i64::MIN..=u64::MAX fall through to the nearest f64.
        }
        // The token is ASCII by construction.
        let text = std::str::from_utf8(&self.src[start..self.pos]).unwrap_or("");
        match text.parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(Number::from_f64(f)),
            Ok(_) => Err(self.err(ParseErrorKind::NumberOutOfRange, start, At::Member)),
            Err(_) => Err(self.err(ParseErrorKind::InvalidNumber("malformed"), start, At::Member)),
        }
    }

    /// Append the raw bytes `run..self.pos` (no escapes, no quotes) to `out`, validating UTF-8.
    fn flush(&self, out: &mut String, run: usize, at: At) -> Result<(), ParseError> {
        match std::str::from_utf8(&self.src[run..self.pos]) {
            Ok(s) => {
                out.push_str(s);
                Ok(())
            }
            Err(e) => Err(self.err(ParseErrorKind::InvalidUtf8, run + e.valid_up_to(), at)),
        }
    }

    fn parse_string(&mut self, at: At) -> Result<String, ParseError> {
        let open = self.pos;
        self.pos += 1;
        let mut out = String::new();
        let mut run = self.pos;
        loop {
            let Some(b) = self.peek() else {
                self.flush(&mut out, run, at)?;
                return Err(self.err(ParseErrorKind::UnterminatedString, open, at));
            };
            match b {
                b'"' => {
                    self.flush(&mut out, run, at)?;
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.flush(&mut out, run, at)?;
                    self.parse_escape(&mut out, open, at)?;
                    run = self.pos;
                }
                0x00..=0x1F => {
                    self.flush(&mut out, run, at)?;
                    return Err(self.err(ParseErrorKind::ControlCharacterInString(b), self.pos, at));
                }
                _ => self.pos += 1,
            }
        }
    }

    /// Four hex digits at `self.pos`; errors point at the escape start `esc`.
    fn hex4(&mut self, esc: usize, at: At) -> Result<u32, ParseError> {
        let mut v = 0u32;
        for i in 0..4 {
            let d = match self.src.get(self.pos + i) {
                Some(&b) => (b as char).to_digit(16),
                None => None,
            };
            match d {
                Some(d) => v = v * 16 + d,
                None => return Err(self.err(ParseErrorKind::InvalidUnicodeEscape, esc, at)),
            }
        }
        self.pos += 4;
        Ok(v)
    }

    fn parse_escape(&mut self, out: &mut String, open: usize, at: At) -> Result<(), ParseError> {
        let esc = self.pos;
        let Some(&c) = self.src.get(esc + 1) else {
            return Err(self.err(ParseErrorKind::UnterminatedString, open, at));
        };
        self.pos = esc + 2;
        let ch = match c {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let first = self.hex4(esc, at)?;
                let code = match first {
                    0xD800..=0xDBFF => {
                        if self.src.get(self.pos) == Some(&b'\\') && self.src.get(self.pos + 1) == Some(&b'u')
                        {
                            let second_esc = self.pos;
                            self.pos += 2;
                            let second = self.hex4(second_esc, at)?;
                            if !(0xDC00..=0xDFFF).contains(&second) {
                                return Err(self.err(ParseErrorKind::LoneSurrogate(first as u16), esc, at));
                            }
                            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                        } else {
                            return Err(self.err(ParseErrorKind::LoneSurrogate(first as u16), esc, at));
                        }
                    }
                    0xDC00..=0xDFFF => {
                        return Err(self.err(ParseErrorKind::LoneSurrogate(first as u16), esc, at));
                    }
                    other => other,
                };
                match char::from_u32(code) {
                    Some(ch) => ch,
                    None => return Err(self.err(ParseErrorKind::InvalidUnicodeEscape, esc, at)),
                }
            }
            _ => return Err(self.err(ParseErrorKind::InvalidEscape, esc, at)),
        };
        out.push(ch);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(s: &str) -> ParseErrorKind {
        parse(s).unwrap_err().kind
    }

    #[test]
    fn line_and_column() {
        assert_eq!(line_col(b"ab\ncd", 4), (2, 2));
        assert_eq!(line_col("é\nxé!".as_bytes(), 6), (2, 3));
        assert_eq!(line_col(b"", 0), (1, 1));
    }

    #[test]
    fn scalars() {
        assert_eq!(parse("true"), Ok(Value::Bool(true)));
        assert_eq!(parse(" null "), Ok(Value::Null));
        assert_eq!(parse("\"a\\u00e9\\ud83d\\ude00\""), Ok(Value::from("aé😀")));
        assert!(parse("-0").unwrap().is_identical(&Value::from(0)));
        assert!(parse("-0.0").unwrap().is_identical(&Value::from(-0.0)));
        assert_eq!(parse("18446744073709551615"), Ok(Value::from(u64::MAX)));
        assert_eq!(parse("-9223372036854775808"), Ok(Value::from(i64::MIN)));
        assert!(parse("18446744073709551616").unwrap().is_identical(&Value::from(18446744073709551616.0)));
        assert!(parse("-9223372036854775809").unwrap().is_identical(&Value::from(-9223372036854775809.0)));
        assert!(parse("1E2").unwrap().is_identical(&Value::from(100.0)));
        assert!(parse("1e-400").unwrap().is_identical(&Value::from(0.0)));
    }

    #[test]
    fn error_kinds() {
        use ParseErrorKind::*;
        assert_eq!(kind(""), UnexpectedEnd);
        assert_eq!(kind("01"), LeadingZero);
        assert_eq!(kind("-01"), LeadingZero);
        assert_eq!(kind("1."), InvalidNumber("expected a digit after '.'"));
        assert_eq!(kind("1e"), InvalidNumber("expected a digit in the exponent"));
        assert_eq!(kind("-"), InvalidNumber("expected a digit"));
        assert_eq!(kind("NaN"), NonFiniteNumber);
        assert_eq!(kind("-Infinity"), NonFiniteNumber);
        assert_eq!(kind("1e400"), NumberOutOfRange);
        assert_eq!(kind("tru"), InvalidLiteral);
        assert_eq!(kind("\"\\x\""), InvalidEscape);
        assert_eq!(kind("\"\\u12\""), InvalidUnicodeEscape);
        assert_eq!(kind("\"\\ud800\""), LoneSurrogate(0xD800));
        assert_eq!(kind("\"\\udc00\""), LoneSurrogate(0xDC00));
        assert_eq!(kind("\"\\ud800\\u0041\""), LoneSurrogate(0xD800));
        assert_eq!(kind("\"a\tb\""), ControlCharacterInString(9));
        assert_eq!(kind("\"abc"), UnterminatedString);
        assert_eq!(kind("[1,]"), TrailingCommaNotAllowed);
        assert_eq!(kind("[1 2]"), ExpectedCommaOrEnd(']'));
        assert_eq!(kind("{\"a\" 1}"), ExpectedColon);
        assert_eq!(kind("{1:1}"), ExpectedKey);
        assert_eq!(kind("{\"a\":1,\"a\":2}"), DuplicateKey("a".into()));
        assert_eq!(kind("1 2"), TrailingCharacters);
        assert_eq!(kind("// c\n1"), CommentNotAllowed);
        assert_eq!(kind("\u{feff}1"), ByteOrderMark);
        assert_eq!(kind("é"), UnexpectedCharacter('é'));
        assert_eq!(parse_with(b"\"\xff\"", &ParseOptions::strict()).unwrap_err().kind, InvalidUtf8);
        assert_eq!(parse_with(b"\xff", &ParseOptions::strict()).unwrap_err().kind, InvalidUtf8);
        assert_eq!(parse_lenient("/* x").unwrap_err().kind, UnterminatedComment);
    }

    #[test]
    fn error_locations_and_paths() {
        let e = parse("{\n  \"a\": [1, 2, tru]\n}").unwrap_err();
        assert_eq!((e.line, e.column, e.offset, e.path.as_str()), (2, 15, 16, "/a/2"));
        let e = parse("{\"a\": {\"b/c\": [1 2]}}").unwrap_err();
        assert_eq!(e.path, "/a/b~1c");
        let e = parse("{\"x\": 1, \"x\": 2}").unwrap_err();
        assert_eq!((e.offset, e.path.as_str()), (9, "/x"));
        let e = parse("[[[]]]").unwrap();
        assert_eq!(e, Value::Array(vec![Value::Array(vec![Value::Array(vec![])])]));
        let e = parse_with(b"[[[]]]", &ParseOptions::strict().with_max_depth(2)).unwrap_err();
        assert_eq!((e.kind, e.path.as_str(), e.offset), (ParseErrorKind::DepthLimitExceeded(2), "/0/0", 2));
        assert!(parse_with(b"[[]]", &ParseOptions::strict().with_max_depth(2)).is_ok());
        assert!(parse_with(b"1", &ParseOptions::strict().with_max_depth(0)).is_ok());
    }

    #[test]
    fn lenient_features() {
        let v = parse_lenient("\u{feff}// header\n{ /* c */ \"a\": [1, 2, ], \"b\": 1, \"b\": 2, } // tail")
            .unwrap();
        assert_eq!(v.get("a"), Some(&Value::from(vec![Value::from(1), Value::from(2)])));
        assert_eq!(v.get("b"), Some(&Value::from(2)));
        assert_eq!(v.as_object().map(|m| m.keys().collect::<Vec<_>>()), Some(vec!["a", "b"]));
        assert!(parse_lenient("[,]").is_err());
        assert!(parse_lenient("[1,,2]").is_err());
        assert!(parse_lenient("{,}").is_err());
        assert!(parse_lenient("[1]/").is_err());
        assert!(parse_lenient("01").is_err());
    }

    #[test]
    fn deep_nesting_does_not_recurse() {
        let depth = 100_000;
        let text = "[".repeat(depth) + &"]".repeat(depth);
        let opts = ParseOptions::strict().with_max_depth(depth);
        let mut v = parse_with(text.as_bytes(), &opts).unwrap();
        // Dismantle iteratively so the test does not overflow on drop.
        let mut n = 0;
        while let Value::Array(mut a) = v {
            n += 1;
            v = a.pop().unwrap_or(Value::Null);
        }
        assert_eq!(n, depth);
        assert!(parse_with(text.as_bytes(), &opts.with_max_depth(depth - 1)).is_err());
    }
}
