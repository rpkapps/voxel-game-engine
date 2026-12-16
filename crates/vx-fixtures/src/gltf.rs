//! A minimal glTF 2.0 reader for the W-LIT scenes (`crate::lit`): triangle geometry only.
//!
//! Dev, test and benchmark use only (this crate's rule). It reads what voxelising a scene needs
//! and rejects everything else with a typed [`GltfError`]; it never panics on bad input (tests:
//! hand-made files under `tests/data/gltf/` and their mutations).
//!
//! # What it reads
//!
//! * The JSON (`.gltf`, strict RFC 8259 through `vx-json`), `asset.version` "2.0" (a
//!   `minVersion` above 2.0 or any `extensionsRequired` entry is rejected).
//! * The scene `scene` (or scene 0 when absent), its root nodes and their descendants. A node
//!   has either `matrix` (16 numbers, column-major, bottom row exactly 0 0 0 1) or any of
//!   `translation`, `rotation` (unit quaternion x y z w, used as given) and `scale`, composed as
//!   `T · R · S`; a node's world transform is `parent · local`. The graph must be a forest: a node
//!   reached twice (a cycle, or two parents) is [`GltfError::NodeGraph`].
//! * Meshes and primitives: `mode` 4 (triangles; the default) only, other modes are
//!   [`GltfError::Unsupported`]. Attribute `POSITION` (FLOAT `VEC3`, not normalised, not sparse,
//!   `byteStride` honoured: 12 to 252, a multiple of 4), optional `indices` (UNSIGNED_BYTE, SHORT
//!   or INT `SCALAR`, tightly packed; without indices every 3 consecutive vertices form a
//!   triangle) and the primitive's `material` index. Other attributes are ignored.
//! * Exactly one buffer, an external file named by a relative `uri` resolved against the
//!   `.gltf`'s directory. Data URIs, absolute paths, URI schemes, `\`, `%` escapes and `..`
//!   segments are [`GltfError::BadUri`].
//!
//! # Arithmetic (fixed order, f64)
//!
//! JSON numbers are taken as f64 (the nearest double to the decimal text) and positions as f32
//! widened to f64. Matrices are multiplied as `c[col][row] = Σ_k a[k][row] · b[col][k]`, summed
//! k = 0, 1, 2, 3 left to right; a point is transformed as
//! `x' = m[0][r]·x + m[1][r]·y + m[2][r]·z + m[3][r]`, left to right. No fused multiply-add
//! (Rust never contracts), so the result is the same on every platform.

use std::path::Path;

use vx_json::Value;

/// Why a glTF file was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GltfError {
    /// The JSON text is not valid strict JSON (the parser's message).
    Json(String),
    /// Not a glTF 2.0 file this reader can read (`asset.version` or `minVersion`).
    Version(String),
    /// A required property is missing: (location, property).
    Missing(String, &'static str),
    /// A property has the wrong type or an invalid value: (location, what is wrong).
    Invalid(String, &'static str),
    /// An index refers to an element that does not exist (location of the reference).
    BadReference(String),
    /// A glTF feature this reader does not support (what).
    Unsupported(String),
    /// A buffer URI that is not a plain relative path (the URI).
    BadUri(String),
    /// An accessor or buffer view reads outside its buffer view or buffer, or a size overflows
    /// (location).
    OutOfBounds(String),
    /// A vertex index is not below the `POSITION` accessor's count.
    VertexIndex {
        /// Location of the indices accessor.
        at: String,
        /// The index.
        index: u64,
        /// The vertex count.
        count: u64,
    },
    /// The node graph is not a forest: this node is reached twice (cycle or two parents).
    NodeGraph(usize),
    /// A non-finite position or transform component (location).
    NonFinite(String),
    /// The binary buffer is shorter than its declared `byteLength`.
    BufferTooShort {
        /// `buffers[0].byteLength`.
        expected: u64,
        /// Bytes read.
        got: u64,
    },
    /// Reading a file failed: (path, message).
    Io(String, String),
}

impl core::fmt::Display for GltfError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            GltfError::Json(m) => write!(f, "glTF: invalid JSON: {m}"),
            GltfError::Version(v) => write!(f, "glTF: unsupported version {v}"),
            GltfError::Missing(at, p) => write!(f, "glTF: {at}: missing `{p}`"),
            GltfError::Invalid(at, why) => write!(f, "glTF: {at}: {why}"),
            GltfError::BadReference(at) => write!(f, "glTF: {at}: reference to a missing element"),
            GltfError::Unsupported(what) => write!(f, "glTF: unsupported: {what}"),
            GltfError::BadUri(u) => write!(f, "glTF: buffer uri {u:?} is not a plain relative path"),
            GltfError::OutOfBounds(at) => write!(f, "glTF: {at}: reads outside its buffer"),
            GltfError::VertexIndex { at, index, count } => {
                write!(f, "glTF: {at}: vertex index {index} is not below the vertex count {count}")
            }
            GltfError::NodeGraph(n) => write!(f, "glTF: node {n} is reached twice (cycle or two parents)"),
            GltfError::NonFinite(at) => write!(f, "glTF: {at}: non-finite number"),
            GltfError::BufferTooShort { expected, got } => {
                write!(f, "glTF: buffer has {got} bytes, byteLength says {expected}")
            }
            GltfError::Io(p, m) => write!(f, "glTF: cannot read {p}: {m}"),
        }
    }
}

impl std::error::Error for GltfError {}

type R<T> = Result<T, GltfError>;

/// glTF component type FLOAT.
pub const FLOAT: u64 = 5126;
/// glTF component type UNSIGNED_BYTE.
pub const UNSIGNED_BYTE: u64 = 5121;
/// glTF component type UNSIGNED_SHORT.
pub const UNSIGNED_SHORT: u64 = 5123;
/// glTF component type UNSIGNED_INT.
pub const UNSIGNED_INT: u64 = 5125;
/// glTF primitive mode TRIANGLES.
pub const TRIANGLES: u64 = 4;

/// A 4 × 4 matrix, column-major (`m[col][row]`).
pub type Mat4 = [[f64; 4]; 4];

/// The identity matrix.
pub const IDENTITY: Mat4 =
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// `a · b` (column-major), summed in the fixed order of the module documentation.
pub fn mat_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut c = [[0.0; 4]; 4];
    for (col, cc) in c.iter_mut().enumerate() {
        for (row, v) in cc.iter_mut().enumerate() {
            *v =
                a[0][row] * b[col][0] + a[1][row] * b[col][1] + a[2][row] * b[col][2] + a[3][row] * b[col][3];
        }
    }
    c
}

/// `m · (p, 1)` (an affine point transform), in the fixed order of the module documentation.
pub fn transform_point(m: &Mat4, p: [f64; 3]) -> [f64; 3] {
    let mut out = [0.0; 3];
    for (r, o) in out.iter_mut().enumerate() {
        *o = m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
    }
    out
}

/// `T · R · S` from a translation, a quaternion `(x, y, z, w)` and a scale.
pub fn trs(t: [f64; 3], q: [f64; 4], s: [f64; 3]) -> Mat4 {
    let [x, y, z, w] = q;
    // Rotation matrix of a unit quaternion, r[row][col].
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    let mut m = IDENTITY;
    for col in 0..3 {
        for row in 0..3 {
            m[col][row] = r[row][col] * s[col];
        }
    }
    m[3] = [t[0], t[1], t[2], 1.0];
    m
}

/// One triangle: indices into [`TriangleMesh::positions`] and its primitive's material index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Triangle {
    /// Vertex indices.
    pub v: [u32; 3],
    /// The primitive's `material` (`None`: the primitive has none).
    pub material: Option<u32>,
}

/// The triangles of a scene in world space (metres, glTF axes: +Y up).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriangleMesh {
    /// Vertex positions after the node transforms (each node instance of a mesh has its own).
    pub positions: Vec<[f64; 3]>,
    /// Triangles in traversal order: scene roots in order, depth first (a node before its
    /// children, children in order), primitives in order, triangles in index order.
    pub triangles: Vec<Triangle>,
}

#[derive(Clone, Debug)]
struct Accessor {
    buffer_view: Option<usize>,
    byte_offset: u64,
    component_type: u64,
    normalized: bool,
    count: u64,
    kind: String,
    sparse: bool,
}

#[derive(Clone, Debug)]
struct BufferView {
    byte_offset: u64,
    byte_length: u64,
    byte_stride: Option<u64>,
}

#[derive(Clone, Debug)]
struct Primitive {
    position: usize,
    indices: Option<usize>,
    material: Option<usize>,
    mode: u64,
}

#[derive(Clone, Debug)]
struct Node {
    mesh: Option<usize>,
    children: Vec<usize>,
    local: Mat4,
}

/// A parsed glTF document (the subset this reader uses, references checked).
#[derive(Clone, Debug)]
pub struct Document {
    accessors: Vec<Accessor>,
    views: Vec<BufferView>,
    buffer_uri: String,
    buffer_len: u64,
    meshes: Vec<Vec<Primitive>>,
    nodes: Vec<Node>,
    scene_roots: Vec<usize>,
    material_names: Vec<Option<String>>,
}

fn at(base: &str, i: usize) -> String {
    format!("{base}/{i}")
}

fn obj<'a>(v: &'a Value, loc: &str) -> R<&'a vx_json::Map> {
    v.as_object().ok_or_else(|| GltfError::Invalid(loc.to_string(), "not an object"))
}

fn arr<'a>(o: &'a vx_json::Map, key: &'static str, loc: &str) -> R<&'a [Value]> {
    match o.get(key) {
        None => Ok(&[]),
        Some(v) => v
            .as_array()
            .map(|a| a.as_slice())
            .ok_or_else(|| GltfError::Invalid(format!("{loc}/{key}"), "not an array")),
    }
}

fn opt_u64(o: &vx_json::Map, key: &'static str, loc: &str) -> R<Option<u64>> {
    match o.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_u64()
            .map(Some)
            .ok_or_else(|| GltfError::Invalid(format!("{loc}/{key}"), "not a non-negative integer")),
    }
}

fn req_u64(o: &vx_json::Map, key: &'static str, loc: &str) -> R<u64> {
    opt_u64(o, key, loc)?.ok_or_else(|| GltfError::Missing(loc.to_string(), key))
}

fn index(v: u64, len: usize, loc: String) -> R<usize> {
    if v < len as u64 { Ok(v as usize) } else { Err(GltfError::BadReference(loc)) }
}

fn numbers<const N: usize>(o: &vx_json::Map, key: &'static str, loc: &str) -> R<Option<[f64; N]>> {
    let Some(v) = o.get(key) else { return Ok(None) };
    let l = format!("{loc}/{key}");
    let a = v.as_array().ok_or_else(|| GltfError::Invalid(l.clone(), "not an array"))?;
    if a.len() != N {
        return Err(GltfError::Invalid(l, "wrong number of components"));
    }
    let mut out = [0.0; N];
    for (o, x) in out.iter_mut().zip(a) {
        *o = x.as_f64().ok_or_else(|| GltfError::Invalid(l.clone(), "not a number"))?;
        if !o.is_finite() {
            return Err(GltfError::NonFinite(l));
        }
    }
    Ok(Some(out))
}

/// Checks a buffer URI: a relative path of `/`-separated segments, none empty or `..`, without
/// a scheme, drive letter, `\` or `%` escape.
pub fn check_uri(uri: &str) -> R<()> {
    let bad = uri.is_empty()
        || uri.starts_with("data:")
        || uri.starts_with('/')
        || uri.contains(['\\', ':', '%', '?', '#'])
        || uri.chars().any(|c| c.is_control())
        || uri.split('/').any(|s| s.is_empty() || s == "..");
    if bad { Err(GltfError::BadUri(uri.to_string())) } else { Ok(()) }
}

impl Document {
    /// Parses and checks the JSON part of a glTF 2.0 file.
    pub fn parse(text: &str) -> R<Document> {
        let root = vx_json::parse(text).map_err(|e| GltfError::Json(e.to_string()))?;
        let root = obj(&root, "")?;
        let asset =
            obj(root.get("asset").ok_or_else(|| GltfError::Missing(String::new(), "asset"))?, "/asset")?;
        let version = asset
            .get("version")
            .and_then(Value::as_str)
            .ok_or_else(|| GltfError::Missing("/asset".into(), "version"))?;
        if version != "2.0" {
            return Err(GltfError::Version(version.to_string()));
        }
        if let Some(mv) = asset.get("minVersion") {
            let mv =
                mv.as_str().ok_or_else(|| GltfError::Invalid("/asset/minVersion".into(), "not a string"))?;
            if mv != "2.0" {
                return Err(GltfError::Version(format!("minVersion {mv}")));
            }
        }
        if let Some(r) = root.get("extensionsRequired") {
            let r = r
                .as_array()
                .ok_or_else(|| GltfError::Invalid("/extensionsRequired".into(), "not an array"))?;
            if let Some(first) = r.first() {
                return Err(GltfError::Unsupported(format!(
                    "required extension {}",
                    first.as_str().unwrap_or("?")
                )));
            }
        }

        let buffers = arr(root, "buffers", "")?;
        if buffers.len() != 1 {
            return Err(GltfError::Unsupported(format!(
                "{} buffers (exactly one is supported)",
                buffers.len()
            )));
        }
        let b0 = obj(&buffers[0], "/buffers/0")?;
        let buffer_len = req_u64(b0, "byteLength", "/buffers/0")?;
        let buffer_uri = match b0.get("uri") {
            None => return Err(GltfError::Unsupported("a buffer without uri (GLB)".into())),
            Some(u) => {
                u.as_str().ok_or_else(|| GltfError::Invalid("/buffers/0/uri".into(), "not a string"))?
            }
        };
        check_uri(buffer_uri)?;

        let mut views = Vec::new();
        for (i, v) in arr(root, "bufferViews", "")?.iter().enumerate() {
            let loc = at("/bufferViews", i);
            let o = obj(v, &loc)?;
            // The one buffer (index 0) is the only valid target.
            index(req_u64(o, "buffer", &loc)?, buffers.len(), format!("{loc}/buffer"))?;
            let byte_offset = opt_u64(o, "byteOffset", &loc)?.unwrap_or(0);
            let byte_length = req_u64(o, "byteLength", &loc)?;
            let byte_stride = opt_u64(o, "byteStride", &loc)?;
            let end =
                byte_offset.checked_add(byte_length).ok_or_else(|| GltfError::OutOfBounds(loc.clone()))?;
            if end > buffer_len {
                return Err(GltfError::OutOfBounds(loc));
            }
            views.push(BufferView { byte_offset, byte_length, byte_stride });
        }

        let mut accessors = Vec::new();
        for (i, v) in arr(root, "accessors", "")?.iter().enumerate() {
            let loc = at("/accessors", i);
            let o = obj(v, &loc)?;
            let buffer_view = opt_u64(o, "bufferView", &loc)?
                .map(|b| index(b, views.len(), format!("{loc}/bufferView")))
                .transpose()?;
            let normalized = match o.get("normalized") {
                None => false,
                Some(b) => b
                    .as_bool()
                    .ok_or_else(|| GltfError::Invalid(format!("{loc}/normalized"), "not a boolean"))?,
            };
            let kind = o
                .get("type")
                .ok_or_else(|| GltfError::Missing(loc.clone(), "type"))?
                .as_str()
                .ok_or_else(|| GltfError::Invalid(format!("{loc}/type"), "not a string"))?
                .to_string();
            accessors.push(Accessor {
                buffer_view,
                byte_offset: opt_u64(o, "byteOffset", &loc)?.unwrap_or(0),
                component_type: req_u64(o, "componentType", &loc)?,
                normalized,
                count: req_u64(o, "count", &loc)?,
                kind,
                sparse: o.contains_key("sparse"),
            });
        }

        let mut material_names = Vec::new();
        for (i, m) in arr(root, "materials", "")?.iter().enumerate() {
            let o = obj(m, &at("/materials", i))?;
            material_names.push(o.get("name").and_then(Value::as_str).map(str::to_string));
        }

        let mut meshes = Vec::new();
        for (i, m) in arr(root, "meshes", "")?.iter().enumerate() {
            let loc = at("/meshes", i);
            let o = obj(m, &loc)?;
            if !o.contains_key("primitives") {
                return Err(GltfError::Missing(loc, "primitives"));
            }
            let mut prims = Vec::new();
            for (j, p) in arr(o, "primitives", &loc)?.iter().enumerate() {
                let ploc = at(&format!("{loc}/primitives"), j);
                let po = obj(p, &ploc)?;
                let attrs = obj(
                    po.get("attributes").ok_or_else(|| GltfError::Missing(ploc.clone(), "attributes"))?,
                    &format!("{ploc}/attributes"),
                )?;
                let pos = attrs
                    .get("POSITION")
                    .ok_or_else(|| GltfError::Missing(format!("{ploc}/attributes"), "POSITION"))?
                    .as_u64()
                    .ok_or_else(|| {
                        GltfError::Invalid(format!("{ploc}/attributes/POSITION"), "not an index")
                    })?;
                let position = index(pos, accessors.len(), format!("{ploc}/attributes/POSITION"))?;
                let indices = opt_u64(po, "indices", &ploc)?
                    .map(|x| index(x, accessors.len(), format!("{ploc}/indices")))
                    .transpose()?;
                let material = opt_u64(po, "material", &ploc)?
                    .map(|x| index(x, material_names.len(), format!("{ploc}/material")))
                    .transpose()?;
                let mode = opt_u64(po, "mode", &ploc)?.unwrap_or(TRIANGLES);
                prims.push(Primitive { position, indices, material, mode });
            }
            meshes.push(prims);
        }

        let node_values = arr(root, "nodes", "")?;
        let mut nodes = Vec::new();
        for (i, n) in node_values.iter().enumerate() {
            let loc = at("/nodes", i);
            let o = obj(n, &loc)?;
            let mesh = opt_u64(o, "mesh", &loc)?
                .map(|m| index(m, meshes.len(), format!("{loc}/mesh")))
                .transpose()?;
            let mut children = Vec::new();
            for (j, c) in arr(o, "children", &loc)?.iter().enumerate() {
                let cl = format!("{loc}/children/{j}");
                let c = c.as_u64().ok_or_else(|| GltfError::Invalid(cl.clone(), "not an index"))?;
                children.push(index(c, node_values.len(), cl)?);
            }
            let matrix = numbers::<16>(o, "matrix", &loc)?;
            let t = numbers::<3>(o, "translation", &loc)?;
            let r = numbers::<4>(o, "rotation", &loc)?;
            let s = numbers::<3>(o, "scale", &loc)?;
            let local = match matrix {
                Some(m) => {
                    if t.is_some() || r.is_some() || s.is_some() {
                        return Err(GltfError::Invalid(loc, "both matrix and translation/rotation/scale"));
                    }
                    if [m[3], m[7], m[11], m[15]] != [0.0, 0.0, 0.0, 1.0] {
                        return Err(GltfError::Unsupported(format!("{loc}: non-affine matrix")));
                    }
                    let mut c = [[0.0; 4]; 4];
                    for (k, v) in m.iter().enumerate() {
                        c[k / 4][k % 4] = *v;
                    }
                    c
                }
                None => trs(t.unwrap_or([0.0; 3]), r.unwrap_or([0.0, 0.0, 0.0, 1.0]), s.unwrap_or([1.0; 3])),
            };
            nodes.push(Node { mesh, children, local });
        }

        let scenes = arr(root, "scenes", "")?;
        let scene = match opt_u64(root, "scene", "")? {
            Some(s) => index(s, scenes.len(), "/scene".into())?,
            None if scenes.is_empty() => return Err(GltfError::Missing(String::new(), "scenes")),
            None => 0,
        };
        let sloc = at("/scenes", scene);
        let so = obj(&scenes[scene], &sloc)?;
        let mut scene_roots = Vec::new();
        for (j, r) in arr(so, "nodes", &sloc)?.iter().enumerate() {
            let l = format!("{sloc}/nodes/{j}");
            let r = r.as_u64().ok_or_else(|| GltfError::Invalid(l.clone(), "not an index"))?;
            scene_roots.push(index(r, nodes.len(), l)?);
        }
        Ok(Document {
            accessors,
            views,
            buffer_uri: buffer_uri.to_string(),
            buffer_len,
            meshes,
            nodes,
            scene_roots,
            material_names,
        })
    }

    /// The buffer's URI (checked by [`check_uri`]).
    pub fn buffer_uri(&self) -> &str {
        &self.buffer_uri
    }

    /// The buffer's declared `byteLength`.
    pub fn buffer_byte_length(&self) -> u64 {
        self.buffer_len
    }

    /// The `name` of every material (`None` where absent), by material index.
    pub fn material_names(&self) -> &[Option<String>] {
        &self.material_names
    }

    /// The bytes accessor `a` covers: (start offset in the buffer, element stride, element size)
    /// after every bounds check.
    fn span(&self, a: usize, elem: u64, allow_stride: bool, loc: &str) -> R<(usize, usize)> {
        let acc = &self.accessors[a];
        let Some(bv) = acc.buffer_view else {
            return Err(GltfError::Unsupported(format!("{loc}: accessor without bufferView")));
        };
        let view = &self.views[bv];
        let stride = match view.byte_stride {
            None => elem,
            Some(s) if allow_stride => {
                if !(4..=252).contains(&s) || s % 4 != 0 || s < elem {
                    return Err(GltfError::Invalid(
                        format!("/bufferViews/{bv}/byteStride"),
                        "invalid byteStride",
                    ));
                }
                s
            }
            Some(_) => {
                return Err(GltfError::Invalid(
                    format!("/bufferViews/{bv}/byteStride"),
                    "index data must be tightly packed",
                ));
            }
        };
        let comp = match acc.component_type {
            FLOAT | UNSIGNED_INT => 4,
            UNSIGNED_SHORT => 2,
            _ => 1,
        };
        // Both offsets aligned: their sum (the start in the buffer) is aligned too.
        if !acc.byte_offset.is_multiple_of(comp) || !view.byte_offset.is_multiple_of(comp) {
            return Err(GltfError::Invalid(loc.to_string(), "misaligned byteOffset"));
        }
        let oob = || GltfError::OutOfBounds(loc.to_string());
        let need = if acc.count == 0 {
            0
        } else {
            (acc.count - 1).checked_mul(stride).and_then(|x| x.checked_add(elem)).ok_or_else(oob)?
        };
        let end = acc.byte_offset.checked_add(need).ok_or_else(oob)?;
        if end > view.byte_length {
            return Err(oob());
        }
        let start = view.byte_offset.checked_add(acc.byte_offset).ok_or_else(oob)?;
        Ok((usize::try_from(start).map_err(|_| oob())?, stride as usize))
    }

    fn positions(&self, a: usize, bin: &[u8], loc: &str) -> R<Vec<[f64; 3]>> {
        let acc = &self.accessors[a];
        if acc.component_type != FLOAT || acc.kind != "VEC3" || acc.normalized {
            return Err(GltfError::Unsupported(format!("{loc}: POSITION must be FLOAT VEC3")));
        }
        if acc.sparse {
            return Err(GltfError::Unsupported(format!("{loc}: sparse accessor")));
        }
        let (start, stride) = self.span(a, 12, true, loc)?;
        let mut out = Vec::with_capacity(acc.count as usize);
        for i in 0..acc.count as usize {
            let o = start + i * stride;
            let f = |k: usize| {
                f32::from_le_bytes([
                    bin[o + 4 * k],
                    bin[o + 4 * k + 1],
                    bin[o + 4 * k + 2],
                    bin[o + 4 * k + 3],
                ])
            };
            let p = [f(0) as f64, f(1) as f64, f(2) as f64];
            if !p.iter().all(|x| x.is_finite()) {
                return Err(GltfError::NonFinite(format!("{loc} element {i}")));
            }
            out.push(p);
        }
        Ok(out)
    }

    fn indices(&self, a: usize, bin: &[u8], loc: &str) -> R<Vec<u32>> {
        let acc = &self.accessors[a];
        if acc.kind != "SCALAR" || acc.normalized {
            return Err(GltfError::Invalid(loc.to_string(), "indices must be SCALAR, not normalized"));
        }
        if acc.sparse {
            return Err(GltfError::Unsupported(format!("{loc}: sparse accessor")));
        }
        let size = match acc.component_type {
            UNSIGNED_BYTE => 1,
            UNSIGNED_SHORT => 2,
            UNSIGNED_INT => 4,
            _ => {
                return Err(GltfError::Invalid(
                    loc.to_string(),
                    "index componentType must be 5121, 5123 or 5125",
                ));
            }
        };
        let (start, _) = self.span(a, size, false, loc)?;
        let n = acc.count as usize;
        Ok(match size {
            1 => bin[start..start + n].iter().map(|&b| b as u32).collect(),
            2 => bin[start..start + 2 * n]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]) as u32)
                .collect(),
            _ => bin[start..start + 4 * n]
                .chunks_exact(4)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect(),
        })
    }

    /// The default scene's triangles in world space, read from `bin` (the buffer's bytes).
    pub fn triangles(&self, bin: &[u8]) -> R<TriangleMesh> {
        if (bin.len() as u64) < self.buffer_len {
            return Err(GltfError::BufferTooShort { expected: self.buffer_len, got: bin.len() as u64 });
        }
        let bin = &bin[..self.buffer_len as usize];
        let mut out = TriangleMesh::default();
        let mut seen = vec![false; self.nodes.len()];
        // Depth-first, a node before its children, children in order: push in reverse.
        let mut stack: Vec<(usize, Mat4)> = self.scene_roots.iter().rev().map(|&r| (r, IDENTITY)).collect();
        while let Some((n, parent)) = stack.pop() {
            if std::mem::replace(&mut seen[n], true) {
                return Err(GltfError::NodeGraph(n));
            }
            let node = &self.nodes[n];
            let world = mat_mul(&parent, &node.local);
            if let Some(m) = node.mesh {
                for (j, p) in self.meshes[m].iter().enumerate() {
                    let loc = format!("/meshes/{m}/primitives/{j}");
                    if p.mode != TRIANGLES {
                        return Err(GltfError::Unsupported(format!(
                            "{loc}: mode {} (only 4, triangles)",
                            p.mode
                        )));
                    }
                    let pos = self.positions(p.position, bin, &format!("/accessors/{}", p.position))?;
                    let count = pos.len() as u64;
                    let base = out.positions.len() as u64;
                    if base + count > u32::MAX as u64 {
                        return Err(GltfError::Unsupported("more than 2^32 - 1 vertices".into()));
                    }
                    let idx: Vec<u32> = match p.indices {
                        Some(ia) => {
                            let iloc = format!("/accessors/{ia}");
                            let idx = self.indices(ia, bin, &iloc)?;
                            if let Some(&bad) = idx.iter().find(|&&i| i as u64 >= count) {
                                return Err(GltfError::VertexIndex { at: iloc, index: bad as u64, count });
                            }
                            idx
                        }
                        None => (0..count as u32).collect(),
                    };
                    if !idx.len().is_multiple_of(3) {
                        return Err(GltfError::Invalid(loc, "index count is not a multiple of 3"));
                    }
                    for q in &pos {
                        let w = transform_point(&world, *q);
                        if !w.iter().all(|x| x.is_finite()) {
                            return Err(GltfError::NonFinite(format!("/nodes/{n} transformed position")));
                        }
                        out.positions.push(w);
                    }
                    let material = p.material.map(|x| x as u32);
                    for t in idx.chunks_exact(3) {
                        let v = [t[0], t[1], t[2]].map(|i| (base + i as u64) as u32);
                        out.triangles.push(Triangle { v, material });
                    }
                }
            }
            for &c in node.children.iter().rev() {
                stack.push((c, world));
            }
        }
        Ok(out)
    }

    /// Reads `gltf_path` and its buffer (resolved against the file's directory).
    pub fn load(gltf_path: &Path) -> R<(Document, Vec<u8>)> {
        let io = |p: &Path, e: std::io::Error| GltfError::Io(p.display().to_string(), e.to_string());
        let text = std::fs::read(gltf_path).map_err(|e| io(gltf_path, e))?;
        let text = String::from_utf8(text).map_err(|_| GltfError::Json("not UTF-8".into()))?;
        let doc = Document::parse(&text)?;
        let dir = gltf_path.parent().unwrap_or(Path::new("."));
        let bin_path = dir.join(doc.buffer_uri());
        let bin = std::fs::read(&bin_path).map_err(|e| io(&bin_path, e))?;
        Ok((doc, bin))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn data(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/gltf").join(name)
    }

    fn text(name: &str) -> String {
        std::fs::read_to_string(data(name)).unwrap()
    }

    fn bin(name: &str) -> Vec<u8> {
        std::fs::read(data(name)).unwrap()
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-12)
    }

    #[test]
    fn triangle_with_translation_and_no_indices() {
        let (doc, b) = Document::load(&data("triangle.gltf")).unwrap();
        assert_eq!(doc.buffer_uri(), "triangle.bin");
        assert_eq!(doc.material_names(), &[Some("stone".to_string())]);
        let m = doc.triangles(&b).unwrap();
        assert_eq!(m.positions, vec![[1.0, 2.0, 3.0], [2.0, 2.0, 3.0], [1.0, 3.5, 3.0]]);
        assert_eq!(m.triangles, vec![Triangle { v: [0, 1, 2], material: Some(0) }]);
    }

    /// `cube.gltf`: a unit cube [0, 1]³ (interleaved POSITION + NORMAL, byteStride 24), sides
    /// with u16 indices and material 0, top and bottom with u32 indices and material 1; node 0
    /// (matrix: scale 2, translation (10, 0, 0)) has child node 1 (TRS: translation (0, 1, 0),
    /// 90° about +Y) with the mesh; node 2 (a second root, no transform) has it again.
    #[test]
    fn cube_hierarchy_interleaved_strides_and_index_widths() {
        let (doc, b) = Document::load(&data("cube.gltf")).unwrap();
        let m = doc.triangles(&b).unwrap();
        assert_eq!(m.triangles.len(), 24);
        // Each (node, primitive) reads its POSITION accessor: 2 instances × 2 primitives × 8.
        assert_eq!(m.positions.len(), 32);
        // Instance 1: p' = (10, 0, 0) + 2 · ((0, 1, 0) + R_y(90°) p), R_y(90°) (x, y, z) = (z, y, −x).
        let inst1 = |p: [f64; 3]| [10.0 + 2.0 * p[2], 2.0 * (1.0 + p[1]), -2.0 * p[0]];
        let corners: Vec<[f64; 3]> =
            (0..8).map(|i| [(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64]).collect();
        for (i, c) in corners.iter().enumerate() {
            for prim in 0..2 {
                let p = m.positions[8 * prim + i];
                assert!(close(p, inst1(*c)), "{i}: {p:?} vs {:?}", inst1(*c));
                assert!(close(m.positions[16 + 8 * prim + i], *c), "instance 2, vertex {i}");
            }
        }
        let mats: Vec<Option<u32>> = m.triangles.iter().map(|t| t.material).collect();
        assert_eq!(&mats[..8], &[Some(0); 8]);
        assert_eq!(&mats[8..12], &[Some(1); 4]);
        assert_eq!(&mats[12..20], &[Some(0); 8]);
        assert!(m.triangles[..8].iter().all(|t| t.v.iter().all(|&v| v < 8)));
        assert!(m.triangles[8..12].iter().all(|t| t.v.iter().all(|&v| (8..16).contains(&v))));
        assert!(m.triangles[12..].iter().all(|t| t.v.iter().all(|&v| v >= 16)));
        // Every edge of the closed cube is shared by exactly two triangles (per instance).
        let mut edges = std::collections::BTreeMap::new();
        for t in &m.triangles[..12] {
            for k in 0..3 {
                // Vertices of both primitives' copies by corner index.
                let (a, b) = (t.v[k] % 8, t.v[(k + 1) % 3] % 8);
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        assert!(edges.values().all(|&n| n == 2), "{edges:?}");
    }

    #[test]
    fn u8_indices_and_scale() {
        let (doc, b) = Document::load(&data("quad_u8.gltf")).unwrap();
        let m = doc.triangles(&b).unwrap();
        assert_eq!(m.positions, vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 4.0, 0.0], [0.0, 4.0, 0.0]]);
        assert_eq!(
            m.triangles,
            vec![Triangle { v: [0, 1, 2], material: None }, Triangle { v: [0, 2, 3], material: None }]
        );
    }

    #[test]
    fn mat_mul_and_trs_compose() {
        let t = trs([1.0, 2.0, 3.0], [0.0, 0.0, 0.0, 1.0], [2.0, 3.0, 4.0]);
        assert_eq!(transform_point(&t, [1.0, 1.0, 1.0]), [3.0, 5.0, 7.0]);
        // 90° about +Z: (1, 0, 0) -> (0, 1, 0).
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let r = trs([0.0; 3], [0.0, 0.0, h, h], [1.0; 3]);
        assert!(close(transform_point(&r, [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
        // (T · R) applied = T applied after R.
        let tr = mat_mul(&trs([5.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]), &r);
        assert!(close(transform_point(&tr, [1.0, 0.0, 0.0]), [5.0, 1.0, 0.0]));
        assert_eq!(mat_mul(&IDENTITY, &t), t);
    }

    fn err_of(json: &str, b: &[u8]) -> GltfError {
        match Document::parse(json) {
            Err(e) => e,
            Ok(d) => d.triangles(b).expect_err("expected an error"),
        }
    }

    /// Every rejection rule on mutations of the hand-made files.
    #[test]
    fn rejections_are_typed() {
        let cube = text("cube.gltf");
        let cb = bin("cube.bin");
        let tri = text("triangle.gltf");
        let tb = bin("triangle.bin");
        let sub = |s: &str, a: &str, b: &str| {
            assert!(s.contains(a), "pattern {a:?} not in file");
            s.replacen(a, b, 1)
        };
        // Modes other than triangles.
        let e = err_of(&sub(&tri, "\"material\": 0", "\"material\": 0, \"mode\": 1"), &tb);
        assert!(matches!(e, GltfError::Unsupported(ref m) if m.contains("mode 1")), "{e:?}");
        // URIs.
        for uri in [
            "data:application/octet-stream;base64,AAAA",
            "../triangle.bin",
            "/tmp/triangle.bin",
            "C:/triangle.bin",
            "a\\\\triangle.bin",
            "http://example.com/x.bin",
            "a/../triangle.bin",
            "a%2e.bin",
            "",
        ] {
            let e = err_of(&sub(&tri, "\"uri\": \"triangle.bin\"", &format!("\"uri\": \"{uri}\"")), &tb);
            assert!(matches!(e, GltfError::BadUri(_)), "{uri}: {e:?}");
        }
        assert!(check_uri("sub/dir/file.bin").is_ok() && check_uri("./file.bin").is_ok());
        // Version, JSON, required extensions.
        assert!(matches!(err_of(&sub(&tri, "\"2.0\"", "\"1.0\""), &tb), GltfError::Version(_)));
        assert!(matches!(err_of("{", &tb), GltfError::Json(_)));
        assert!(matches!(err_of("[]", &tb), GltfError::Invalid(..)));
        let e = err_of(&sub(&tri, "\"asset\"", "\"extensionsRequired\": [\"KHR_x\"], \"asset\""), &tb);
        assert!(matches!(e, GltfError::Unsupported(_)), "{e:?}");
        // Out of range references.
        let e = err_of(&sub(&tri, "\"mesh\": 0", "\"mesh\": 7"), &tb);
        assert_eq!(e, GltfError::BadReference("/nodes/0/mesh".into()));
        let e = err_of(&sub(&tri, "\"material\": 0", "\"material\": 1"), &tb);
        assert!(matches!(e, GltfError::BadReference(_)), "{e:?}");
        // POSITION of the wrong type; sparse; missing.
        let e = err_of(&sub(&tri, "\"componentType\": 5126", "\"componentType\": 5123"), &tb);
        assert!(matches!(e, GltfError::Unsupported(_)), "{e:?}");
        let e = err_of(&sub(&tri, "\"type\": \"VEC3\"", "\"type\": \"VEC2\""), &tb);
        assert!(matches!(e, GltfError::Unsupported(_)), "{e:?}");
        let e = err_of(&sub(&tri, "\"count\": 3", "\"count\": 3, \"sparse\": {}"), &tb);
        assert!(matches!(e, GltfError::Unsupported(_)), "{e:?}");
        let e = err_of(&sub(&tri, "\"POSITION\": 0", "\"NORMAL\": 0"), &tb);
        assert!(matches!(e, GltfError::Missing(_, "POSITION")), "{e:?}");
        // Reading past the view, the view past the buffer, the buffer too short.
        let e = err_of(&sub(&tri, "\"count\": 3", "\"count\": 4"), &tb);
        assert!(matches!(e, GltfError::OutOfBounds(_)), "{e:?}");
        let e = err_of(&sub(&tri, "\"byteLength\": 36, \"buffer\"", "\"byteLength\": 40, \"buffer\""), &tb);
        assert!(matches!(e, GltfError::OutOfBounds(_)), "{e:?}");
        assert_eq!(err_of(&tri, &tb[..35]), GltfError::BufferTooShort { expected: 36, got: 35 });
        let e = err_of(&sub(&tri, "\"count\": 3", "\"count\": 18446744073709551615"), &tb);
        assert!(matches!(e, GltfError::OutOfBounds(_)), "{e:?}");
        let e = err_of(&sub(&tri, "\"count\": 3", "\"byteOffset\": 18446744073709551612, \"count\": 3"), &tb);
        assert!(matches!(e, GltfError::OutOfBounds(_)), "{e:?}");
        // Misaligned offsets (accessor, then view).
        let e = err_of(&sub(&tri, "\"count\": 3", "\"byteOffset\": 2, \"count\": 3"), &tb);
        assert_eq!(e, GltfError::Invalid("/accessors/0".into(), "misaligned byteOffset"));
        let e = err_of(
            &sub(&tri, "\"byteLength\": 36, \"buffer\"", "\"byteLength\": 34, \"byteOffset\": 2, \"buffer\""),
            &tb,
        );
        assert!(matches!(e, GltfError::Invalid(_, "misaligned byteOffset")), "{e:?}");
        // Strides.
        let e = err_of(&sub(&cube, "\"byteStride\": 24", "\"byteStride\": 8"), &cb);
        assert!(matches!(e, GltfError::Invalid(..)), "{e:?}");
        let e = err_of(&sub(&cube, "\"byteStride\": 24", "\"byteStride\": 26"), &cb);
        assert!(matches!(e, GltfError::Invalid(..)), "{e:?}");
        // Index problems: count not a multiple of 3, an index past the vertices, bad type.
        let e = err_of(
            &sub(&cube, "\"count\": 24, \"type\": \"SCALAR\"", "\"count\": 23, \"type\": \"SCALAR\""),
            &cb,
        );
        assert!(matches!(e, GltfError::Invalid(_, "index count is not a multiple of 3")), "{e:?}");
        let mut bad = cb.clone();
        let off = 8 * 24; // the u16 index view starts after the 8 interleaved vertices
        bad[off] = 9;
        assert!(matches!(err_of(&cube, &bad), GltfError::VertexIndex { index: 9, count: 8, .. }));
        let e = err_of(&sub(&cube, "\"componentType\": 5123", "\"componentType\": 5126"), &cb);
        assert!(matches!(e, GltfError::Invalid(..)), "{e:?}");
        // Node graph: a cycle and a node with two parents.
        let e = err_of(&sub(&cube, "\"children\": [1]", "\"children\": [1, 0]"), &cb);
        assert!(matches!(e, GltfError::NodeGraph(_)), "{e:?}");
        let e = err_of(&sub(&cube, "\"children\": [1]", "\"children\": [1, 2]"), &cb);
        assert_eq!(e, GltfError::NodeGraph(2));
        // Matrix with TRS, non-affine matrix, non-finite position.
        let e = err_of(&sub(&cube, "\"matrix\"", "\"scale\": [1, 1, 1], \"matrix\""), &cb);
        assert!(matches!(e, GltfError::Invalid(..)), "{e:?}");
        let e = err_of(&sub(&cube, "10, 0, 0, 1]", "10, 0, 0, 2]"), &cb);
        assert!(matches!(e, GltfError::Unsupported(_)), "{e:?}");
        let mut nan = tb.clone();
        nan[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(matches!(err_of(&tri, &nan), GltfError::NonFinite(_)));
        // Two buffers, a GLB-style buffer.
        let e = err_of(
            &sub(&tri, "\"buffers\": [", "\"buffers\": [{\"byteLength\": 1, \"uri\": \"x.bin\"}, "),
            &tb,
        );
        assert!(matches!(e, GltfError::Unsupported(_)), "{e:?}");
        let e = err_of(&sub(&tri, "\"uri\": \"triangle.bin\", ", ""), &tb);
        assert!(matches!(e, GltfError::Unsupported(_)), "{e:?}");
        // Missing files are an Io error.
        let missing = data("does-not-exist.gltf");
        assert!(matches!(Document::load(&missing), Err(GltfError::Io(..))));
    }

    /// Byte-level mutations of both files never panic (they parse, or fail with an error).
    #[test]
    fn mutations_never_panic() {
        let mut rng = vx_core::Rng::new(0x61_7466, 0, 0);
        for name in ["cube", "triangle", "quad_u8"] {
            let t = text(&format!("{name}.gltf"));
            let b = bin(&format!("{name}.bin"));
            for _ in 0..400 {
                let mut tt = t.clone().into_bytes();
                let mut bb = b.clone();
                for _ in 0..1 + rng.next_u64() % 3 {
                    let i = (rng.next_u64() % tt.len() as u64) as usize;
                    tt[i] = b"0123456789-.,:[]{}\"e "[(rng.next_u64() % 21) as usize];
                    let j = (rng.next_u64() % bb.len() as u64) as usize;
                    bb[j] = rng.next_u64() as u8;
                }
                if let Ok(s) = String::from_utf8(tt)
                    && let Ok(d) = Document::parse(&s)
                {
                    let _ = d.triangles(&bb);
                    let _ = d.triangles(&bb[..bb.len() / 2]);
                }
            }
        }
    }
}
