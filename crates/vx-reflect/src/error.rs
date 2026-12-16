//! Errors with field paths.

use std::fmt;
use vx_json::pointer::escape_token;

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReflectErrorKind {
    /// The JSON value has the wrong type (`expected` and `found` are JSON type names such as
    /// `"integer"`, `"number"`, `"string"`, `"array"`, `"object"`).
    WrongType {
        /// The JSON type that was required.
        expected: &'static str,
        /// The JSON type that was given.
        found: &'static str,
    },
    /// A float with a fractional part where an integer is required.
    NotAnInteger,
    /// A number (or numeric string) that does not fit the Rust type.
    OutOfRange {
        /// The Rust type name.
        ty: &'static str,
        /// The offending value as text.
        value: String,
    },
    /// NaN or infinity where a finite number is required.
    NonFinite,
    /// An object member (or path segment) that names no field of a record.
    UnknownField {
        /// The record's field names.
        expected: &'static [&'static str],
    },
    /// A string that names no variant of an `enum_str!` enum.
    UnknownVariant {
        /// The string that was given.
        found: String,
        /// The accepted names.
        expected: &'static [&'static str],
    },
    /// A fixed-size array with the wrong number of elements.
    WrongLength {
        /// Required length.
        expected: usize,
        /// Given length.
        found: usize,
    },
    /// A map path segment naming a key that is not present.
    MissingKey,
    /// A path segment that is not a valid array index (digits, no leading zeros).
    InvalidIndex,
    /// A path index past the end of a sequence.
    IndexOutOfRange {
        /// The index.
        index: usize,
        /// The sequence length.
        len: usize,
    },
    /// A path continues into a scalar value.
    NotAContainer,
    /// A path continues through an `Option` that is `None`.
    ThroughNone,
    /// An empty segment in a dotted path (`"a..b"`, `".a"`, `"a."`).
    EmptySegment,
    /// A JSON Pointer that is syntactically invalid.
    InvalidPointer,
    /// Any other failure, described in text.
    Custom(String),
}

impl fmt::Display for ReflectErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ReflectErrorKind::*;
        match self {
            WrongType { expected, found } => write!(f, "expected {expected}, found {found}"),
            NotAnInteger => write!(f, "expected an integer, found a number with a fractional part"),
            OutOfRange { ty, value } => write!(f, "value {value} is out of range for {ty}"),
            NonFinite => write!(f, "NaN and infinite numbers are not allowed"),
            UnknownField { expected } => {
                write!(f, "unknown field (expected one of: {})", expected.join(", "))
            }
            UnknownVariant { found, expected } => {
                write!(f, "unknown variant {found:?} (expected one of: {})", expected.join(", "))
            }
            WrongLength { expected, found } => write!(f, "expected {expected} elements, found {found}"),
            MissingKey => write!(f, "no such key"),
            InvalidIndex => write!(f, "invalid array index (expected a decimal without leading zeros)"),
            IndexOutOfRange { index, len } => write!(f, "index {index} is out of range (length {len})"),
            NotAContainer => write!(f, "a scalar value has no members"),
            ThroughNone => write!(f, "the value at this path is None"),
            EmptySegment => write!(f, "empty path segment"),
            InvalidPointer => write!(f, "invalid JSON Pointer"),
            Custom(text) => f.write_str(text),
        }
    }
}

/// A reflection failure: a [`ReflectErrorKind`] and the path of the value where it happened.
///
/// The path is available as dotted text ([`ReflectError::path`], the syntax of
/// [`crate::Reflect::get_path`]) and as an RFC 6901 JSON Pointer ([`ReflectError::pointer`],
/// unambiguous even when map keys contain `.`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReflectError {
    kind: ReflectErrorKind,
    /// Path segments, innermost first (errors gain outer segments while propagating).
    rev_path: Vec<String>,
}

impl ReflectError {
    /// An error at the root path.
    pub fn new(kind: ReflectErrorKind) -> ReflectError {
        ReflectError { kind, rev_path: Vec::new() }
    }

    /// A [`ReflectErrorKind::Custom`] error at the root path.
    pub fn custom(text: impl Into<String>) -> ReflectError {
        ReflectError::new(ReflectErrorKind::Custom(text.into()))
    }

    /// Prefix the path with `segment` (used while an error propagates out of a member).
    pub fn in_segment(mut self, segment: &str) -> ReflectError {
        self.rev_path.push(segment.to_string());
        self
    }

    /// Prefix the path with an index segment.
    pub fn in_index(self, index: usize) -> ReflectError {
        self.in_segment(&index.to_string())
    }

    /// What went wrong.
    pub fn kind(&self) -> &ReflectErrorKind {
        &self.kind
    }

    /// The path segments, outermost first.
    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.rev_path.iter().rev().map(String::as_str)
    }

    /// The dotted path (`"a.b.2.c"`; `""` for the root).
    pub fn path(&self) -> String {
        self.segments().collect::<Vec<_>>().join(".")
    }

    /// The path as a JSON Pointer (`"/a/b/2/c"`; `""` for the root).
    pub fn pointer(&self) -> String {
        self.segments().map(|s| format!("/{}", escape_token(s))).collect()
    }
}

impl fmt::Display for ReflectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.rev_path.is_empty() {
            write!(f, "at root: {}", self.kind)
        } else {
            write!(f, "at `{}`: {}", self.path(), self.kind)
        }
    }
}

impl std::error::Error for ReflectError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_accumulate_outermost_first() {
        let e = ReflectError::new(ReflectErrorKind::NonFinite).in_segment("c").in_index(2).in_segment("a/b");
        assert_eq!(e.path(), "a/b.2.c");
        assert_eq!(e.pointer(), "/a~1b/2/c");
        assert_eq!(e.to_string(), "at `a/b.2.c`: NaN and infinite numbers are not allowed");
        let root = ReflectError::custom("boom");
        assert_eq!(root.to_string(), "at root: boom");
        assert_eq!(root.path(), "");
    }
}
