//! A minimal binary PLY reader for the pbrt-v4 W-LIT scenes (`crate::pbrt`, `crate::lit_pbrt`):
//! triangle geometry only.
//!
//! Dev, test and benchmark use only (this crate's rule). It reads what the pinned scenes use and
//! refuses everything else with a typed [`PlyError`]; it never panics on bad input (tests: hand-
//! made files and random mutations of them).
//!
//! # What it reads
//!
//! * The header: ASCII lines ending in `\n` (a `\r` anywhere in the header is refused), first
//!   line exactly `ply`, then `format binary_little_endian 1.0` (`ascii` and
//!   `binary_big_endian` are [`PlyError::Unsupported`]), `comment` and `obj_info` lines
//!   (skipped), `element`, `property` and `end_header` lines. At most 64 KiB of header.
//! * Exactly two elements, `vertex` then `face`; any other element is
//!   [`PlyError::Unsupported`].
//! * `vertex`: scalar properties only (`char`/`int8`, `uchar`/`uint8`, `short`/`int16`,
//!   `ushort`/`uint16`, `int`/`int32`, `uint`/`uint32`, `float`/`float32`, `double`/`float64`;
//!   names unique). `x`, `y` and `z` must be present and `float`/`float32`; every other
//!   property (normals, texture coordinates, ...) is skipped by its size.
//! * `face`: exactly one property, `property list uchar|uint8 int|int32|uint|uint32
//!   vertex_indices` (or `vertex_index`). Every face must have 3 vertices
//!   ([`PlyError::FaceArity`]: pbrt-v4 would turn quads into bilinear patches, which this reader
//!   does not do), every index must be below the vertex count ([`PlyError::VertexIndex`]).
//! * The body must end exactly after the last face ([`PlyError::TrailingBytes`]); positions must
//!   be finite ([`PlyError::NonFinite`]). Sizes are checked with overflow checks before anything
//!   is allocated ([`PlyError::Truncated`]).
//!
//! Positions are returned as the file's f32 values; `crate::pbrt` widens them to f64 exactly.

/// Why a PLY file was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlyError {
    /// The file does not start with the line `ply`.
    Magic,
    /// A header line is malformed (what is wrong).
    Header(String),
    /// A valid PLY feature this reader does not support (what).
    Unsupported(String),
    /// The body is shorter than the header declares: bytes needed (at least), bytes present.
    Truncated {
        /// Bytes the header's counts need from the start of the body (at least).
        needed: u64,
        /// Bytes after the header.
        got: u64,
    },
    /// Bytes after the last face.
    TrailingBytes(u64),
    /// A face that is not a triangle: face index, vertex count.
    FaceArity {
        /// Face index.
        face: u64,
        /// Its vertex count.
        n: u8,
    },
    /// A vertex index outside `0 .. count`: face, index, vertex count.
    VertexIndex {
        /// Face index.
        face: u64,
        /// The index as stored (signed for `int` indices).
        index: i64,
        /// The vertex count.
        count: u64,
    },
    /// A non-finite position (vertex index).
    NonFinite {
        /// Vertex index.
        vertex: u64,
    },
}

impl core::fmt::Display for PlyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            PlyError::Magic => f.write_str("not a PLY file (first line is not \"ply\")"),
            PlyError::Header(w) => write!(f, "PLY header: {w}"),
            PlyError::Unsupported(w) => write!(f, "unsupported PLY feature: {w}"),
            PlyError::Truncated { needed, got } => {
                write!(f, "PLY body has {got} bytes, the header needs at least {needed}")
            }
            PlyError::TrailingBytes(n) => write!(f, "{n} bytes after the last PLY face"),
            PlyError::FaceArity { face, n } => write!(f, "PLY face {face} has {n} vertices, not 3"),
            PlyError::VertexIndex { face, index, count } => {
                write!(f, "PLY face {face}: vertex index {index} outside 0..{count}")
            }
            PlyError::NonFinite { vertex } => write!(f, "PLY vertex {vertex} has a non-finite coordinate"),
        }
    }
}

impl std::error::Error for PlyError {}

/// The triangles of a PLY file, in object space.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlyMesh {
    /// Vertex positions (`x`, `y`, `z`), as stored.
    pub positions: Vec<[f32; 3]>,
    /// Triangles (vertex indices, below `positions.len()`), in file order.
    pub triangles: Vec<[u32; 3]>,
}

/// Largest header the reader scans.
const MAX_HEADER: usize = 64 * 1024;

fn scalar_size(t: &str) -> Option<usize> {
    Some(match t {
        "char" | "int8" | "uchar" | "uint8" => 1,
        "short" | "int16" | "ushort" | "uint16" => 2,
        "int" | "int32" | "uint" | "uint32" | "float" | "float32" => 4,
        "double" | "float64" => 8,
        _ => return None,
    })
}

#[derive(Default)]
struct Element {
    name: String,
    count: u64,
    /// Scalar properties: (type, name).
    scalars: Vec<(String, String)>,
    /// List properties: (count type, item type, name).
    lists: Vec<(String, String, String)>,
}

/// Reads a binary little-endian PLY file (module documentation).
pub fn read_ply(bytes: &[u8]) -> Result<PlyMesh, PlyError> {
    // Header lines.
    let mut pos = 0usize;
    let mut lines: Vec<&str> = Vec::new();
    loop {
        let rest = &bytes[pos..];
        let Some(nl) = rest.iter().position(|&b| b == b'\n') else {
            return Err(if lines.is_empty() {
                PlyError::Magic
            } else {
                PlyError::Header("no end_header".into())
            });
        };
        if pos + nl >= MAX_HEADER {
            return Err(PlyError::Header(format!("header longer than {MAX_HEADER} bytes")));
        }
        let raw = &rest[..nl];
        if lines.is_empty() && raw != b"ply" {
            return Err(PlyError::Magic);
        }
        if raw.contains(&b'\r') {
            return Err(PlyError::Header("carriage return in the header".into()));
        }
        if !raw.iter().all(|&b| b == b' ' || b == b'\t' || (0x21..0x7f).contains(&b)) {
            return Err(PlyError::Header("non-ASCII or control byte in the header".into()));
        }
        let line = core::str::from_utf8(raw).map_err(|_| PlyError::Header("not ASCII".into()))?;
        pos += nl + 1;
        lines.push(line);
        if line == "end_header" {
            break;
        }
    }
    let mut format_seen = false;
    let mut elements: Vec<Element> = Vec::new();
    for line in &lines[1..lines.len() - 1] {
        let w: Vec<&str> = line.split_ascii_whitespace().collect();
        match w.first().copied() {
            Some("comment") | Some("obj_info") => {}
            Some("format") => {
                if format_seen || !elements.is_empty() {
                    return Err(PlyError::Header("misplaced format line".into()));
                }
                if w.len() != 3 || w[2] != "1.0" {
                    return Err(PlyError::Header(format!("format line {line:?}")));
                }
                match w[1] {
                    "binary_little_endian" => format_seen = true,
                    "ascii" | "binary_big_endian" => {
                        return Err(PlyError::Unsupported(format!("format {}", w[1])));
                    }
                    _ => return Err(PlyError::Header(format!("format line {line:?}"))),
                }
            }
            Some("element") => {
                if !format_seen {
                    return Err(PlyError::Header("element before format".into()));
                }
                if w.len() != 3 || !w[2].bytes().all(|b| b.is_ascii_digit()) {
                    return Err(PlyError::Header(format!("element line {line:?}")));
                }
                let count =
                    w[2].parse::<u64>().map_err(|_| PlyError::Header(format!("element count {:?}", w[2])))?;
                elements.push(Element { name: w[1].to_string(), count, ..Element::default() });
            }
            Some("property") => {
                let Some(e) = elements.last_mut() else {
                    return Err(PlyError::Header("property before any element".into()));
                };
                if w.len() == 3 && w[1] != "list" {
                    if scalar_size(w[1]).is_none() {
                        return Err(PlyError::Header(format!("property type {:?}", w[1])));
                    }
                    e.scalars.push((w[1].to_string(), w[2].to_string()));
                } else if w.len() == 5 && w[1] == "list" {
                    if scalar_size(w[2]).is_none() || scalar_size(w[3]).is_none() {
                        return Err(PlyError::Header(format!("list property {line:?}")));
                    }
                    e.lists.push((w[2].to_string(), w[3].to_string(), w[4].to_string()));
                } else {
                    return Err(PlyError::Header(format!("property line {line:?}")));
                }
            }
            _ => return Err(PlyError::Header(format!("unknown header line {line:?}"))),
        }
    }
    if !format_seen {
        return Err(PlyError::Header("no format line".into()));
    }
    let names: Vec<&str> = elements.iter().map(|e| e.name.as_str()).collect();
    if names != ["vertex", "face"] {
        return Err(PlyError::Unsupported(format!("elements {names:?} (need exactly vertex, face)")));
    }
    let (ve, fe) = (&elements[0], &elements[1]);
    // Vertex layout.
    if !ve.lists.is_empty() {
        return Err(PlyError::Unsupported("list property in vertex".into()));
    }
    let mut stride = 0usize;
    let mut xyz = [None; 3];
    for (i, (t, name)) in ve.scalars.iter().enumerate() {
        if ve.scalars[..i].iter().any(|(_, n)| n == name) {
            return Err(PlyError::Header(format!("duplicate vertex property {name:?}")));
        }
        if let Some(k) = ["x", "y", "z"].iter().position(|c| c == name) {
            if t != "float" && t != "float32" {
                return Err(PlyError::Unsupported(format!("vertex {name} of type {t}")));
            }
            xyz[k] = Some(stride);
        }
        stride += scalar_size(t).expect("checked");
    }
    let [Some(ox), Some(oy), Some(oz)] = xyz else {
        return Err(PlyError::Unsupported("vertex without x, y and z".into()));
    };
    // Face layout.
    if !fe.scalars.is_empty() || fe.lists.len() != 1 {
        return Err(PlyError::Unsupported("face must have exactly one list property".into()));
    }
    let (ct, it, iname) = &fe.lists[0];
    if iname != "vertex_indices" && iname != "vertex_index" {
        return Err(PlyError::Unsupported(format!("face list {iname:?}")));
    }
    if ct != "uchar" && ct != "uint8" {
        return Err(PlyError::Unsupported(format!("face list count type {ct}")));
    }
    let signed = match it.as_str() {
        "int" | "int32" => true,
        "uint" | "uint32" => false,
        _ => return Err(PlyError::Unsupported(format!("face index type {it}"))),
    };
    // Sizes before allocating.
    let body = &bytes[pos..];
    let got = body.len() as u64;
    let vbytes = ve.count.checked_mul(stride as u64);
    let fmin = fe.count.checked_mul(13);
    let needed = vbytes.and_then(|v| fmin.and_then(|f| v.checked_add(f)));
    match needed {
        Some(n) if n <= got => {}
        Some(n) => return Err(PlyError::Truncated { needed: n, got }),
        None => return Err(PlyError::Truncated { needed: u64::MAX, got }),
    }
    if ve.count > u32::MAX as u64 {
        return Err(PlyError::Unsupported("more than 2^32 - 1 vertices".into()));
    }
    let nv = ve.count as usize;
    let f32_at = |o: usize| f32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]);
    let mut positions = Vec::with_capacity(nv);
    for v in 0..nv {
        let b = v * stride;
        let p = [f32_at(b + ox), f32_at(b + oy), f32_at(b + oz)];
        if !p.iter().all(|c| c.is_finite()) {
            return Err(PlyError::NonFinite { vertex: v as u64 });
        }
        positions.push(p);
    }
    let mut at = nv * stride;
    let mut triangles = Vec::with_capacity(fe.count as usize);
    for face in 0..fe.count {
        // The size check above covers 13 bytes per face; a longer face is checked here.
        let Some(&n) = body.get(at) else {
            return Err(PlyError::Truncated { needed: at as u64 + 1, got });
        };
        if n != 3 {
            return Err(PlyError::FaceArity { face, n });
        }
        if at + 13 > body.len() {
            return Err(PlyError::Truncated { needed: at as u64 + 13, got });
        }
        let mut t = [0u32; 3];
        for (k, slot) in t.iter_mut().enumerate() {
            let o = at + 1 + 4 * k;
            let raw = [body[o], body[o + 1], body[o + 2], body[o + 3]];
            let index = if signed { i32::from_le_bytes(raw) as i64 } else { u32::from_le_bytes(raw) as i64 };
            if index < 0 || index as u64 >= ve.count {
                return Err(PlyError::VertexIndex { face, index, count: ve.count });
            }
            *slot = index as u32;
        }
        triangles.push(t);
        at += 13;
    }
    if at != body.len() {
        return Err(PlyError::TrailingBytes((body.len() - at) as u64));
    }
    Ok(PlyMesh { positions, triangles })
}

/// Writes a binary little-endian PLY file with `float x y z` per vertex (plus `extra` float
/// properties of value 0, e.g. normals) and `list uchar int vertex_indices` triangles: the
/// layout of the pbrt-v4 scenes' files. For tests and tools.
pub fn write_ply(positions: &[[f32; 3]], triangles: &[[u32; 3]], extra: &[&str]) -> Vec<u8> {
    let mut h = format!(
        "ply\nformat binary_little_endian 1.0\ncomment written by vx-fixtures\nelement vertex {}\n",
        positions.len()
    );
    for c in ["x", "y", "z"].iter().chain(extra) {
        h.push_str(&format!("property float {c}\n"));
    }
    h.push_str(&format!(
        "element face {}\nproperty list uint8 int vertex_indices\nend_header\n",
        triangles.len()
    ));
    let mut out = h.into_bytes();
    for p in positions {
        for c in p {
            out.extend_from_slice(&c.to_le_bytes());
        }
        for _ in extra {
            out.extend_from_slice(&0f32.to_le_bytes());
        }
    }
    for t in triangles {
        out.push(3);
        for &i in t {
            out.extend_from_slice(&(i as i32).to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_core::Rng;

    fn quad() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
        (vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.5]], vec![[0, 1, 2], [0, 2, 3]])
    }

    /// The header of [`write_ply`]'s output for `quad()` with the given extras, and its body.
    fn split(bytes: &[u8]) -> (String, Vec<u8>) {
        let end = bytes.windows(11).position(|w| w == b"end_header\n").unwrap() + 11;
        (String::from_utf8(bytes[..end].to_vec()).unwrap(), bytes[end..].to_vec())
    }

    fn with_header(header: &str, body: &[u8]) -> Vec<u8> {
        let mut v = header.as_bytes().to_vec();
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn reads_what_it_writes_with_skipped_properties() {
        let (p, t) = quad();
        for extra in [&[][..], &["nx", "ny", "nz"][..], &["nx", "ny", "nz", "u", "v"][..]] {
            let m = read_ply(&write_ply(&p, &t, extra)).unwrap();
            assert_eq!(m.positions, p);
            assert_eq!(m.triangles, t);
        }
    }

    #[test]
    fn reads_other_scalar_types_and_orders() {
        // x after a double and a uchar; uint indices; obj_info and comments.
        let h = "ply\nformat binary_little_endian 1.0\nobj_info hand-made\nelement vertex 3\nproperty double \
                 w\nproperty uchar r\nproperty float z\nproperty float x\nproperty float y\nelement face 1\n\
                 comment between\nproperty list uchar uint vertex_index\nend_header\n";
        let mut body = Vec::new();
        for (i, v) in [[1.0f32, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]].iter().enumerate() {
            body.extend_from_slice(&(i as f64).to_le_bytes());
            body.push(7);
            for c in [v[2], v[0], v[1]] {
                body.extend_from_slice(&c.to_le_bytes());
            }
        }
        body.push(3);
        for i in [2u32, 0, 1] {
            body.extend_from_slice(&i.to_le_bytes());
        }
        let m = read_ply(&with_header(h, &body)).unwrap();
        assert_eq!(m.positions, vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]]);
        assert_eq!(m.triangles, vec![[2, 0, 1]]);
    }

    #[test]
    fn refuses_what_it_does_not_support() {
        let (p, t) = quad();
        let good = write_ply(&p, &t, &["nx"]);
        let (h, body) = split(&good);
        let bad = |header: String| read_ply(&with_header(&header, &body)).unwrap_err();
        assert_eq!(read_ply(b"PLY\n").unwrap_err(), PlyError::Magic);
        assert_eq!(read_ply(b"").unwrap_err(), PlyError::Magic);
        assert_eq!(read_ply(b"ply").unwrap_err(), PlyError::Magic);
        assert!(matches!(bad(h.replace("binary_little_endian", "ascii")), PlyError::Unsupported(_)));
        assert!(matches!(
            bad(h.replace("binary_little_endian", "binary_big_endian")),
            PlyError::Unsupported(_)
        ));
        assert!(matches!(bad(h.replace(" 1.0", " 2.0")), PlyError::Header(_)));
        assert!(matches!(bad(h.replace("ply\n", "ply\r\n")), PlyError::Magic));
        assert!(matches!(
            bad(h.replace("property float nx\n", "property float nx\r\n")),
            PlyError::Header(_)
        ));
        assert!(matches!(bad(h.replace("property float x", "property double x")), PlyError::Unsupported(_)));
        assert!(matches!(bad(h.replace("property float y\n", "")), PlyError::Unsupported(_)));
        assert!(matches!(bad(h.replace("property float nx", "property float x")), PlyError::Header(_)));
        assert!(matches!(bad(h.replace("property float nx", "property float128 nx")), PlyError::Header(_)));
        assert!(matches!(
            bad(h.replace("property float nx", "property list uchar float nx")),
            PlyError::Unsupported(_)
        ));
        assert!(matches!(bad(h.replace("uint8 int", "ushort int")), PlyError::Unsupported(_)));
        assert!(matches!(bad(h.replace("uint8 int", "uint8 short")), PlyError::Unsupported(_)));
        assert!(matches!(bad(h.replace("vertex_indices", "corners")), PlyError::Unsupported(_)));
        assert!(matches!(
            bad(h.replace("end_header", "property uchar flags\nend_header")),
            PlyError::Unsupported(_)
        ));
        assert!(matches!(
            bad(h.replace("end_header", "element edge 0\nproperty int a\nend_header")),
            PlyError::Unsupported(_)
        ));
        assert!(matches!(bad(h.replace("element face", "element faces")), PlyError::Unsupported(_)));
        assert!(matches!(bad(h.replace("element vertex 4", "element vertex -4")), PlyError::Header(_)));
        assert!(matches!(bad(h.replace("element vertex 4", "element vertex 4 x")), PlyError::Header(_)));
        assert!(matches!(bad(h.replace("comment", "remark")), PlyError::Header(_)));
        assert!(matches!(bad(h.replace("format binary_little_endian 1.0\n", "")), PlyError::Header(_)));
        assert!(matches!(bad(h.replace("end_header\n", "end_header \n")), PlyError::Header(_)));
        assert!(matches!(bad(h.replace("comment written", "comment w\u{e9}")), PlyError::Header(_)));
        // A header without end_header, and one longer than the limit.
        assert!(matches!(read_ply(h.replace("end_header\n", "").as_bytes()), Err(PlyError::Header(_))));
        let long = h.replace("comment", &format!("comment {}", "x".repeat(MAX_HEADER)));
        assert!(matches!(bad(long), PlyError::Header(_)));
    }

    #[test]
    fn checks_the_body() {
        let (p, t) = quad();
        let good = write_ply(&p, &t, &[]);
        let (h, body) = split(&good);
        // Truncated anywhere: a typed error, never a panic.
        for cut in 0..body.len() {
            let e = read_ply(&with_header(&h, &body[..cut])).unwrap_err();
            assert!(matches!(e, PlyError::Truncated { .. }), "{cut}: {e:?}");
        }
        let mut extra = body.clone();
        extra.push(0);
        assert_eq!(read_ply(&with_header(&h, &extra)).unwrap_err(), PlyError::TrailingBytes(1));
        // A quad face.
        let quads = write_ply(&p, &[[0, 1, 2]], &[]);
        let (qh, mut qb) = split(&quads);
        let n = qb.len();
        qb[n - 13] = 4;
        qb.extend_from_slice(&3i32.to_le_bytes());
        assert_eq!(read_ply(&with_header(&qh, &qb)).unwrap_err(), PlyError::FaceArity { face: 0, n: 4 });
        // Index out of range and negative.
        for (bad, want) in [(4i32, 4i64), (-1, -1), (i32::MAX, i32::MAX as i64)] {
            let mut b = body.clone();
            let o = 4 * 12 + 13 + 1 + 4; // face 1, second index
            b[o..o + 4].copy_from_slice(&bad.to_le_bytes());
            assert_eq!(
                read_ply(&with_header(&h, &b)).unwrap_err(),
                PlyError::VertexIndex { face: 1, index: want, count: 4 }
            );
        }
        // Non-finite positions.
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut b = body.clone();
            b[2 * 12 + 4..2 * 12 + 8].copy_from_slice(&v.to_le_bytes());
            assert_eq!(read_ply(&with_header(&h, &b)).unwrap_err(), PlyError::NonFinite { vertex: 2 });
        }
        // Counts whose sizes overflow or exceed the body are refused before allocating.
        for (from, to) in
            [("vertex 4", "vertex 18446744073709551615"), ("face 2", "face 18446744073709551615")]
        {
            assert!(matches!(
                read_ply(&with_header(&h.replace(from, to), &body)),
                Err(PlyError::Truncated { .. })
            ));
        }
        assert!(matches!(
            read_ply(&with_header(&h.replace("vertex 4", "vertex 99999999"), &body)),
            Err(PlyError::Truncated { .. })
        ));
        // Fewer faces than the body holds: trailing bytes.
        assert_eq!(
            read_ply(&with_header(&h.replace("face 2", "face 1"), &body)).unwrap_err(),
            PlyError::TrailingBytes(13)
        );
        // An empty mesh is valid.
        let e = read_ply(&write_ply(&[], &[], &[])).unwrap();
        assert!(e.positions.is_empty() && e.triangles.is_empty());
    }

    #[test]
    fn random_damage_never_panics() {
        let (p, t) = quad();
        let good = write_ply(&p, &t, &["nx", "ny", "nz"]);
        let mut rng = Rng::new(0x0091_7001, 0, 0);
        let (mut ok, mut err) = (0, 0);
        for _ in 0..3000 {
            let mut b = good.clone();
            for _ in 0..rng.range_i32(1, 4) {
                if b.is_empty() {
                    break;
                }
                let i = rng.range_i32(0, b.len() as i32) as usize;
                match rng.range_i32(0, 3) {
                    0 => b[i] = rng.range_i32(0, 256) as u8,
                    1 => b.truncate(i),
                    _ => b.insert(i, rng.range_i32(0, 256) as u8),
                }
            }
            match read_ply(&b) {
                Ok(m) => {
                    ok += 1;
                    assert!(m.triangles.iter().flatten().all(|&i| (i as usize) < m.positions.len()));
                }
                Err(_) => err += 1,
            }
        }
        assert!(ok > 0 && err > 0, "{ok} {err}");
    }
}
