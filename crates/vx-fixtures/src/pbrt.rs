//! A pbrt-v4 scene-file subset reader for the W-LIT interior scenes (`crate::lit_pbrt`):
//! triangle geometry, its transforms and its named materials.
//!
//! Dev, test and benchmark use only (this crate's rule). It reads what the pinned
//! `pbrt-v4-scenes` files use (tools/m1/w-lit-pbrt.pins) and refuses everything else with a typed
//! [`PbrtError`]; it never panics on bad input (tests: hand-made scenes, malformed variants and
//! random mutations). Semantics follow pbrt-v4 (`src/pbrt/parser.cpp`, `scene.cpp`) for the
//! subset; where this reader is stricter or differs it says so below.
//!
//! # Tokens
//!
//! Whitespace separates tokens; `#` starts a comment to the end of the line; `"..."` is a
//! string (a newline or a backslash inside one is refused: pbrt's escapes are not supported and
//! no pinned file uses them); `[` and `]` are tokens; anything else runs to the next whitespace,
//! quote or bracket. Bytes outside printable ASCII are refused outside strings and comments.
//! Numbers may use only `0-9 + - . e E`, must contain a digit and must parse to a finite f64
//! (the nearest double to the text; pbrt-v4 rounds to `Float`, binary32: a deviation below
//! 1e-7 relative, far below one voxel). Integer values must match `-?[0-9]+` and fit an i32.
//! Bare `true`/`false` are bools.
//!
//! # Directives
//!
//! Handled: `WorldBegin` (once; the transform becomes the identity), `AttributeBegin` and
//! `AttributeEnd` (push and pop the transform, material, area light, reverse orientation),
//! `Transform [16 numbers]` (replaces the transform with the transpose of the numbers read row
//! by row, as pbrt: `M[i][j] = t[4j + i]`; the bottom row must be 0 0 0 1), `Rotate angle x y z`
//! and `Scale x y z` (post-multiply, pbrt's matrices; sin and cos from `vx_core::dmath`),
//! `ReverseOrientation` (toggles a flag: orientation does not change voxels; recorded),
//! `NamedMaterial` (forward references resolve at the end, as pbrt), `MakeNamedMaterial`
//! (needs `"string type"`; redefining a name is an error), `Include` (read inline, no
//! attribute push), `Shape`, and `AreaLightSource` (sets the area-light flag; the shapes that
//! follow are voxelised like any other shape and counted).
//!
//! Skipped (parsed, parameters checked for syntax, counted): `Camera`, `Film`, `Sampler`,
//! `Integrator`, `LookAt` (before `WorldBegin`), `Texture` and `LightSource` (after it). They
//! do not change geometry: before `WorldBegin` the transform only places the camera, and
//! `WorldBegin` resets it.
//!
//! Every other pbrt-v4 directive is [`PbrtErrorKind::Unsupported`] (`Translate`, `Material`,
//! `ObjectBegin`, `ObjectInstance`, `CoordSysTransform`, ...); a word that is no pbrt-v4
//! directive is [`PbrtErrorKind::UnknownDirective`]. Directives in the wrong block (a shape
//! before `WorldBegin`, a camera after it) are [`PbrtErrorKind::Placement`].
//!
//! # Shapes
//!
//! * `plymesh`: `"string filename"` (a PLY read by `crate::ply`), optional `"texture alpha"`
//!   (ignored: whole triangles are kept; counted).
//! * `trianglemesh`: `"point3 P"`, `"integer indices"` (may be absent only for exactly 3
//!   vertices, as pbrt), optional `"normal N"` and `"point2 uv"` (counts checked, values unused)
//!   and `"texture alpha"` (as above).
//! * `loopsubdiv`: `"integer levels"` (default 3, as pbrt), `"integer indices"`, `"point3 P"`;
//!   subdivided by `crate::loop_subdiv` in object space, then transformed (as pbrt).
//!
//! Any other parameter (pbrt reports unused parameters as errors) or shape type is refused, as
//! is a shape without a `NamedMaterial`. Object-space points are transformed as
//! `x' = m[0][0]·x + m[0][1]·y + m[0][2]·z + m[0][3]` (left to right, f64, no fused
//! multiply-add); products of matrices sum `k = 0..3` left to right.
//!
//! # Paths
//!
//! Every path is relative to the directory of the top scene file (pbrt-v4's search
//! directory), for `Include` and for PLY file names. The task text for this reader asked for
//! includes relative to the including file; the two readings agree whenever the including file
//! sits in the search directory, and an `Include` in any other file is refused, so every
//! accepted scene reads the same under both. A path must be plain: segments of
//! `A-Z a-z 0-9 . _ -`, no empty, `.` or `..` segment, not absolute. Includes nest at most 16
//! deep. Files are read through a callback, so the caller decides how (and checks pins).

use std::collections::BTreeMap;

use crate::gltf::{Triangle, TriangleMesh};
use crate::loop_subdiv::{SubdivError, loop_subdivide};
use crate::ply::{PlyError, read_ply};

/// What went wrong (see [`PbrtError`] for where).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PbrtErrorKind {
    /// The file callback failed (its message).
    Read(String),
    /// A token-level or grammar error.
    Syntax(String),
    /// A word that is no pbrt-v4 directive.
    UnknownDirective(String),
    /// A pbrt-v4 feature outside the subset (what).
    Unsupported(String),
    /// A directive in the wrong block (which).
    Placement(String),
    /// Unbalanced `AttributeBegin`/`AttributeEnd`, or no `WorldBegin`.
    Nesting(String),
    /// A shape type this reader does not read.
    Shape(String),
    /// A missing, repeated, mistyped or malformed parameter (what).
    Param(String),
    /// A path that is not plain and relative.
    Path(String),
    /// A transform that is not affine, or a zero rotation axis.
    Transform(String),
    /// An undefined or redefined named material, or a shape without one.
    Material(String),
    /// A triangle mesh with bad indices or counts.
    Mesh(String),
    /// The PLY reader refused the file.
    Ply(PlyError),
    /// Loop subdivision refused the control mesh.
    Subdiv(SubdivError),
}

/// A refused scene: the file and line where the reader stopped, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PbrtError {
    /// Path of the file (relative, as read).
    pub file: String,
    /// 1-based line (0 when the error has no line, e.g. at the end).
    pub line: u32,
    /// What went wrong.
    pub kind: PbrtErrorKind,
}

impl core::fmt::Display for PbrtError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}:{}: ", self.file, self.line)?;
        match &self.kind {
            PbrtErrorKind::Read(m) => write!(f, "cannot read: {m}"),
            PbrtErrorKind::Syntax(m) => write!(f, "syntax: {m}"),
            PbrtErrorKind::UnknownDirective(d) => write!(f, "unknown directive {d:?}"),
            PbrtErrorKind::Unsupported(m) => write!(f, "unsupported: {m}"),
            PbrtErrorKind::Placement(m) => write!(f, "misplaced directive: {m}"),
            PbrtErrorKind::Nesting(m) => write!(f, "nesting: {m}"),
            PbrtErrorKind::Shape(s) => write!(f, "unsupported shape {s:?}"),
            PbrtErrorKind::Param(m) => write!(f, "parameter: {m}"),
            PbrtErrorKind::Path(p) => write!(f, "bad path {p:?}"),
            PbrtErrorKind::Transform(m) => write!(f, "transform: {m}"),
            PbrtErrorKind::Material(m) => write!(f, "material: {m}"),
            PbrtErrorKind::Mesh(m) => write!(f, "mesh: {m}"),
            PbrtErrorKind::Ply(e) => write!(f, "{e}"),
            PbrtErrorKind::Subdiv(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PbrtError {}

/// A named material, in `MakeNamedMaterial` order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PbrtMaterial {
    /// Its name.
    pub name: String,
    /// Its `"string type"` (e.g. `diffuse`, `dielectric`).
    pub kind: String,
}

/// One `Shape` directive, in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PbrtShape {
    /// `plymesh`, `trianglemesh` or `loopsubdiv`.
    pub kind: &'static str,
    /// The scene file and line of the directive.
    pub file: String,
    /// Line of the `Shape` token.
    pub line: u32,
    /// The PLY file (plymesh).
    pub source: Option<String>,
    /// Index of its first triangle in [`PbrtScene::mesh`].
    pub first_triangle: u32,
    /// Triangles it produced.
    pub triangles: u32,
    /// Control triangles (loopsubdiv).
    pub control_triangles: u32,
    /// Subdivision levels (loopsubdiv).
    pub levels: u32,
    /// Index into [`PbrtScene::materials`].
    pub material: u32,
    /// Inside an `AreaLightSource` (emissive).
    pub area_light: bool,
    /// Has a `"texture alpha"` (ignored).
    pub alpha_texture: bool,
    /// `ReverseOrientation` in effect.
    pub reverse_orientation: bool,
    /// A `Rotate` since the last `Transform` or `WorldBegin` (its sin and cos round
    /// differently in other implementations; the W-LIT pins have none on geometry).
    pub rotated: bool,
}

/// A parsed scene.
#[derive(Clone, Debug, PartialEq)]
pub struct PbrtScene {
    /// World-space triangles; `material` indexes [`PbrtScene::materials`].
    pub mesh: TriangleMesh,
    /// Named materials in definition order.
    pub materials: Vec<PbrtMaterial>,
    /// The `LookAt` eye (world space), when the camera is set by `LookAt` as described in
    /// [`parse_scene`].
    pub camera_eye: Option<[f64; 3]>,
    /// Every shape in file order.
    pub shapes: Vec<PbrtShape>,
    /// Every file read, in first-read order.
    pub files: Vec<String>,
    /// Skipped directives and how often they occurred.
    pub skipped: BTreeMap<String, u32>,
}

/// A 4x4 matrix, `m[row][col]`.
pub type Mat4 = [[f64; 4]; 4];

/// The identity.
pub const IDENTITY: Mat4 =
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// `a · b`, each entry summed over `k = 0..3` left to right.
pub fn mat_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut c = [[0.0; 4]; 4];
    for (i, row) in c.iter_mut().enumerate() {
        for (j, e) in row.iter_mut().enumerate() {
            *e = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j];
        }
    }
    c
}

/// Applies an affine `m` to a point (module documentation for the order).
#[inline]
pub fn transform_point(m: &Mat4, p: [f64; 3]) -> [f64; 3] {
    let r = |i: usize| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3];
    [r(0), r(1), r(2)]
}

/// pbrt-v4's `Rotate(theta, axis)` matrix (degrees; the axis is normalised by its length).
pub fn rotate_matrix(theta_deg: f64, axis: [f64; 3]) -> Option<Mat4> {
    let len = vx_core::dmath::sqrt(axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]);
    if len == 0.0 || !len.is_finite() {
        return None;
    }
    let a = [axis[0] / len, axis[1] / len, axis[2] / len];
    let (s, c) = vx_core::dmath::sin_cos(theta_deg * (core::f64::consts::PI / 180.0));
    let mut m = IDENTITY;
    m[0][0] = a[0] * a[0] + (1.0 - a[0] * a[0]) * c;
    m[0][1] = a[0] * a[1] * (1.0 - c) - a[2] * s;
    m[0][2] = a[0] * a[2] * (1.0 - c) + a[1] * s;
    m[1][0] = a[0] * a[1] * (1.0 - c) + a[2] * s;
    m[1][1] = a[1] * a[1] + (1.0 - a[1] * a[1]) * c;
    m[1][2] = a[1] * a[2] * (1.0 - c) - a[0] * s;
    m[2][0] = a[0] * a[2] * (1.0 - c) - a[1] * s;
    m[2][1] = a[1] * a[2] * (1.0 - c) + a[0] * s;
    m[2][2] = a[2] * a[2] + (1.0 - a[2] * a[2]) * c;
    Some(m)
}

/// Directives of pbrt-v4 this reader does not support (refused as such).
const PBRT_OTHER_DIRECTIVES: [&str; 22] = [
    "Accelerator",
    "ActiveTransform",
    "Attribute",
    "ColorSpace",
    "ConcatTransform",
    "CoordinateSystem",
    "CoordSysTransform",
    "Identity",
    "Import",
    "MakeNamedMedium",
    "Material",
    "MediumInterface",
    "ObjectBegin",
    "ObjectEnd",
    "ObjectInstance",
    "Option",
    "PixelFilter",
    "TransformBegin",
    "TransformEnd",
    "TransformTimes",
    "Translate",
    "WorldEnd",
];

/// pbrt-v4 parameter types.
const PARAM_TYPES: [&str; 17] = [
    "integer",
    "float",
    "point2",
    "vector2",
    "point3",
    "vector3",
    "normal",
    "normal3",
    "point",
    "vector",
    "rgb",
    "color",
    "spectrum",
    "blackbody",
    "string",
    "texture",
    "bool",
];

const MAX_INCLUDE_DEPTH: usize = 16;

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Str(String),
    Open,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
enum Val {
    Num { v: f64, int: Option<i32> },
    Str(String),
    Bool(bool),
}

struct Param {
    ty: String,
    name: String,
    vals: Vec<Val>,
    used: bool,
}

struct Lexer {
    path: String,
    src: Vec<u8>,
    pos: usize,
    line: u32,
    peeked: Option<(Tok, u32)>,
}

impl Lexer {
    fn err(&self, line: u32, kind: PbrtErrorKind) -> PbrtError {
        PbrtError { file: self.path.clone(), line, kind }
    }

    fn lex(&mut self) -> Result<Option<(Tok, u32)>, PbrtError> {
        loop {
            let Some(&b) = self.src.get(self.pos) else { return Ok(None) };
            match b {
                b'\n' => {
                    self.line += 1;
                    self.pos += 1;
                }
                b' ' | b'\t' | b'\r' => self.pos += 1,
                b'#' => {
                    while self.pos < self.src.len() && self.src[self.pos] != b'\n' {
                        self.pos += 1;
                    }
                }
                _ => break,
            }
        }
        let line = self.line;
        let b = self.src[self.pos];
        match b {
            b'[' => {
                self.pos += 1;
                Ok(Some((Tok::Open, line)))
            }
            b']' => {
                self.pos += 1;
                Ok(Some((Tok::Close, line)))
            }
            b'"' => {
                let start = self.pos + 1;
                let mut i = start;
                loop {
                    match self.src.get(i) {
                        None => {
                            return Err(self.err(line, PbrtErrorKind::Syntax("unterminated string".into())));
                        }
                        Some(b'"') => break,
                        Some(b'\n') => {
                            return Err(self.err(line, PbrtErrorKind::Syntax("newline in a string".into())));
                        }
                        Some(b'\\') => {
                            return Err(
                                self.err(line, PbrtErrorKind::Unsupported("backslash in a string".into()))
                            );
                        }
                        Some(_) => i += 1,
                    }
                }
                let s = core::str::from_utf8(&self.src[start..i])
                    .map_err(|_| self.err(line, PbrtErrorKind::Syntax("string is not UTF-8".into())))?
                    .to_string();
                self.pos = i + 1;
                Ok(Some((Tok::Str(s), line)))
            }
            _ => {
                let start = self.pos;
                while let Some(&c) = self.src.get(self.pos) {
                    if matches!(c, b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'[' | b']') {
                        break;
                    }
                    if !(0x21..0x7f).contains(&c) {
                        return Err(
                            self.err(line, PbrtErrorKind::Syntax(format!("byte 0x{c:02x} outside a string")))
                        );
                    }
                    self.pos += 1;
                }
                let w = core::str::from_utf8(&self.src[start..self.pos]).expect("ASCII").to_string();
                Ok(Some((Tok::Word(w), line)))
            }
        }
    }

    fn next(&mut self) -> Result<Option<(Tok, u32)>, PbrtError> {
        match self.peeked.take() {
            Some(t) => Ok(Some(t)),
            None => self.lex(),
        }
    }

    fn peek(&mut self) -> Result<Option<&(Tok, u32)>, PbrtError> {
        if self.peeked.is_none() {
            self.peeked = self.lex()?;
        }
        Ok(self.peeked.as_ref())
    }

    fn required(&mut self, what: &str, line: u32) -> Result<(Tok, u32), PbrtError> {
        self.next()?
            .ok_or_else(|| self.err(line, PbrtErrorKind::Syntax(format!("end of file, expected {what}"))))
    }

    fn string(&mut self, line: u32) -> Result<String, PbrtError> {
        match self.required("a string", line)? {
            (Tok::Str(s), _) => Ok(s),
            (t, l) => Err(self.err(l, PbrtErrorKind::Syntax(format!("expected a string, got {t:?}")))),
        }
    }

    fn number(&mut self, line: u32) -> Result<f64, PbrtError> {
        match self.required("a number", line)? {
            (Tok::Word(w), l) => match parse_value(&w) {
                Some(Val::Num { v, .. }) => Ok(v),
                _ => Err(self.err(l, PbrtErrorKind::Syntax(format!("expected a number, got {w:?}")))),
            },
            (t, l) => Err(self.err(l, PbrtErrorKind::Syntax(format!("expected a number, got {t:?}")))),
        }
    }

    fn numbers<const N: usize>(&mut self, line: u32) -> Result<[f64; N], PbrtError> {
        let mut out = [0.0; N];
        for o in &mut out {
            *o = self.number(line)?;
        }
        Ok(out)
    }

    /// A parameter list: `"type name" value` pairs while the next token is a string.
    fn params(&mut self) -> Result<Vec<Param>, PbrtError> {
        let mut out: Vec<Param> = Vec::new();
        while let Some((Tok::Str(_), _)) = self.peek()? {
            let Some((Tok::Str(decl), dl)) = self.next()? else { unreachable!("peeked a string") };
            let w: Vec<&str> = decl.split_ascii_whitespace().collect();
            if w.len() != 2 {
                return Err(self.err(dl, PbrtErrorKind::Param(format!("declaration {decl:?}"))));
            }
            if !PARAM_TYPES.contains(&w[0]) {
                return Err(self.err(dl, PbrtErrorKind::Param(format!("unknown type in {decl:?}"))));
            }
            if out.iter().any(|p| p.name == w[1]) {
                return Err(self.err(dl, PbrtErrorKind::Param(format!("{:?} given twice", w[1]))));
            }
            let mut vals = Vec::new();
            match self.required("a parameter value", dl)? {
                (Tok::Open, _) => loop {
                    match self.required("]", dl)? {
                        (Tok::Close, _) => break,
                        (Tok::Str(s), _) => vals.push(Val::Str(s)),
                        (Tok::Word(x), l) => {
                            vals.push(parse_value(&x).ok_or_else(|| {
                                self.err(l, PbrtErrorKind::Syntax(format!("bad value {x:?}")))
                            })?)
                        }
                        (Tok::Open, l) => return Err(self.err(l, PbrtErrorKind::Syntax("nested [".into()))),
                    }
                },
                (Tok::Str(s), _) => vals.push(Val::Str(s)),
                (Tok::Word(x), l) => vals.push(
                    parse_value(&x)
                        .ok_or_else(|| self.err(l, PbrtErrorKind::Syntax(format!("bad value {x:?}"))))?,
                ),
                (Tok::Close, l) => return Err(self.err(l, PbrtErrorKind::Syntax("unexpected ]".into()))),
            }
            out.push(Param { ty: w[0].to_string(), name: w[1].to_string(), vals, used: false });
        }
        Ok(out)
    }
}

/// A number, integer or bool token.
fn parse_value(w: &str) -> Option<Val> {
    match w {
        "true" => return Some(Val::Bool(true)),
        "false" => return Some(Val::Bool(false)),
        _ => {}
    }
    let b = w.as_bytes();
    if b.is_empty() || !b.iter().all(|c| matches!(c, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E')) {
        return None;
    }
    if !b.iter().any(u8::is_ascii_digit) {
        return None;
    }
    let v: f64 = w.parse().ok()?;
    if !v.is_finite() {
        return None;
    }
    let digits = if b[0] == b'-' { &b[1..] } else { b };
    let int = if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) {
        w.parse::<i32>().ok()
    } else {
        None
    };
    Some(Val::Num { v, int })
}

/// Checks a plain relative path (module documentation).
fn check_path(p: &str) -> Result<(), PbrtErrorKind> {
    let ok = !p.is_empty()
        && p.len() <= 255
        && p.split('/').all(|s| {
            !s.is_empty()
                && s != "."
                && s != ".."
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        });
    if ok { Ok(()) } else { Err(PbrtErrorKind::Path(p.to_string())) }
}

fn dir_of(p: &str) -> &str {
    match p.rfind('/') {
        Some(i) => &p[..i],
        None => "",
    }
}

fn join(dir: &str, p: &str) -> String {
    if dir.is_empty() { p.to_string() } else { format!("{dir}/{p}") }
}

#[derive(Clone)]
struct GState {
    ctm: Mat4,
    rotated: bool,
    material: Option<u32>,
    area_light: bool,
    reverse: bool,
}

/// Typed accessors over a shape's parameter list; every parameter must be used.
struct Params<'a> {
    list: Vec<Param>,
    lexer: &'a Lexer,
    line: u32,
}

impl Params<'_> {
    fn err(&self, m: String) -> PbrtError {
        self.lexer.err(self.line, PbrtErrorKind::Param(m))
    }

    fn take(&mut self, name: &str, types: &[&str]) -> Result<Option<Vec<Val>>, PbrtError> {
        let Some(p) = self.list.iter_mut().find(|p| p.name == name) else { return Ok(None) };
        if !types.contains(&p.ty.as_str()) {
            let m = format!("{:?} has type {:?} (expected {types:?})", p.name, p.ty);
            return Err(self.err(m));
        }
        p.used = true;
        Ok(Some(p.vals.clone()))
    }

    fn one_string(&mut self, name: &str, ty: &str) -> Result<Option<String>, PbrtError> {
        match self.take(name, &[ty])? {
            None => Ok(None),
            Some(v) => match v.as_slice() {
                [Val::Str(s)] => Ok(Some(s.clone())),
                _ => Err(self.err(format!("{name:?} needs one string"))),
            },
        }
    }

    fn ints(&mut self, name: &str) -> Result<Option<Vec<i64>>, PbrtError> {
        match self.take(name, &["integer"])? {
            None => Ok(None),
            Some(v) => v
                .iter()
                .map(|x| match x {
                    Val::Num { int: Some(i), .. } => Ok(*i as i64),
                    _ => Err(self.err(format!("{name:?} needs integers"))),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Some),
        }
    }

    fn floats(&mut self, name: &str, types: &[&str], group: usize) -> Result<Option<Vec<f64>>, PbrtError> {
        match self.take(name, types)? {
            None => Ok(None),
            Some(v) => {
                let f = v
                    .iter()
                    .map(|x| match x {
                        Val::Num { v, .. } => Ok(*v),
                        _ => Err(self.err(format!("{name:?} needs numbers"))),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if f.is_empty() || f.len() % group != 0 {
                    return Err(
                        self.err(format!("{name:?} has {} values (need a multiple of {group})", f.len()))
                    );
                }
                Ok(Some(f))
            }
        }
    }

    fn finish(&self) -> Result<(), PbrtError> {
        match self.list.iter().find(|p| !p.used) {
            None => Ok(()),
            Some(p) => Err(self
                .lexer
                .err(self.line, PbrtErrorKind::Unsupported(format!("parameter \"{} {}\"", p.ty, p.name)))),
        }
    }
}

struct Parser<'r> {
    read: &'r mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
    search_dir: String,
    stack: Vec<Lexer>,
    files: Vec<String>,
    world: bool,
    g: GState,
    saved: Vec<GState>,
    material_names: Vec<String>,
    material_refs: BTreeMap<String, u32>,
    defined: BTreeMap<String, u32>,
    materials: Vec<PbrtMaterial>,
    lookat_eye: Option<[f64; 3]>,
    after_lookat: bool,
    camera: bool,
    camera_eye: Option<[f64; 3]>,
    shapes: Vec<PbrtShape>,
    positions: Vec<[f64; 3]>,
    triangles: Vec<Triangle>,
    skipped: BTreeMap<String, u32>,
}

impl Parser<'_> {
    fn open(&mut self, path: String, line_of_include: Option<(String, u32)>) -> Result<(), PbrtError> {
        let at = |kind| match &line_of_include {
            Some((f, l)) => PbrtError { file: f.clone(), line: *l, kind },
            None => PbrtError { file: path.clone(), line: 0, kind },
        };
        if self.stack.len() >= MAX_INCLUDE_DEPTH {
            return Err(at(PbrtErrorKind::Unsupported(format!(
                "Include nesting deeper than {MAX_INCLUDE_DEPTH}"
            ))));
        }
        let src = (self.read)(&path).map_err(|m| at(PbrtErrorKind::Read(m)))?;
        if !self.files.contains(&path) {
            self.files.push(path.clone());
        }
        self.stack.push(Lexer { path, src, pos: 0, line: 1, peeked: None });
        Ok(())
    }

    fn lx(&mut self) -> &mut Lexer {
        self.stack.last_mut().expect("a file is open")
    }

    fn err(&self, line: u32, kind: PbrtErrorKind) -> PbrtError {
        self.stack.last().expect("a file is open").err(line, kind)
    }

    fn need_world(&self, d: &str, line: u32, world: bool) -> Result<(), PbrtError> {
        if self.world == world {
            Ok(())
        } else {
            let w = if world { "before WorldBegin" } else { "after WorldBegin" };
            Err(self.err(line, PbrtErrorKind::Placement(format!("{d} {w}"))))
        }
    }

    fn skip(&mut self, d: &str) {
        *self.skipped.entry(d.to_string()).or_insert(0) += 1;
    }

    fn pre_world_transform(&self, d: &str, line: u32) -> Result<(), PbrtError> {
        if !self.world && self.after_lookat {
            return Err(self.err(line, PbrtErrorKind::Unsupported(format!("{d} between LookAt and Camera"))));
        }
        Ok(())
    }

    fn directive(&mut self, d: String, line: u32) -> Result<(), PbrtError> {
        match d.as_str() {
            "WorldBegin" => {
                if self.world {
                    return Err(self.err(line, PbrtErrorKind::Placement("second WorldBegin".into())));
                }
                self.world = true;
                self.g.ctm = IDENTITY;
                self.g.rotated = false;
            }
            "AttributeBegin" => {
                self.need_world(&d, line, true)?;
                self.saved.push(self.g.clone());
            }
            "AttributeEnd" => {
                self.need_world(&d, line, true)?;
                self.g = self.saved.pop().ok_or_else(|| {
                    self.err(line, PbrtErrorKind::Nesting("AttributeEnd without AttributeBegin".into()))
                })?;
            }
            "Transform" => {
                self.pre_world_transform(&d, line)?;
                match self.lx().required("[", line)? {
                    (Tok::Open, _) => {}
                    (t, l) => {
                        return Err(
                            self.err(l, PbrtErrorKind::Syntax(format!("Transform needs [, got {t:?}")))
                        );
                    }
                }
                let t: [f64; 16] = self.lx().numbers(line)?;
                match self.lx().required("]", line)? {
                    (Tok::Close, _) => {}
                    (t, l) => {
                        return Err(self.err(
                            l,
                            PbrtErrorKind::Syntax(format!("Transform needs 16 numbers, got {t:?}")),
                        ));
                    }
                }
                if t[3] != 0.0 || t[7] != 0.0 || t[11] != 0.0 || t[15] != 1.0 {
                    return Err(self.err(
                        line,
                        PbrtErrorKind::Transform("not affine (last column must be 0 0 0 1)".into()),
                    ));
                }
                let mut m = [[0.0; 4]; 4];
                for (i, row) in m.iter_mut().enumerate() {
                    for (j, e) in row.iter_mut().enumerate() {
                        *e = t[4 * j + i];
                    }
                }
                self.g.ctm = m;
                self.g.rotated = false;
            }
            "Rotate" => {
                self.pre_world_transform(&d, line)?;
                let [a, x, y, z] = self.lx().numbers(line)?;
                let r = rotate_matrix(a, [x, y, z])
                    .ok_or_else(|| self.err(line, PbrtErrorKind::Transform("zero rotation axis".into())))?;
                self.g.ctm = mat_mul(&self.g.ctm, &r);
                self.g.rotated = true;
            }
            "Scale" => {
                self.pre_world_transform(&d, line)?;
                let [x, y, z] = self.lx().numbers(line)?;
                let mut s = IDENTITY;
                (s[0][0], s[1][1], s[2][2]) = (x, y, z);
                self.g.ctm = mat_mul(&self.g.ctm, &s);
            }
            "LookAt" => {
                if self.world {
                    return Err(self.err(line, PbrtErrorKind::Unsupported("LookAt after WorldBegin".into())));
                }
                if self.after_lookat || self.camera {
                    return Err(self.err(line, PbrtErrorKind::Unsupported("second LookAt".into())));
                }
                let v: [f64; 9] = self.lx().numbers(line)?;
                let m = &self.g.ctm;
                let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
                    - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
                    + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
                if m[0][3] != 0.0 || m[1][3] != 0.0 || m[2][3] != 0.0 || det == 0.0 {
                    let what = "LookAt after a transform that moves the origin or is singular".into();
                    return Err(self.err(line, PbrtErrorKind::Unsupported(what)));
                }
                self.lookat_eye = Some([v[0], v[1], v[2]]);
                self.after_lookat = true;
                self.skip("LookAt");
            }
            "Camera" => {
                self.need_world(&d, line, false)?;
                if self.camera {
                    return Err(self.err(line, PbrtErrorKind::Placement("second Camera".into())));
                }
                let _ = self.lx().string(line)?;
                let _ = self.lx().params()?;
                self.camera = true;
                // The camera sits at the inverse transform's image of the origin: the LookAt eye
                // when the transform before LookAt fixes the origin (checked at LookAt).
                self.camera_eye = self.lookat_eye;
                self.after_lookat = false;
                self.skip(&d);
            }
            "Film" | "Sampler" | "Integrator" => {
                self.need_world(&d, line, false)?;
                let _ = self.lx().string(line)?;
                let _ = self.lx().params()?;
                self.skip(&d);
            }
            "Texture" => {
                self.need_world(&d, line, true)?;
                for _ in 0..3 {
                    let _ = self.lx().string(line)?;
                }
                let _ = self.lx().params()?;
                self.skip(&d);
            }
            "LightSource" => {
                self.need_world(&d, line, true)?;
                let _ = self.lx().string(line)?;
                let _ = self.lx().params()?;
                self.skip(&d);
            }
            "AreaLightSource" => {
                self.need_world(&d, line, true)?;
                let _ = self.lx().string(line)?;
                let _ = self.lx().params()?;
                self.g.area_light = true;
            }
            "ReverseOrientation" => {
                self.need_world(&d, line, true)?;
                self.g.reverse = !self.g.reverse;
            }
            "NamedMaterial" => {
                self.need_world(&d, line, true)?;
                let name = self.lx().string(line)?;
                let next = self.material_names.len() as u32;
                let id = *self.material_refs.entry(name.clone()).or_insert(next);
                if id == next {
                    self.material_names.push(name);
                }
                self.g.material = Some(id);
            }
            "MakeNamedMaterial" => {
                self.need_world(&d, line, true)?;
                let name = self.lx().string(line)?;
                let list = self.lx().params()?;
                let kind = match list.iter().find(|p| p.name == "type") {
                    Some(p) if p.ty == "string" && matches!(p.vals.as_slice(), [Val::Str(_)]) => {
                        match &p.vals[0] {
                            Val::Str(s) => s.clone(),
                            _ => unreachable!("matched a string"),
                        }
                    }
                    _ => {
                        return Err(self.err(
                            line,
                            PbrtErrorKind::Param(format!("material {name:?} needs one \"string type\"")),
                        ));
                    }
                };
                if self.defined.contains_key(&name) {
                    return Err(self.err(line, PbrtErrorKind::Material(format!("{name:?} defined twice"))));
                }
                self.defined.insert(name.clone(), self.materials.len() as u32);
                self.materials.push(PbrtMaterial { name, kind });
            }
            "Include" => {
                let p = self.lx().string(line)?;
                check_path(&p).map_err(|k| self.err(line, k))?;
                let here = self.stack.last().expect("open").path.clone();
                if dir_of(&here) != self.search_dir {
                    let what = format!("Include in {here:?}, outside the scene directory");
                    return Err(self.err(line, PbrtErrorKind::Unsupported(what)));
                }
                let path = join(&self.search_dir, &p);
                self.open(path, Some((here, line)))?;
            }
            "Shape" => {
                self.need_world(&d, line, true)?;
                self.shape(line)?;
            }
            other if PBRT_OTHER_DIRECTIVES.contains(&other) => {
                return Err(self.err(line, PbrtErrorKind::Unsupported(format!("directive {other}"))));
            }
            _ => return Err(self.err(line, PbrtErrorKind::UnknownDirective(d))),
        }
        Ok(())
    }

    fn shape(&mut self, line: u32) -> Result<(), PbrtError> {
        let kind = self.lx().string(line)?;
        let list = self.lx().params()?;
        let Some(material) = self.g.material else {
            return Err(self.err(line, PbrtErrorKind::Material("shape without NamedMaterial".into())));
        };
        let file = self.stack.last().expect("open").path.clone();
        let mut rec = PbrtShape {
            kind: "",
            file,
            line,
            source: None,
            first_triangle: self.triangles.len() as u32,
            triangles: 0,
            control_triangles: 0,
            levels: 0,
            material,
            area_light: self.g.area_light,
            alpha_texture: false,
            reverse_orientation: self.g.reverse,
            rotated: self.g.rotated,
        };
        let lexer = self.stack.last().expect("open");
        let mut p = Params { list, lexer, line };
        let mesh_err = |m: String| lexer.err(line, PbrtErrorKind::Mesh(m));
        let (pos, tris): (Vec<[f64; 3]>, Vec<[u32; 3]>) = match kind.as_str() {
            "plymesh" => {
                rec.kind = "plymesh";
                let f = p
                    .one_string("filename", "string")?
                    .ok_or_else(|| p.err("plymesh needs \"string filename\"".into()))?;
                rec.alpha_texture = p.one_string("alpha", "texture")?.is_some();
                p.finish()?;
                check_path(&f).map_err(|k| lexer.err(line, k))?;
                let path = join(&self.search_dir, &f);
                let bytes = (self.read)(&path).map_err(|m| lexer.err(line, PbrtErrorKind::Read(m)))?;
                if !self.files.contains(&path) {
                    self.files.push(path.clone());
                }
                let m = read_ply(&bytes).map_err(|e| PbrtError {
                    file: path.clone(),
                    line: 0,
                    kind: PbrtErrorKind::Ply(e),
                })?;
                rec.source = Some(path);
                let pos = m.positions.iter().map(|q| [q[0] as f64, q[1] as f64, q[2] as f64]).collect();
                (pos, m.triangles)
            }
            "trianglemesh" => {
                rec.kind = "trianglemesh";
                let pf = p
                    .floats("P", &["point3", "point"], 3)?
                    .ok_or_else(|| p.err("trianglemesh needs \"point3 P\"".into()))?;
                let nv = pf.len() / 3;
                let idx = match p.ints("indices")? {
                    Some(i) => i,
                    None if nv == 3 => vec![0, 1, 2],
                    None => return Err(p.err("trianglemesh needs \"integer indices\"".into())),
                };
                if let Some(n) = p.floats("N", &["normal", "normal3"], 3)?
                    && n.len() != pf.len()
                {
                    return Err(mesh_err(format!("{} normals for {nv} vertices", n.len() / 3)));
                }
                if let Some(uv) = p.floats("uv", &["point2"], 2)?
                    && uv.len() / 2 != nv
                {
                    return Err(mesh_err(format!("{} uvs for {nv} vertices", uv.len() / 2)));
                }
                rec.alpha_texture = p.one_string("alpha", "texture")?.is_some();
                p.finish()?;
                if idx.is_empty() || idx.len() % 3 != 0 {
                    return Err(mesh_err(format!("{} indices", idx.len())));
                }
                if let Some((at, &i)) = idx.iter().enumerate().find(|&(_, &i)| i < 0 || i as u64 >= nv as u64)
                {
                    return Err(mesh_err(format!("index {i} at {at} outside 0..{nv}")));
                }
                let pos = pf.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
                let tris = idx.chunks_exact(3).map(|c| [c[0] as u32, c[1] as u32, c[2] as u32]).collect();
                (pos, tris)
            }
            "loopsubdiv" => {
                rec.kind = "loopsubdiv";
                let levels = match p.ints("levels")? {
                    None => 3,
                    Some(v) if v.len() == 1 && v[0] >= 0 => v[0] as u32,
                    Some(_) => return Err(p.err("\"levels\" needs one non-negative integer".into())),
                };
                let idx =
                    p.ints("indices")?.ok_or_else(|| p.err("loopsubdiv needs \"integer indices\"".into()))?;
                let pf = p
                    .floats("P", &["point3", "point"], 3)?
                    .ok_or_else(|| p.err("loopsubdiv needs \"point3 P\"".into()))?;
                p.finish()?;
                let control: Vec<[f64; 3]> = pf.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
                let m = loop_subdivide(levels, &idx, &control)
                    .map_err(|e| lexer.err(line, PbrtErrorKind::Subdiv(e)))?;
                rec.levels = levels;
                rec.control_triangles = (idx.len() / 3) as u32;
                (m.positions, m.triangles)
            }
            other => return Err(lexer.err(line, PbrtErrorKind::Shape(other.to_string()))),
        };
        let base = self.positions.len();
        if base + pos.len() > u32::MAX as usize || self.triangles.len() + tris.len() > u32::MAX as usize {
            return Err(mesh_err("more than 2^32 - 1 vertices or triangles".into()));
        }
        let ctm = self.g.ctm;
        self.positions.extend(pos.iter().map(|&q| transform_point(&ctm, q)));
        self.triangles.extend(tris.iter().map(|t| Triangle {
            v: [t[0] + base as u32, t[1] + base as u32, t[2] + base as u32],
            material: Some(material),
        }));
        rec.triangles = tris.len() as u32;
        self.shapes.push(rec);
        Ok(())
    }
}

/// Parses the scene whose top file is `top` (a plain relative path); `read` returns a file's
/// bytes by its path (the search directory joined with the name in the scene). Returns the
/// world-space triangles with material indices into the named materials.
///
/// The camera eye is the `LookAt` eye when `LookAt` is followed by `Camera` with no transform
/// between and the transform before `LookAt` is linear and invertible (so the inverse camera
/// transform maps the camera origin to the eye: `(A·L)⁻¹·0 = L⁻¹·0 = eye`); otherwise `None`.
pub fn parse_scene(
    top: &str,
    read: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<PbrtScene, PbrtError> {
    check_path(top).map_err(|kind| PbrtError { file: top.to_string(), line: 0, kind })?;
    let mut p = Parser {
        read,
        search_dir: dir_of(top).to_string(),
        stack: Vec::new(),
        files: Vec::new(),
        world: false,
        g: GState { ctm: IDENTITY, rotated: false, material: None, area_light: false, reverse: false },
        saved: Vec::new(),
        material_names: Vec::new(),
        material_refs: BTreeMap::new(),
        defined: BTreeMap::new(),
        materials: Vec::new(),
        lookat_eye: None,
        after_lookat: false,
        camera: false,
        camera_eye: None,
        shapes: Vec::new(),
        positions: Vec::new(),
        triangles: Vec::new(),
        skipped: BTreeMap::new(),
    };
    p.open(top.to_string(), None)?;
    let mut last = (top.to_string(), 0u32);
    while let Some(lx) = p.stack.last_mut() {
        match lx.next()? {
            None => {
                last = (lx.path.clone(), lx.line);
                p.stack.pop();
            }
            Some((Tok::Word(d), line)) => p.directive(d, line)?,
            Some((t, line)) => {
                return Err(p.err(line, PbrtErrorKind::Syntax(format!("expected a directive, got {t:?}"))));
            }
        }
    }
    let end = |kind| PbrtError { file: last.0.clone(), line: last.1, kind };
    if !p.world {
        return Err(end(PbrtErrorKind::Nesting("no WorldBegin".into())));
    }
    if !p.saved.is_empty() {
        return Err(end(PbrtErrorKind::Nesting(format!(
            "{} AttributeBegin without AttributeEnd",
            p.saved.len()
        ))));
    }
    // Resolve material references (pbrt resolves named materials when it creates the scene).
    let mut map = Vec::with_capacity(p.material_names.len());
    for name in &p.material_names {
        match p.defined.get(name) {
            Some(&i) => map.push(i),
            None => {
                let s = p.shapes.iter().find(|s| p.material_names[s.material as usize] == *name);
                let (file, line) = s.map_or((last.0.clone(), 0), |s| (s.file.clone(), s.line));
                return Err(PbrtError {
                    file,
                    line,
                    kind: PbrtErrorKind::Material(format!("{name:?} is not defined")),
                });
            }
        }
    }
    for s in &mut p.shapes {
        s.material = map[s.material as usize];
    }
    for t in &mut p.triangles {
        t.material = t.material.map(|m| map[m as usize]);
    }
    Ok(PbrtScene {
        mesh: TriangleMesh { positions: p.positions, triangles: p.triangles },
        materials: p.materials,
        camera_eye: p.camera_eye,
        shapes: p.shapes,
        files: p.files,
        skipped: p.skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ply::write_ply;
    use vx_core::Rng;

    type Files = BTreeMap<String, Vec<u8>>;

    fn files(list: &[(&str, &[u8])]) -> Files {
        list.iter().map(|(p, b)| (p.to_string(), b.to_vec())).collect()
    }

    fn parse(top: &str, fs: &Files) -> Result<PbrtScene, PbrtError> {
        let mut read = |p: &str| fs.get(p).cloned().ok_or_else(|| format!("no file {p}"));
        parse_scene(top, &mut read)
    }

    fn kind(top: &str, fs: &Files) -> PbrtErrorKind {
        parse(top, fs).unwrap_err().kind
    }

    /// A scene in the pinned files' style: options block with a pre-scale and LookAt, materials
    /// after the first use (forward reference), a nested Transform block, each shape type.
    fn sample() -> Files {
        let tri = write_ply(
            &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            &[[0, 1, 2]],
            &["nx", "ny", "nz", "u", "v"],
        );
        let top = br#"# comment line
Film "rgb" "integer xresolution" [ 64 ] "string filename" "x.exr"
Scale -1 1 1
LookAt 0 1.25 -0.5   -10 0 -9   0 1 0
Camera "perspective" "float fov" [ 65 ]
Sampler "halton" "integer pixelsamples" 16
Integrator "sppm" "float radius" 0.02
WorldBegin
AttributeBegin
    NamedMaterial "light"
    AreaLightSource "diffuse" "blackbody L" [ 6500 ] "float scale" [10]
    Shape "plymesh" "string filename" [ "geometry/tri.ply" ]
AttributeEnd
AttributeBegin
    Rotate 125 0 1 0
    Rotate -90 1 0 0
    LightSource "infinite" "rgb L" [ 1 1 1 ]
AttributeEnd
Include "materials.pbrt"
Include "geometry.pbrt"
"#;
        let mats = br#"Texture "t-kd" "spectrum" "imagemap" "string filename" "textures/a.png"
MakeNamedMaterial "wall" "string type" [ "diffuse" ] "texture reflectance" [ "t-kd" ]
MakeNamedMaterial "light" "string type" "diffuse" "rgb reflectance" [ 0.8 0.8 0.8 ]
MakeNamedMaterial "glass" "string type" [ "dielectric" ] "spectrum eta" "glass-BK7" "bool remaproughness" false
"#;
        let geo = br#"AttributeBegin
    Transform [ 2 0 0 0  0 3 0 0  0 0 4 0  10 20 30 1 ]
    AttributeBegin
        NamedMaterial "wall"
        ReverseOrientation
        Shape "plymesh" "string filename" "geometry/tri.ply" "texture alpha" "t-kd"
    AttributeEnd
    NamedMaterial "glass"
    Shape "trianglemesh" "point3 P" [ 0 0 0 1 0 0 1 1 0 0 1 0 ] "integer indices" [ 0 1 2 0 2 3 ]
        "normal N" [ 0 0 1 0 0 1 0 0 1 0 0 1 ] "point2 uv" [ 0 0 1 0 1 1 0 1 ]
AttributeEnd
NamedMaterial "wall"
Shape "trianglemesh" "point3 P" [ 5 5 5  6 5 5  5 6 5 ]
Shape "loopsubdiv" "integer levels" 1 "point3 P" [ 1 1 1 1 -1 -1 -1 1 -1 -1 -1 1 ]
    "integer indices" [ 0 1 2 0 3 1 0 2 3 1 3 2 ]
"#;
        files(&[
            ("s/top.pbrt", top),
            ("s/materials.pbrt", mats),
            ("s/geometry.pbrt", geo),
            ("s/geometry/tri.ply", &tri),
        ])
    }

    #[test]
    fn reads_the_sample_scene() {
        let s = parse("s/top.pbrt", &sample()).unwrap();
        assert_eq!(s.files, ["s/top.pbrt", "s/geometry/tri.ply", "s/materials.pbrt", "s/geometry.pbrt"]);
        assert_eq!(s.camera_eye, Some([0.0, 1.25, -0.5]));
        let names: Vec<_> = s.materials.iter().map(|m| (m.name.as_str(), m.kind.as_str())).collect();
        assert_eq!(names, [("wall", "diffuse"), ("light", "diffuse"), ("glass", "dielectric")]);
        let kinds: Vec<_> = s.shapes.iter().map(|x| x.kind).collect();
        assert_eq!(kinds, ["plymesh", "plymesh", "trianglemesh", "trianglemesh", "loopsubdiv"]);
        let tri_counts: Vec<_> = s.shapes.iter().map(|x| x.triangles).collect();
        assert_eq!(tri_counts, [1, 1, 2, 1, 16]);
        let mats: Vec<_> = s.shapes.iter().map(|x| x.material).collect();
        assert_eq!(mats, [1, 0, 2, 0, 0]);
        assert!(s.shapes[0].area_light && !s.shapes[1].area_light);
        assert!(s.shapes[1].alpha_texture && s.shapes[1].reverse_orientation);
        assert!(!s.shapes[2].reverse_orientation && !s.shapes[2].alpha_texture);
        assert!(s.shapes.iter().all(|x| !x.rotated));
        assert_eq!((s.shapes[4].levels, s.shapes[4].control_triangles), (1, 4));
        assert_eq!(s.mesh.triangles.len(), 21);
        // Material per triangle follows the shape.
        assert_eq!(s.mesh.triangles[0].material, Some(1));
        assert_eq!(s.mesh.triangles[20].material, Some(0));
        // Shape 1: the PLY triangle under Transform: diag(2, 3, 4) then + (10, 20, 30).
        let t = s.mesh.triangles[1].v;
        assert_eq!(s.mesh.positions[t[1] as usize], [12.0, 20.0, 30.0]);
        assert_eq!(s.mesh.positions[t[2] as usize], [10.0, 23.0, 30.0]);
        // Shape 2 under the same Transform (the inner AttributeEnd restored it, not the
        // material: "glass" was set after).
        let t = s.mesh.triangles[3].v;
        assert_eq!(s.mesh.positions[t[2] as usize], [10.0, 23.0, 30.0]);
        // Shape 3 after the outer AttributeEnd: identity; indices default to 0 1 2.
        let t = s.mesh.triangles[4].v;
        assert_eq!(s.mesh.positions[t[0] as usize], [5.0, 5.0, 5.0]);
        assert_eq!(s.skipped.get("LightSource"), Some(&1));
        assert_eq!(s.skipped.get("Texture"), Some(&1));
        assert_eq!(s.skipped.get("Camera"), Some(&1));
        assert_eq!(s.skipped.get("LookAt"), Some(&1));
        // The loopsubdiv shape is the tetrahedron of loop_subdiv's tests: old vertices at v/5.
        let first = s.shapes[4].first_triangle as usize;
        let v0 = s.mesh.triangles[first].v[0] as usize;
        assert!(s.mesh.positions[v0].iter().all(|c| (c - 0.2).abs() < 1e-15), "{:?}", s.mesh.positions[v0]);
    }

    #[test]
    fn transforms_compose_as_pbrt() {
        // Scale post-multiplies: Transform T then Scale S gives T·S, so the scale applies first.
        let fs = files(&[(
            "a.pbrt",
            br#"WorldBegin
NamedMaterial "m"
MakeNamedMaterial "m" "string type" "diffuse"
Transform [ 1 0 0 0 0 1 0 0 0 0 1 0 1 2 3 1 ]
Scale 2 2 2
Shape "trianglemesh" "point3 P" [ 1 1 1 0 0 0 1 0 0 ]
Rotate 90 0 0 1
Shape "trianglemesh" "point3 P" [ 1 0 0 0 0 0 0 1 0 ]
Transform [ 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 ]
Shape "trianglemesh" "point3 P" [ 1 0 0 0 0 0 0 1 0 ]
"#,
        )]);
        let s = parse("a.pbrt", &fs).unwrap();
        assert_eq!(s.mesh.positions[0], [3.0, 4.0, 5.0]);
        // Rotate 90 about z after T·S: (1, 0, 0) -> (0, 1, 0) -> scaled (0, 2, 0) -> (1, 4, 3).
        let p = s.mesh.positions[3];
        assert!((p[0] - 1.0).abs() < 1e-15 && p[1] == 4.0 && p[2] == 3.0, "{p:?}");
        assert!(s.shapes[1].rotated && !s.shapes[0].rotated && !s.shapes[2].rotated);
        assert_eq!(s.mesh.positions[6], [1.0, 0.0, 0.0]);
        assert_eq!(s.camera_eye, None);
        // WorldBegin resets the transform set before it.
        let fs = files(&[(
            "b.pbrt",
            br#"Scale 5 5 5
WorldBegin
MakeNamedMaterial "m" "string type" "diffuse"
NamedMaterial "m"
Shape "trianglemesh" "point3 P" [ 1 1 1 0 0 0 1 0 0 ]
"#,
        )]);
        assert_eq!(parse("b.pbrt", &fs).unwrap().mesh.positions[0], [1.0, 1.0, 1.0]);
    }

    /// Review of B-0013: answers derived by hand from pbrt-v4's source, not from this parser.
    /// `BasicSceneBuilder::Transform` sets the CTM to `Transpose(SquareMatrix<4>(tr))`, so
    /// `M[i][j] = tr[4j + i]`: the translation is `tr[12..15]` and a non-symmetric linear part
    /// tells the transpose from a misreading of either half. `Rotate` and `Scale` post-multiply.
    /// `Include` pushes a tokenizer only (`parser.cpp`), so the graphics state, AttributeBegin's
    /// stack included, carries across files.
    #[test]
    fn transform_transposes_and_state_crosses_includes() {
        let fs = files(&[(
            "a.pbrt",
            br#"WorldBegin
MakeNamedMaterial "m" "string type" "diffuse"
NamedMaterial "m"
Transform [ 1 2 3 0  4 5 6 0  7 8 10 0  1 2 3 1 ]
Shape "trianglemesh" "point3 P" [ 1 0 0  0 1 0  0 0 1 ]
Transform [ 1 0 0 0  0 1 0 0  0 0 1 0  0 0 0 1 ]
Rotate 90 0 0 1
Scale 2 1 1
Shape "trianglemesh" "point3 P" [ 1 0 0  0 1 0  0 0 0 ]
"#,
        )]);
        let s = parse("a.pbrt", &fs).unwrap();
        // Columns of the linear part are (1 2 3), (4 5 6), (7 8 10), plus (1 2 3).
        assert_eq!(s.mesh.positions[0], [2.0, 4.0, 6.0]);
        assert_eq!(s.mesh.positions[1], [5.0, 7.0, 9.0]);
        assert_eq!(s.mesh.positions[2], [8.0, 10.0, 13.0]);
        // R·S: (1, 0, 0) is scaled to (2, 0, 0), then rotated to (0, 2, 0); S·R would give
        // (0, 1, 0). (0, 1, 0) goes to (-1, 0, 0) either way.
        let close = |p: [f64; 3], q: [f64; 3]| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-15);
        assert!(close(s.mesh.positions[3], [0.0, 2.0, 0.0]), "{:?}", s.mesh.positions[3]);
        assert!(close(s.mesh.positions[4], [-1.0, 0.0, 0.0]), "{:?}", s.mesh.positions[4]);

        // State set in an included file stays set; an AttributeEnd in another included file
        // closes the top file's AttributeBegin.
        let fs = files(&[
            (
                "d/top.pbrt",
                br#"WorldBegin
MakeNamedMaterial "a" "string type" "diffuse"
MakeNamedMaterial "b" "string type" "conductor"
NamedMaterial "a"
AttributeBegin
Include "inner.pbrt"
Shape "trianglemesh" "point3 P" [ 1 0 0  0 1 0  0 0 1 ]
Include "close.pbrt"
Shape "trianglemesh" "point3 P" [ 1 0 0  0 1 0  0 0 1 ]
"#,
            ),
            ("d/inner.pbrt", b"Scale 3 3 3\nNamedMaterial \"b\"\n"),
            ("d/close.pbrt", b"AttributeEnd\n"),
        ]);
        let s = parse("d/top.pbrt", &fs).unwrap();
        assert_eq!(s.mesh.positions[0], [3.0, 0.0, 0.0]);
        assert_eq!(s.mesh.positions[3], [1.0, 0.0, 0.0]);
        let mats: Vec<_> = s.shapes.iter().map(|x| x.material).collect();
        assert_eq!(mats, [1, 0]);
        // Unbalanced across the files: the end of input still sees the open AttributeBegin.
        let mut fs2 = fs.clone();
        fs2.insert("d/close.pbrt".into(), b"# nothing\n".to_vec());
        assert!(matches!(kind("d/top.pbrt", &fs2), PbrtErrorKind::Nesting(_)));
    }

    #[test]
    fn rotate_matches_pbrt_matrices() {
        let r = rotate_matrix(90.0, [0.0, 0.0, 2.0]).unwrap();
        let p = transform_point(&r, [1.0, 0.0, 0.0]);
        assert!((p[0]).abs() < 1e-15 && (p[1] - 1.0).abs() < 1e-15 && p[2] == 0.0, "{p:?}");
        let r = rotate_matrix(-90.0, [1.0, 0.0, 0.0]).unwrap();
        let p = transform_point(&r, [0.0, 1.0, 0.0]);
        assert!((p[1]).abs() < 1e-15 && (p[2] + 1.0).abs() < 1e-15, "{p:?}");
        assert!(rotate_matrix(10.0, [0.0, 0.0, 0.0]).is_none());
        // pbrt: a rotation is orthonormal; Rotate(a)·Rotate(-a) = I.
        let a = rotate_matrix(37.0, [1.0, 2.0, 3.0]).unwrap();
        let b = rotate_matrix(-37.0, [1.0, 2.0, 3.0]).unwrap();
        let c = mat_mul(&a, &b);
        for (i, row) in c.iter().enumerate() {
            for (j, &e) in row.iter().enumerate() {
                assert!((e - if i == j { 1.0 } else { 0.0 }).abs() < 1e-15);
            }
        }
    }

    fn one(src: &str) -> Files {
        files(&[("x.pbrt", src.as_bytes())])
    }

    const HEAD: &str =
        "WorldBegin\nMakeNamedMaterial \"m\" \"string type\" \"diffuse\"\nNamedMaterial \"m\"\n";

    fn body(rest: &str) -> Files {
        one(&format!("{HEAD}{rest}\n"))
    }

    #[test]
    fn refuses_bad_syntax() {
        let k = |src: &str| kind("x.pbrt", &one(src));
        assert!(matches!(k("WorldBegin\nShape \"plymesh"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("WorldBegin\nShape \"ply\nmesh\""), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("WorldBegin\nShape \"ply\\\"mesh\""), PbrtErrorKind::Unsupported(_)));
        assert!(matches!(k("WorldBegin\n\"Shape\""), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("WorldBegin\n[ ]"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("WorldBegin\nAttri\u{e9}"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("Scale 1 1"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("Scale 1 1 x"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("Scale 1 1 1e999"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("Scale 1 1 ."), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("Scale 1 1 nan"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("Scale 1 1 \"1\""), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("Transform 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("Transform [ 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 ]"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(k("Transform [ 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 1 ]"), PbrtErrorKind::Syntax(_)));
        let b = |rest: &str| kind("x.pbrt", &body(rest));
        assert!(matches!(b("Shape \"trianglemesh\" \"point3 P\" [ 0 0 0 [ 1 ] ]"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(b("Shape \"trianglemesh\" \"point3 P\" ]"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(b("Shape \"trianglemesh\" \"point3 P\" [ 0 0 0"), PbrtErrorKind::Syntax(_)));
        assert!(matches!(b("Shape \"trianglemesh\" \"point3 P\""), PbrtErrorKind::Syntax(_)));
        assert!(matches!(b("Shape \"trianglemesh\" \"point3 P\" [ 0 0 0 abc ]"), PbrtErrorKind::Syntax(_)));
    }

    #[test]
    fn refuses_unknown_and_unsupported_directives_and_shapes() {
        let b = |rest: &str| kind("x.pbrt", &body(rest));
        assert_eq!(b("Frobnicate 1"), PbrtErrorKind::UnknownDirective("Frobnicate".into()));
        assert_eq!(b("worldbegin"), PbrtErrorKind::UnknownDirective("worldbegin".into()));
        for d in [
            "Translate 1 2 3",
            "ObjectBegin \"a\"",
            "ObjectInstance \"a\"",
            "Material \"diffuse\"",
            "ConcatTransform [ 1 ]",
            "CoordSysTransform \"camera\"",
            "Identity",
            "WorldEnd",
        ] {
            assert!(matches!(b(d), PbrtErrorKind::Unsupported(_)), "{d}");
        }
        assert_eq!(b("Shape \"sphere\" \"float radius\" 1"), PbrtErrorKind::Shape("sphere".into()));
        assert_eq!(b("Shape \"teapot\""), PbrtErrorKind::Shape("teapot".into()));
        // Parameters outside the subset (pbrt would report them unused or use them).
        let tm = "Shape \"trianglemesh\" \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ]";
        assert!(matches!(
            b(&format!("{tm} \"vector3 S\" [ 1 0 0 1 0 0 1 0 0 ]")),
            PbrtErrorKind::Unsupported(_)
        ));
        assert!(matches!(b(&format!("{tm} \"float alpha\" 0")), PbrtErrorKind::Param(_)));
        assert!(matches!(
            b("Shape \"plymesh\" \"string filename\" \"a.ply\" \"texture displacement\" \"d\""),
            PbrtErrorKind::Unsupported(_)
        ));
        // Unknown parameter types and malformed declarations.
        assert!(matches!(b(&format!("{tm} \"float4 x\" 1")), PbrtErrorKind::Param(_)));
        assert!(matches!(b(&format!("{tm} \"normal\" 1")), PbrtErrorKind::Param(_)));
        assert!(matches!(
            b(&format!("{tm} \"point2 uv\" [ 0 0 1 0 0 1 ] \"point2 uv\" [ 0 0 1 0 0 1 ]")),
            PbrtErrorKind::Param(_)
        ));
    }

    #[test]
    fn checks_shape_parameters_and_meshes() {
        let b = |rest: &str| kind("x.pbrt", &body(rest));
        let p4 = "\"point3 P\" [ 0 0 0 1 0 0 1 1 0 0 1 0 ]";
        assert!(matches!(b(&format!("Shape \"trianglemesh\" {p4}")), PbrtErrorKind::Param(_)));
        assert!(matches!(b("Shape \"trianglemesh\" \"integer indices\" [ 0 1 2 ]"), PbrtErrorKind::Param(_)));
        assert!(matches!(b("Shape \"trianglemesh\" \"point3 P\" [ 0 0 0 1 0 ]"), PbrtErrorKind::Param(_)));
        assert!(matches!(
            b("Shape \"trianglemesh\" \"float P\" [ 0 0 0 1 0 0 0 1 0 ]"),
            PbrtErrorKind::Param(_)
        ));
        assert!(matches!(
            b(&format!("Shape \"trianglemesh\" {p4} \"integer indices\" [ 0 1 4 ]")),
            PbrtErrorKind::Mesh(_)
        ));
        assert!(matches!(
            b(&format!("Shape \"trianglemesh\" {p4} \"integer indices\" [ 0 -1 2 ]")),
            PbrtErrorKind::Mesh(_)
        ));
        assert!(matches!(
            b(&format!("Shape \"trianglemesh\" {p4} \"integer indices\" [ 0 1 ]")),
            PbrtErrorKind::Mesh(_)
        ));
        assert!(matches!(
            b(&format!("Shape \"trianglemesh\" {p4} \"integer indices\" [ 0 1 2.0 ]")),
            PbrtErrorKind::Param(_)
        ));
        assert!(matches!(
            b(&format!("Shape \"trianglemesh\" {p4} \"integer indices\" [ 0 1 2 ] \"normal N\" [ 0 0 1 ]")),
            PbrtErrorKind::Mesh(_)
        ));
        assert!(matches!(
            b(&format!("Shape \"trianglemesh\" {p4} \"integer indices\" [ 0 1 2 ] \"point2 uv\" [ 0 0 ]")),
            PbrtErrorKind::Mesh(_)
        ));
        assert!(matches!(b("Shape \"plymesh\""), PbrtErrorKind::Param(_)));
        assert!(matches!(
            b("Shape \"plymesh\" \"string filename\" [ \"a.ply\" \"b.ply\" ]"),
            PbrtErrorKind::Param(_)
        ));
        assert!(matches!(b("Shape \"plymesh\" \"string filename\" \"missing.ply\""), PbrtErrorKind::Read(_)));
        assert!(matches!(
            b(
                "Shape \"loopsubdiv\" \"integer levels\" -1 \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ] \"integer indices\" [ 0 1 2 ]"
            ),
            PbrtErrorKind::Param(_)
        ));
        assert!(matches!(
            b("Shape \"loopsubdiv\" \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ] \"integer indices\" [ 0 1 1 ]"),
            PbrtErrorKind::Subdiv(SubdivError::DegenerateFace(0))
        ));
        assert!(matches!(
            b("Shape \"loopsubdiv\" \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ]"),
            PbrtErrorKind::Param(_)
        ));
        // The loopsubdiv default is 3 levels (pbrt): one triangle -> 64.
        let s = parse(
            "x.pbrt",
            &body("Shape \"loopsubdiv\" \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ] \"integer indices\" [ 0 1 2 ]"),
        )
        .unwrap();
        assert_eq!((s.shapes[0].levels, s.shapes[0].triangles), (3, 64));
        // A PLY the PLY reader refuses: the error names the PLY file.
        let mut fs = body("Shape \"plymesh\" \"string filename\" \"bad.ply\"");
        fs.insert("bad.ply".into(), b"ply\nformat ascii 1.0\nend_header\n".to_vec());
        let e = parse("x.pbrt", &fs).unwrap_err();
        assert_eq!(e.file, "bad.ply");
        assert!(matches!(e.kind, PbrtErrorKind::Ply(PlyError::Unsupported(_))));
    }

    #[test]
    fn checks_placement_nesting_and_materials() {
        let k = |src: &str| kind("x.pbrt", &one(src));
        assert!(matches!(
            k("Shape \"trianglemesh\" \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ]"),
            PbrtErrorKind::Placement(_)
        ));
        assert!(matches!(k("AttributeBegin\nWorldBegin"), PbrtErrorKind::Placement(_)));
        assert!(matches!(k("WorldBegin\nCamera \"perspective\""), PbrtErrorKind::Placement(_)));
        assert!(matches!(k("WorldBegin\nFilm \"rgb\""), PbrtErrorKind::Placement(_)));
        assert!(matches!(
            k("Texture \"a\" \"spectrum\" \"imagemap\"\nWorldBegin"),
            PbrtErrorKind::Placement(_)
        ));
        assert!(matches!(k("WorldBegin\nWorldBegin"), PbrtErrorKind::Placement(_)));
        assert!(matches!(k("WorldBegin\nLookAt 0 0 0 0 0 1 0 1 0"), PbrtErrorKind::Unsupported(_)));
        assert!(matches!(
            k("LookAt 0 0 0 0 0 1 0 1 0\nScale 1 1 1\nCamera \"perspective\"\nWorldBegin"),
            PbrtErrorKind::Unsupported(_)
        ));
        assert!(matches!(
            k(
                "Transform [ 1 0 0 0 0 1 0 0 0 0 1 0 1 0 0 1 ]\nLookAt 0 0 0 0 0 1 0 1 0\nCamera \"perspective\"\nWorldBegin"
            ),
            PbrtErrorKind::Unsupported(_)
        ));
        assert!(matches!(
            k("Scale 0 1 1\nLookAt 0 0 0 0 0 1 0 1 0\nCamera \"perspective\"\nWorldBegin"),
            PbrtErrorKind::Unsupported(_)
        ));
        assert!(matches!(
            k("Camera \"perspective\"\nCamera \"perspective\"\nWorldBegin"),
            PbrtErrorKind::Placement(_)
        ));
        assert_eq!(k(""), PbrtErrorKind::Nesting("no WorldBegin".into()));
        assert!(matches!(k("WorldBegin\nAttributeEnd"), PbrtErrorKind::Nesting(_)));
        assert!(matches!(k("WorldBegin\nAttributeBegin"), PbrtErrorKind::Nesting(_)));
        assert!(matches!(
            k("WorldBegin\nTransform [ 1 0 0 1 0 1 0 0 0 0 1 0 0 0 0 1 ]"),
            PbrtErrorKind::Transform(_)
        ));
        assert!(matches!(
            k("WorldBegin\nTransform [ 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 2 ]"),
            PbrtErrorKind::Transform(_)
        ));
        assert!(matches!(k("WorldBegin\nRotate 10 0 0 0"), PbrtErrorKind::Transform(_)));
        // Materials: a shape without one, an undefined name, a redefinition, a missing type.
        assert!(matches!(
            k("WorldBegin\nShape \"trianglemesh\" \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ]"),
            PbrtErrorKind::Material(_)
        ));
        let e = parse("x.pbrt", &one("WorldBegin\nNamedMaterial \"q\"\nShape \"trianglemesh\" \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ]\n")).unwrap_err();
        assert_eq!((e.line, e.kind), (3, PbrtErrorKind::Material("\"q\" is not defined".into())));
        assert!(matches!(
            k(&format!("{HEAD}MakeNamedMaterial \"m\" \"string type\" \"diffuse\"")),
            PbrtErrorKind::Material(_)
        ));
        assert!(matches!(
            k("WorldBegin\nMakeNamedMaterial \"m\" \"rgb reflectance\" [ 1 1 1 ]"),
            PbrtErrorKind::Param(_)
        ));
        // The material of an AttributeBegin block ends with it.
        let s = parse(
            "x.pbrt",
            &one(&format!(
                "{HEAD}MakeNamedMaterial \"n\" \"string type\" \"diffuse\"\nAttributeBegin\nNamedMaterial \"n\"\nAttributeEnd\nShape \"trianglemesh\" \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ]\n"
            )),
        )
        .unwrap();
        assert_eq!(s.shapes[0].material, 0);
        // Area light and reverse orientation end with their block too.
        let s = parse(
            "x.pbrt",
            &body("AttributeBegin\nAreaLightSource \"diffuse\"\nReverseOrientation\nAttributeEnd\nShape \"trianglemesh\" \"point3 P\" [ 0 0 0 1 0 0 0 1 0 ]"),
        )
        .unwrap();
        assert!(!s.shapes[0].area_light && !s.shapes[0].reverse_orientation);
    }

    #[test]
    fn checks_paths_and_includes() {
        let k = |src: &str| kind("d/x.pbrt", &files(&[("d/x.pbrt", src.as_bytes())]));
        for p in [
            "/abs.pbrt",
            "../up.pbrt",
            "a/../b.pbrt",
            "./a.pbrt",
            "a//b.pbrt",
            "a\\b.pbrt",
            "c:x.pbrt",
            "",
            "a b.pbrt",
        ] {
            assert!(
                matches!(
                    k(&format!("Include \"{p}\"")),
                    PbrtErrorKind::Path(_) | PbrtErrorKind::Unsupported(_)
                ),
                "{p}"
            );
        }
        assert!(matches!(k("Include \"missing.pbrt\"\nWorldBegin"), PbrtErrorKind::Read(_)));
        assert!(matches!(kind("../x.pbrt", &Files::new()), PbrtErrorKind::Path(_)));
        // Includes and PLY names resolve against the top file's directory.
        let tri = write_ply(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], &[[0, 1, 2]], &[]);
        let fs = files(&[
            ("d/x.pbrt", b"Include \"sub.pbrt\"\nWorldBegin\nInclude \"g/geo.pbrt\"\n"),
            ("d/sub.pbrt", b"Film \"rgb\"\n"),
            ("d/g/geo.pbrt", b"MakeNamedMaterial \"m\" \"string type\" \"diffuse\"\nNamedMaterial \"m\"\nShape \"plymesh\" \"string filename\" \"g/t.ply\"\n"),
            ("d/g/t.ply", &tri),
        ]);
        let s = parse("d/x.pbrt", &fs).unwrap();
        assert_eq!(s.files, ["d/x.pbrt", "d/sub.pbrt", "d/g/geo.pbrt", "d/g/t.ply"]);
        // An Include inside d/g/geo.pbrt would resolve differently under the two readings.
        let mut fs2 = fs.clone();
        fs2.insert("d/g/geo.pbrt".into(), b"Include \"more.pbrt\"\n".to_vec());
        assert!(matches!(parse("d/x.pbrt", &fs2).unwrap_err().kind, PbrtErrorKind::Unsupported(_)));
        // Self-inclusion stops at the depth limit.
        let fs3 = files(&[("d/x.pbrt", b"Include \"x.pbrt\"\n")]);
        assert!(matches!(parse("d/x.pbrt", &fs3).unwrap_err().kind, PbrtErrorKind::Unsupported(_)));
        // The limit: 16 files open at once (a chain c0 -> c1 -> ... -> c15) parse, 17 do not.
        let chain = |n: usize| -> Files {
            (0..n)
                .map(|i| {
                    let body = if i + 1 < n {
                        format!("Include \"c{}.pbrt\"\n", i + 1)
                    } else {
                        "WorldBegin\n".into()
                    };
                    (format!("d/c{i}.pbrt"), body.into_bytes())
                })
                .collect()
        };
        assert!(parse("d/c0.pbrt", &chain(MAX_INCLUDE_DEPTH)).is_ok());
        let e = parse("d/c0.pbrt", &chain(MAX_INCLUDE_DEPTH + 1)).unwrap_err();
        assert_eq!((e.file.as_str(), e.line), ("d/c15.pbrt", 1));
        assert_eq!(e.kind, PbrtErrorKind::Unsupported("Include nesting deeper than 16".into()));
    }

    #[test]
    fn random_damage_never_panics() {
        let base = sample();
        let mut rng = Rng::new(0x0091_7002, 0, 0);
        let names: Vec<String> = base.keys().filter(|k| k.ends_with(".pbrt")).cloned().collect();
        let (mut ok, mut err) = (0, 0);
        for _ in 0..2000 {
            let mut fs = base.clone();
            let f = names[rng.below_u32(names.len() as u32) as usize].clone();
            let b = fs.get_mut(&f).unwrap();
            for _ in 0..rng.range_i32(1, 4) {
                if b.is_empty() {
                    break;
                }
                let i = rng.below_u32(b.len() as u32) as usize;
                match rng.range_i32(0, 4) {
                    0 => b[i] = b"\"[]# \n0123456789-.eAWS"[rng.below_u32(22) as usize],
                    1 => b.truncate(i),
                    2 => b.insert(i, rng.range_i32(0, 256) as u8),
                    _ => {
                        b.remove(i);
                    }
                }
            }
            match parse("s/top.pbrt", &fs) {
                Ok(s) => {
                    ok += 1;
                    let n = s.mesh.positions.len() as u32;
                    assert!(s.mesh.triangles.iter().all(|t| t.v.iter().all(|&i| i < n)));
                    assert!(
                        s.mesh.triangles.iter().all(|t| (t.material.unwrap() as usize) < s.materials.len())
                    );
                }
                Err(_) => err += 1,
            }
        }
        assert!(ok > 0 && err > 0, "{ok} {err}");
    }
}
