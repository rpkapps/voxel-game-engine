//! Loop subdivision as pbrt-v4 performs it for `Shape "loopsubdiv"` (`crate::pbrt`).
//!
//! A port of pbrt-v4's `LoopSubdivide` (`src/pbrt/shapes.cpp` and its `SDVertex`/`SDFace`
//! structures, the algorithm of Physically Based Rendering, 3rd edition, online supplement
//! "Subdivision surfaces"), with indices instead of pointers and f64 instead of pbrt's `Float`
//! (f32). The port keeps pbrt's order of everything that affects rounding: the one-ring order
//! (start face, then `nextFace`), the start face of every vertex (the last face that lists an
//! original vertex; child `vnum` of the parent's start face for an even vertex; child 3 of the
//! first face that meets an edge for an odd vertex), the order of the weighted sums, the vertex
//! order (even children, then odd vertices in creation order) and the face order (four children
//! per face, in face order).
//!
//! Rules (Loop 1987, as in pbrt):
//! * even vertex, interior: `(1 - n beta) v + beta * sum(one ring)`, `beta = 1/16` if regular
//!   (valence 6), else `3/16` for valence 3 and `3 / (8 n)` otherwise;
//! * even vertex, boundary: `(1 - 2/8) v + 1/8 (first + last of the one ring)`;
//! * odd vertex: `3/8 (a + b) + 1/8 (c + d)` (`c`, `d` opposite the edge), boundary edge
//!   `1/2 (a + b)`;
//! * after the last level every vertex moves to the limit surface: boundary
//!   `(1 - 2/5) v + 1/5 (first + last)`, interior weight `gamma = 1 / (n + 3 / (8 beta(n)))`.
//!
//! Where pbrt keys edges by pointer order this port keys them by (smaller, larger) vertex index;
//! that order only decides which endpoint is `a` in `3/8 a + 3/8 b`, a two-term sum that rounds
//! the same either way, so results do not depend on it. Normals (pbrt computes limit tangents
//! for shading) are not computed.
//!
//! Inputs pbrt would crash on or loop on are refused with a typed [`SubdivError`]: index count not
//! a multiple of 3, indices out of range, a face that repeats a vertex, a vertex no face uses, an
//! edge used by more than two faces or twice in the same direction; every fan walk is also
//! bounded.

use std::collections::BTreeMap;

/// Why a control mesh was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubdivError {
    /// No faces, or an index count that is not a positive multiple of 3.
    IndexCount(usize),
    /// An index outside `0 .. vertices`.
    IndexRange {
        /// Position in the index list.
        at: usize,
        /// The index.
        index: i64,
        /// Vertex count.
        vertices: usize,
    },
    /// A face that lists a vertex twice (face index).
    DegenerateFace(usize),
    /// A vertex no face uses (vertex index).
    UnusedVertex(usize),
    /// An edge (vertex indices) used by more than two faces, or twice in the same direction.
    NonManifoldEdge(u32, u32),
    /// The mesh after this many levels would exceed the face limit.
    TooLarge {
        /// Requested levels.
        levels: u32,
        /// Control faces.
        faces: usize,
    },
    /// A fan walk did not end (internal guard; should not happen after the checks above).
    Walk(usize),
}

impl core::fmt::Display for SubdivError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SubdivError::IndexCount(n) => {
                write!(f, "loopsubdiv: {n} indices (need a positive multiple of 3)")
            }
            SubdivError::IndexRange { at, index, vertices } => {
                write!(f, "loopsubdiv: index {index} at {at} outside 0..{vertices}")
            }
            SubdivError::DegenerateFace(i) => write!(f, "loopsubdiv: face {i} repeats a vertex"),
            SubdivError::UnusedVertex(i) => write!(f, "loopsubdiv: vertex {i} is used by no face"),
            SubdivError::NonManifoldEdge(a, b) => write!(f, "loopsubdiv: edge {a}-{b} is not manifold"),
            SubdivError::TooLarge { levels, faces } => {
                write!(f, "loopsubdiv: {faces} faces at {levels} levels exceed the limit")
            }
            SubdivError::Walk(v) => write!(f, "loopsubdiv: the fan walk around vertex {v} did not end"),
        }
    }
}

impl std::error::Error for SubdivError {}

/// Largest output face count (2^24).
pub const MAX_FACES: usize = 1 << 24;

const NONE: u32 = u32::MAX;

#[inline]
fn next(i: usize) -> usize {
    (i + 1) % 3
}

#[inline]
fn prev(i: usize) -> usize {
    (i + 2) % 3
}

#[derive(Clone, Copy)]
struct Face {
    v: [u32; 3],
    /// `f[i]`: the face across edge `(v[i], v[next(i)])`, or `NONE`.
    f: [u32; 3],
}

#[derive(Clone, Copy)]
struct Vert {
    p: [f64; 3],
    start: u32,
    boundary: bool,
}

struct Mesh {
    verts: Vec<Vert>,
    faces: Vec<Face>,
}

impl Mesh {
    fn vnum(&self, face: u32, v: u32) -> usize {
        let f = &self.faces[face as usize];
        // Every caller passes a face of the vertex's fan (built from shared edges), so the
        // vertex is always there; position 2 is the remaining case.
        if f.v[0] == v {
            0
        } else if f.v[1] == v {
            1
        } else {
            debug_assert_eq!(f.v[2], v);
            2
        }
    }
    fn next_face(&self, face: u32, v: u32) -> u32 {
        self.faces[face as usize].f[self.vnum(face, v)]
    }
    fn prev_face(&self, face: u32, v: u32) -> u32 {
        self.faces[face as usize].f[prev(self.vnum(face, v))]
    }
    fn next_vert(&self, face: u32, v: u32) -> u32 {
        self.faces[face as usize].v[next(self.vnum(face, v))]
    }
    fn prev_vert(&self, face: u32, v: u32) -> u32 {
        self.faces[face as usize].v[prev(self.vnum(face, v))]
    }
    fn other_vert(&self, face: u32, a: u32, b: u32) -> u32 {
        let f = &self.faces[face as usize];
        *f.v.iter().find(|&&x| x != a && x != b).expect("a face has a third vertex")
    }

    /// pbrt's `SDVertex::valence`.
    fn valence(&self, v: u32) -> Result<usize, SubdivError> {
        let vert = &self.verts[v as usize];
        let guard = self.faces.len() + 1;
        let mut f = vert.start;
        let mut nf = 1usize;
        if !vert.boundary {
            loop {
                f = self.next_face(f, v);
                if f == vert.start {
                    return Ok(nf);
                }
                if f == NONE || nf > guard {
                    return Err(SubdivError::Walk(v as usize));
                }
                nf += 1;
            }
        }
        loop {
            f = self.next_face(f, v);
            if f == NONE {
                break;
            }
            nf += 1;
            if nf > guard {
                return Err(SubdivError::Walk(v as usize));
            }
        }
        f = vert.start;
        loop {
            f = self.prev_face(f, v);
            if f == NONE {
                break;
            }
            nf += 1;
            if nf > guard {
                return Err(SubdivError::Walk(v as usize));
            }
        }
        Ok(nf + 1)
    }

    /// pbrt's `SDVertex::oneRing` (positions of the ring, in pbrt's order).
    fn one_ring(&self, v: u32) -> Result<Vec<[f64; 3]>, SubdivError> {
        let vert = &self.verts[v as usize];
        let guard = self.faces.len() + 2;
        let mut ring = Vec::new();
        if !vert.boundary {
            let mut face = vert.start;
            loop {
                ring.push(self.verts[self.next_vert(face, v) as usize].p);
                face = self.next_face(face, v);
                if face == vert.start {
                    return Ok(ring);
                }
                if face == NONE || ring.len() > guard {
                    return Err(SubdivError::Walk(v as usize));
                }
            }
        }
        let mut face = vert.start;
        let mut steps = 0usize;
        loop {
            let f2 = self.next_face(face, v);
            if f2 == NONE {
                break;
            }
            face = f2;
            steps += 1;
            if steps > guard {
                return Err(SubdivError::Walk(v as usize));
            }
        }
        ring.push(self.verts[self.next_vert(face, v) as usize].p);
        loop {
            ring.push(self.verts[self.prev_vert(face, v) as usize].p);
            face = self.prev_face(face, v);
            if face == NONE {
                return Ok(ring);
            }
            if ring.len() > guard {
                return Err(SubdivError::Walk(v as usize));
            }
        }
    }

    /// pbrt's `weightOneRing`.
    fn weight_one_ring(&self, v: u32, beta: f64) -> Result<[f64; 3], SubdivError> {
        let ring = self.one_ring(v)?;
        let n = ring.len() as f64;
        let s = 1.0 - n * beta;
        let p0 = self.verts[v as usize].p;
        let mut p = [s * p0[0], s * p0[1], s * p0[2]];
        for r in &ring {
            for k in 0..3 {
                p[k] += beta * r[k];
            }
        }
        Ok(p)
    }

    /// pbrt's `weightBoundary`.
    fn weight_boundary(&self, v: u32, beta: f64) -> Result<[f64; 3], SubdivError> {
        let ring = self.one_ring(v)?;
        let s = 1.0 - 2.0 * beta;
        let p0 = self.verts[v as usize].p;
        let (a, b) = (ring[0], ring[ring.len() - 1]);
        let mut p = [s * p0[0], s * p0[1], s * p0[2]];
        for k in 0..3 {
            p[k] += beta * a[k];
        }
        for k in 0..3 {
            p[k] += beta * b[k];
        }
        Ok(p)
    }
}

/// pbrt's `beta(valence)`.
fn beta(valence: usize) -> f64 {
    if valence == 3 { 3.0 / 16.0 } else { 3.0 / (8.0 * valence as f64) }
}

/// pbrt's `loopGamma(valence)`.
fn gamma(valence: usize) -> f64 {
    1.0 / (valence as f64 + 3.0 / (8.0 * beta(valence)))
}

/// The subdivided mesh: limit-surface positions and triangles (indices into `positions`).
#[derive(Clone, Debug, PartialEq)]
pub struct SubdivMesh {
    /// Vertex positions on the limit surface.
    pub positions: Vec<[f64; 3]>,
    /// Triangles.
    pub triangles: Vec<[u32; 3]>,
}

/// Subdivides the control mesh `levels` times and pushes it to the limit surface (module
/// documentation). `indices` are pbrt's `"integer indices"` (any integer; checked here).
pub fn loop_subdivide(
    levels: u32,
    indices: &[i64],
    positions: &[[f64; 3]],
) -> Result<SubdivMesh, SubdivError> {
    if indices.is_empty() || !indices.len().is_multiple_of(3) {
        return Err(SubdivError::IndexCount(indices.len()));
    }
    let nv = positions.len();
    for (at, &index) in indices.iter().enumerate() {
        if index < 0 || index as u64 >= nv as u64 || index >= NONE as i64 {
            return Err(SubdivError::IndexRange { at, index, vertices: nv });
        }
    }
    let nf = indices.len() / 3;
    if levels > 13 || nf.checked_mul(1usize << (2 * levels)).is_none_or(|n| n > MAX_FACES) {
        return Err(SubdivError::TooLarge { levels, faces: nf });
    }
    let mut verts: Vec<Vert> = positions.iter().map(|&p| Vert { p, start: NONE, boundary: false }).collect();
    let mut faces: Vec<Face> = Vec::with_capacity(nf);
    for i in 0..nf {
        let v = [indices[3 * i] as u32, indices[3 * i + 1] as u32, indices[3 * i + 2] as u32];
        if v[0] == v[1] || v[1] == v[2] || v[0] == v[2] {
            return Err(SubdivError::DegenerateFace(i));
        }
        for &x in &v {
            verts[x as usize].start = i as u32;
        }
        faces.push(Face { v, f: [NONE; 3] });
    }
    if let Some(i) = verts.iter().position(|v| v.start == NONE) {
        return Err(SubdivError::UnusedVertex(i));
    }
    // Neighbour pointers (pbrt pairs the second face that meets an edge with the first).
    let mut directed: BTreeMap<(u32, u32), ()> = BTreeMap::new();
    let mut open: BTreeMap<(u32, u32), (u32, usize)> = BTreeMap::new();
    let mut closed: BTreeMap<(u32, u32), ()> = BTreeMap::new();
    for i in 0..nf {
        for e in 0..3 {
            let (a, b) = (faces[i].v[e], faces[i].v[next(e)]);
            let key = (a.min(b), a.max(b));
            if directed.insert((a, b), ()).is_some() || closed.contains_key(&key) {
                return Err(SubdivError::NonManifoldEdge(key.0, key.1));
            }
            match open.remove(&key) {
                None => {
                    open.insert(key, (i as u32, e));
                }
                Some((f0, e0)) => {
                    faces[f0 as usize].f[e0] = i as u32;
                    faces[i].f[e] = f0;
                    closed.insert(key, ());
                }
            }
        }
    }
    let mut mesh = Mesh { verts, faces };
    // Boundary flags (pbrt: walk nextFace from the start face until it returns or ends).
    for v in 0..nv as u32 {
        let start = mesh.verts[v as usize].start;
        let mut f = start;
        let mut steps = 0usize;
        loop {
            f = mesh.next_face(f, v);
            if f == NONE || f == start {
                break;
            }
            steps += 1;
            if steps > nf {
                return Err(SubdivError::Walk(v as usize));
            }
        }
        mesh.verts[v as usize].boundary = f == NONE;
    }
    for _ in 0..levels {
        mesh = subdivide_once(&mesh)?;
    }
    // Push to the limit surface.
    let mut limit = Vec::with_capacity(mesh.verts.len());
    for v in 0..mesh.verts.len() as u32 {
        let p = if mesh.verts[v as usize].boundary {
            mesh.weight_boundary(v, 1.0 / 5.0)?
        } else {
            let n = mesh.valence(v)?;
            mesh.weight_one_ring(v, gamma(n))?
        };
        limit.push(p);
    }
    Ok(SubdivMesh { positions: limit, triangles: mesh.faces.iter().map(|f| f.v).collect() })
}

fn subdivide_once(m: &Mesh) -> Result<Mesh, SubdivError> {
    let nv = m.verts.len();
    let nf = m.faces.len();
    let child = |f: u32, k: usize| 4 * f + k as u32;
    // Even vertices (children of the old vertices keep their index).
    let mut verts: Vec<Vert> = Vec::with_capacity(nv + 3 * nf / 2 + 1);
    for v in 0..nv as u32 {
        let old = m.verts[v as usize];
        let p = if !old.boundary {
            let n = m.valence(v)?;
            // pbrt: regular (valence 6) uses 1/16, which equals beta(6).
            let b = if n == 6 { 1.0 / 16.0 } else { beta(n) };
            m.weight_one_ring(v, b)?
        } else {
            m.weight_boundary(v, 1.0 / 8.0)?
        };
        let f = old.start;
        verts.push(Vert { p, start: child(f, m.vnum(f, v)), boundary: old.boundary });
    }
    // Odd vertices, in creation order.
    let mut edge_verts: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for fi in 0..nf as u32 {
        let face = m.faces[fi as usize];
        for k in 0..3 {
            let (a, b) = (face.v[k], face.v[next(k)]);
            let key = (a.min(b), a.max(b));
            if edge_verts.contains_key(&key) {
                continue;
            }
            let (pa, pb) = (m.verts[key.0 as usize].p, m.verts[key.1 as usize].p);
            let boundary = face.f[k] == NONE;
            let mut p = [0.0; 3];
            if boundary {
                for c in 0..3 {
                    p[c] = 0.5 * pa[c];
                    p[c] += 0.5 * pb[c];
                }
            } else {
                let pc = m.verts[m.other_vert(fi, a, b) as usize].p;
                let pd = m.verts[m.other_vert(face.f[k], a, b) as usize].p;
                for c in 0..3 {
                    p[c] = 3.0 / 8.0 * pa[c];
                    p[c] += 3.0 / 8.0 * pb[c];
                    p[c] += 1.0 / 8.0 * pc[c];
                    p[c] += 1.0 / 8.0 * pd[c];
                }
            }
            edge_verts.insert(key, verts.len() as u32);
            verts.push(Vert { p, start: child(fi, 3), boundary });
        }
    }
    // Child faces: neighbour pointers, then vertices (pbrt's two loops).
    let mut faces = vec![Face { v: [NONE; 3], f: [NONE; 3] }; 4 * nf];
    for fi in 0..nf as u32 {
        let face = m.faces[fi as usize];
        for j in 0..3 {
            faces[child(fi, 3) as usize].f[j] = child(fi, next(j));
            faces[child(fi, j) as usize].f[next(j)] = child(fi, 3);
            let f2 = face.f[j];
            faces[child(fi, j) as usize].f[j] =
                if f2 == NONE { NONE } else { child(f2, m.vnum(f2, face.v[j])) };
            let f2 = face.f[prev(j)];
            faces[child(fi, j) as usize].f[prev(j)] =
                if f2 == NONE { NONE } else { child(f2, m.vnum(f2, face.v[j])) };
        }
    }
    for fi in 0..nf as u32 {
        let face = m.faces[fi as usize];
        for j in 0..3 {
            faces[child(fi, j) as usize].v[j] = face.v[j];
            let (a, b) = (face.v[j], face.v[next(j)]);
            let vert = edge_verts[&(a.min(b), a.max(b))];
            faces[child(fi, j) as usize].v[next(j)] = vert;
            faces[child(fi, next(j)) as usize].v[j] = vert;
            faces[child(fi, 3) as usize].v[j] = vert;
        }
    }
    Ok(Mesh { verts, faces })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TETRA: [[f64; 3]; 4] = [[1.0, 1.0, 1.0], [1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0]];
    /// Outward-facing (counter-clockwise seen from outside) faces of `TETRA`.
    const TETRA_FACES: [i64; 12] = [0, 1, 2, 0, 3, 1, 0, 2, 3, 1, 3, 2];

    fn close(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() <= tol)
    }

    fn scale(s: f64, a: [f64; 3]) -> [f64; 3] {
        [s * a[0], s * a[1], s * a[2]]
    }

    fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
    }

    /// Every directed edge appears once and its reverse once: a closed, consistently oriented
    /// mesh. Every vertex is used.
    fn assert_closed(m: &SubdivMesh) {
        let mut d = BTreeMap::new();
        let mut used = vec![false; m.positions.len()];
        for t in &m.triangles {
            for k in 0..3 {
                assert!(d.insert((t[k], t[(k + 1) % 3]), ()).is_none(), "duplicate directed edge");
                used[t[k] as usize] = true;
            }
        }
        for &(a, b) in d.keys() {
            assert!(d.contains_key(&(b, a)), "open edge {a}-{b}");
        }
        assert!(used.iter().all(|&u| u));
    }

    #[test]
    fn tetrahedron_one_level_matches_the_hand_derivation() {
        // Valence 3 everywhere: beta = 3/16, the even child is v/4 (the vertices sum to 0), an
        // edge vertex is (a + b)/4. Level 1: old vertices keep valence 3 (gamma = 1/5) and move
        // to v/5; edge vertices have valence 6 (gamma = 1/12) and move to 7 (a + b) / 48.
        let m = loop_subdivide(1, &TETRA_FACES, &TETRA).unwrap();
        assert_eq!(m.positions.len(), 10);
        assert_eq!(m.triangles.len(), 16);
        assert_closed(&m);
        for (i, v) in TETRA.iter().enumerate() {
            assert!(close(m.positions[i], scale(0.2, *v), 1e-15), "{i}: {:?}", m.positions[i]);
        }
        // Edge vertices in creation order: face 0's edges (0,1), (1,2), (2,0), then face 1's
        // new edges (0,3), (3,1), then face 2's (2,3).
        let edges = [(0, 1), (1, 2), (2, 0), (0, 3), (3, 1), (2, 3)];
        for (k, &(a, b)) in edges.iter().enumerate() {
            let want = scale(7.0 / 48.0, add(TETRA[a], TETRA[b]));
            assert!(close(m.positions[4 + k], want, 1e-15), "edge {a}-{b}: {:?}", m.positions[4 + k]);
        }
        // Child faces of face 0 (0, 1, 2): corners keep their vertex, child 3 joins the edges.
        assert_eq!(&m.triangles[..4], &[[0, 4, 6], [4, 1, 5], [6, 5, 2], [4, 5, 6]]);
    }

    #[test]
    fn single_triangle_one_level_matches_the_hand_derivation() {
        // All vertices are on the boundary: even child 3/4 a + 1/8 (b + c), edge midpoints; then
        // the limit 3/5 v + 1/5 (ring ends): corners 13/20 a + 7/40 (b + c), edge vertices
        // 19/40 (a + b) + 1/20 c.
        let p = [[0.0, 0.0, 0.0], [8.0, 0.0, 0.0], [0.0, 4.0, 2.0]];
        let m = loop_subdivide(1, &[0, 1, 2], &p).unwrap();
        assert_eq!((m.positions.len(), m.triangles.len()), (6, 4));
        for (i, (a, b, c)) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)].into_iter().enumerate() {
            let want = add(scale(13.0 / 20.0, p[a]), scale(7.0 / 40.0, add(p[b], p[c])));
            assert!(close(m.positions[i], want, 1e-14), "corner {i}: {:?} {want:?}", m.positions[i]);
        }
        for (k, (a, b, c)) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)].into_iter().enumerate() {
            let want = add(scale(19.0 / 40.0, add(p[a], p[b])), scale(1.0 / 20.0, p[c]));
            assert!(close(m.positions[3 + k], want, 1e-14), "edge {k}: {:?} {want:?}", m.positions[3 + k]);
        }
    }

    #[test]
    fn zero_levels_only_moves_to_the_limit() {
        let m = loop_subdivide(0, &TETRA_FACES, &TETRA).unwrap();
        assert_eq!(m.triangles, vec![[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]]);
        // gamma(3) = 1/5: (1 - 3/5) v + 1/5 (-v) = v/5.
        for (i, v) in TETRA.iter().enumerate() {
            assert!(close(m.positions[i], scale(0.2, *v), 1e-15));
        }
    }

    /// A by-the-book Loop subdivision with different data structures (adjacency sets, sorted
    /// neighbour sums): the reference for the port (AGENTS.md rule 3). Boundary vertices are
    /// those on an edge with one face; it agrees with pbrt on manifold meshes.
    fn reference(levels: u32, tris: &[[u32; 3]], pos: &[[f64; 3]]) -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
        type Adjacency = (Vec<std::collections::BTreeSet<u32>>, BTreeMap<(u32, u32), Vec<u32>>);
        fn adjacency(tris: &[[u32; 3]], n: usize) -> Adjacency {
            let mut nb = vec![std::collections::BTreeSet::new(); n];
            let mut opp: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
            for t in tris {
                for k in 0..3 {
                    let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    nb[a as usize].insert(b);
                    nb[b as usize].insert(a);
                    opp.entry((a.min(b), a.max(b))).or_default().push(c);
                }
            }
            (nb, opp)
        }
        let boundary_nbs =
            |v: u32, nb: &std::collections::BTreeSet<u32>, opp: &BTreeMap<(u32, u32), Vec<u32>>| {
                nb.iter().copied().filter(|&u| opp[&(v.min(u), v.max(u))].len() == 1).collect::<Vec<_>>()
            };
        let (mut tris, mut pos) = (tris.to_vec(), pos.to_vec());
        for _ in 0..levels {
            let (nb, opp) = adjacency(&tris, pos.len());
            let mut np = Vec::new();
            for v in 0..pos.len() {
                let bn = boundary_nbs(v as u32, &nb[v], &opp);
                let p = if bn.is_empty() {
                    let n = nb[v].len();
                    let b = beta(n);
                    let mut s = scale(1.0 - n as f64 * b, pos[v]);
                    for &u in &nb[v] {
                        s = add(s, scale(b, pos[u as usize]));
                    }
                    s
                } else {
                    add(scale(0.75, pos[v]), scale(0.125, add(pos[bn[0] as usize], pos[bn[1] as usize])))
                };
                np.push(p);
            }
            let mut ev = BTreeMap::new();
            for (&(a, b), o) in &opp {
                let mid = add(pos[a as usize], pos[b as usize]);
                let p = if o.len() == 1 {
                    scale(0.5, mid)
                } else {
                    add(scale(0.375, mid), scale(0.125, add(pos[o[0] as usize], pos[o[1] as usize])))
                };
                ev.insert((a, b), np.len() as u32);
                np.push(p);
            }
            let e = |a: u32, b: u32| ev[&(a.min(b), a.max(b))];
            let mut nt = Vec::new();
            for t in &tris {
                let (a, b, c) = (t[0], t[1], t[2]);
                nt.push([a, e(a, b), e(c, a)]);
                nt.push([e(a, b), b, e(b, c)]);
                nt.push([e(c, a), e(b, c), c]);
                nt.push([e(a, b), e(b, c), e(c, a)]);
            }
            tris = nt;
            pos = np;
        }
        let (nb, opp) = adjacency(&tris, pos.len());
        let mut lim = Vec::new();
        for v in 0..pos.len() {
            let bn = boundary_nbs(v as u32, &nb[v], &opp);
            lim.push(if bn.is_empty() {
                let n = nb[v].len();
                let g = gamma(n);
                let mut s = scale(1.0 - n as f64 * g, pos[v]);
                for &u in &nb[v] {
                    s = add(s, scale(g, pos[u as usize]));
                }
                s
            } else {
                add(scale(0.6, pos[v]), scale(0.2, add(pos[bn[0] as usize], pos[bn[1] as usize])))
            });
        }
        (lim, tris)
    }

    /// Compares the port with the reference as sets of triangles (vertex order within the
    /// triangle and triangle order may differ; positions to `tol`).
    fn same_as_reference(levels: u32, tris: &[[u32; 3]], pos: &[[f64; 3]], tol: f64) {
        let idx: Vec<i64> = tris.iter().flatten().map(|&i| i as i64).collect();
        let got = loop_subdivide(levels, &idx, pos).unwrap();
        let (rp, rt) = reference(levels, tris, pos);
        assert_eq!(got.positions.len(), rp.len());
        assert_eq!(got.triangles.len(), rt.len());
        // Match vertices by position (nearest), then compare triangles as rotated triples.
        let mut map = vec![u32::MAX; got.positions.len()];
        for (i, p) in got.positions.iter().enumerate() {
            let j =
                (0..rp.len()).find(|&j| close(*p, rp[j], tol)).unwrap_or_else(|| panic!("vertex {i} {p:?}"));
            map[i] = j as u32;
        }
        let canon = |t: [u32; 3]| {
            let k = (0..3).min_by_key(|&k| t[k]).unwrap();
            [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]
        };
        let mut a: Vec<_> = got
            .triangles
            .iter()
            .map(|t| canon([map[t[0] as usize], map[t[1] as usize], map[t[2] as usize]]))
            .collect();
        let mut b: Vec<_> = rt.iter().map(|&t| canon(t)).collect();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b);
    }

    #[test]
    fn agrees_with_a_reference_implementation() {
        let tetra: Vec<[u32; 3]> =
            TETRA_FACES.chunks(3).map(|c| [c[0] as u32, c[1] as u32, c[2] as u32]).collect();
        for levels in 0..4 {
            same_as_reference(levels, &tetra, &TETRA, 1e-12);
        }
        // An octahedron (valence 4), a square pyramid without its base (boundary of valence 3
        // and an apex of valence 4), and a strip of a regular planar grid (valence 6 interior,
        // regular boundary valence 4).
        let octa_p = [
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
        ];
        let octa_t = [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]];
        let pyr_p = [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]];
        let pyr_t = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 1]];
        let mut grid_p = Vec::new();
        for y in 0..5 {
            for x in 0..6 {
                grid_p.push([x as f64 + 0.5 * y as f64, y as f64 * 0.866, 0.1 * (x * y) as f64]);
            }
        }
        let mut grid_t = Vec::new();
        for y in 0..4u32 {
            for x in 0..5u32 {
                let (a, b, c, d) = (y * 6 + x, y * 6 + x + 1, (y + 1) * 6 + x, (y + 1) * 6 + x + 1);
                grid_t.push([a, b, c]);
                grid_t.push([b, d, c]);
            }
        }
        for levels in 0..3 {
            same_as_reference(levels, &octa_t, &octa_p, 1e-12);
            same_as_reference(levels, &pyr_t, &pyr_p, 1e-12);
            same_as_reference(levels, &grid_t, &grid_p, 1e-12);
        }
        let m = loop_subdivide(2, &TETRA_FACES, &TETRA).unwrap();
        assert_eq!((m.positions.len(), m.triangles.len()), (34, 64));
        assert_closed(&m);
        let o: Vec<i64> = octa_t.iter().flatten().map(|&i| i as i64).collect();
        assert_closed(&loop_subdivide(3, &o, &octa_p).unwrap());
    }

    #[test]
    fn refuses_bad_control_meshes() {
        let p = TETRA;
        assert_eq!(loop_subdivide(1, &[], &p).unwrap_err(), SubdivError::IndexCount(0));
        assert_eq!(loop_subdivide(1, &[0, 1], &p).unwrap_err(), SubdivError::IndexCount(2));
        assert_eq!(
            loop_subdivide(1, &[0, 1, 4], &p).unwrap_err(),
            SubdivError::IndexRange { at: 2, index: 4, vertices: 4 }
        );
        assert_eq!(
            loop_subdivide(1, &[0, -1, 2], &p).unwrap_err(),
            SubdivError::IndexRange { at: 1, index: -1, vertices: 4 }
        );
        assert_eq!(loop_subdivide(1, &[0, 1, 1], &p).unwrap_err(), SubdivError::DegenerateFace(0));
        assert_eq!(loop_subdivide(1, &[0, 1, 2], &p).unwrap_err(), SubdivError::UnusedVertex(3));
        // Same direction twice (an inconsistently oriented pair) and a fin of three faces.
        assert_eq!(
            loop_subdivide(1, &[0, 1, 2, 0, 1, 3], &p).unwrap_err(),
            SubdivError::NonManifoldEdge(0, 1)
        );
        let fin = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(
            loop_subdivide(1, &[0, 1, 2, 1, 0, 3, 0, 1, 4], &fin).unwrap_err(),
            SubdivError::NonManifoldEdge(0, 1)
        );
        assert_eq!(
            loop_subdivide(14, &TETRA_FACES, &p).unwrap_err(),
            SubdivError::TooLarge { levels: 14, faces: 4 }
        );
        // 4 faces * 4^13 = 2^28 faces > MAX_FACES (2^24).
        assert_eq!(
            loop_subdivide(13, &TETRA_FACES, &p).unwrap_err(),
            SubdivError::TooLarge { levels: 13, faces: 4 }
        );
    }
}
