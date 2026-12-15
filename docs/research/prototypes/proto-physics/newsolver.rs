/// Local 12x12 stiffness of one edge (probing the matrix-free operator; setup only).
fn edge_k(e: &Edge, ni: &Node, nj: &Node) -> [[f64; 12]; 12] {
    let mut k = [[0.0; 12]; 12];
    let mut le = e.clone(); le.a = 0; le.b = 1;
    let nodes = vec![ni.clone(), nj.clone()];
    let g1 = Graph { nodes, edges: vec![le], node_of_brick: Vec::new(), ncomp_of_brick: Vec::new() };
    let nofix = [false, false];
    let mut x = [0.0; 12]; let mut y = [0.0; 12];
    for c in 0..12 {
        x[c] = 1.0; matvec(&g1, &x, &mut y, &nofix); x[c] = 0.0;
        for r in 0..12 { k[r][c] = y[r]; }
    }
    k
}

struct Precond {
    bj: Vec<[[f64; 6]; 6]>, // Cholesky of diagonal blocks
    omega: f64,
    // coarse space (rigid modes per chunk aggregate)
    agg_of: Vec<u32>, agg_ctr: Vec<[f64; 3]>, nagg: usize,
    kc_l: Vec<f64>, // dense Cholesky factor, nc x nc row-major lower
    mode: u8, // 0 = block-Jacobi, 1 = additive two-level, 2 = symmetric multiplicative two-level
}

fn rmap(d: [f64; 3]) -> [[f64; 6]; 6] {
    // node (u,theta) = R * aggregate (U,Theta); u = U - [d]x Theta
    let mut r = [[0.0; 6]; 6];
    for i in 0..6 { r[i][i] = 1.0; }
    let dx = [[0.0, -d[2], d[1]], [d[2], 0.0, -d[0]], [-d[1], d[0], 0.0]];
    for i in 0..3 { for j in 0..3 { r[i][3 + j] = -dx[i][j]; } }
    r
}

fn build_precond(g: &Graph, fixed: &[bool], mode: u8, agg_shift: u32, w: &World) -> (Precond, f64, f64) {
    let t0 = Instant::now();
    let n = g.nodes.len();
    let mut d = vec![[[0.0; 6]; 6]; n];
    let mut eks = Vec::with_capacity(g.edges.len());
    for e in &g.edges {
        let k = edge_k(e, &g.nodes[e.a], &g.nodes[e.b]);
        for r in 0..6 { for c in 0..6 { d[e.a][r][c] += k[r][c]; d[e.b][r][c] += k[6 + r][6 + c]; } }
        eks.push(k);
    }
    for i in 0..n { if fixed[i] { d[i] = [[0.0; 6]; 6]; for k in 0..6 { d[i][k][k] = 1.0; } } }
    let bj: Vec<_> = d.iter().map(chol6).collect();
    let t_bj = ms(t0);
    // aggregates: chunk of (2^agg_shift)^3 bricks
    let t1 = Instant::now();
    let mut map: std::collections::BTreeMap<(usize, usize, usize), u32> = Default::default();
    let mut agg_of = vec![u32::MAX; n];
    for (i, nd) in g.nodes.iter().enumerate() {
        if fixed[i] { continue; }
        let bx = nd.brick % w.nbx; let by = (nd.brick / w.nbx) % w.nby; let bz = nd.brick / (w.nbx * w.nby);
        let key = (bz >> agg_shift, by >> agg_shift, bx >> agg_shift);
        let l = map.len() as u32;
        agg_of[i] = *map.entry(key).or_insert(l);
    }
    let nagg = map.len();
    let mut agg_ctr = vec![[0.0; 3]; nagg]; let mut am = vec![0.0; nagg];
    for (i, nd) in g.nodes.iter().enumerate() { if agg_of[i] != u32::MAX { let a = agg_of[i] as usize; for k in 0..3 { agg_ctr[a][k] += nd.com[k] * nd.mass; } am[a] += nd.mass; } }
    for a in 0..nagg { for k in 0..3 { agg_ctr[a][k] /= am[a]; } }
    let nc = 6 * nagg;
    let mut kc_l = Vec::new();
    if mode > 0 {
        let mut kc = vec![0.0; nc * nc];
        for (ei, e) in g.edges.iter().enumerate() {
            let ends = [e.a, e.b];
            let mut t: [Option<(usize, [[f64; 6]; 6])>; 2] = [None, None];
            for s in 0..2 { let i = ends[s]; if agg_of[i] != u32::MAX { let a = agg_of[i] as usize; let c = agg_ctr[a]; let p = g.nodes[i].com;
                t[s] = Some((a, rmap([p[0] - c[0], p[1] - c[1], p[2] - c[2]]))); } }
            let k = &eks[ei];
            for s in 0..2 { for u in 0..2 {
                if let (Some((aa, ra)), Some((ab, rb))) = (&t[s], &t[u]) {
                    // Kc[aa,ab] += ra^T k[s,u] rb
                    let mut tmp = [[0.0; 6]; 6];
                    for r in 0..6 { for c in 0..6 { let mut acc = 0.0; for m in 0..6 { acc += k[6 * s + r][6 * u + m] * rb[m][c]; } tmp[r][c] = acc; } }
                    for r in 0..6 { for c in 0..6 { let mut acc = 0.0; for m in 0..6 { acc += ra[m][r] * tmp[m][c]; } kc[(6 * aa + r) * nc + 6 * ab + c] += acc; } }
                }
            }}
        }
        // dense Cholesky (prototype only; engine would use sparse/banded)
        for j in 0..nc {
            let mut s = kc[j * nc + j];
            for k in 0..j { s -= kc[j * nc + k] * kc[j * nc + k]; }
            let djj = s.max(1e-12 * kc[j * nc + j].abs().max(1e-30)).sqrt();
            kc[j * nc + j] = djj;
            for i in j + 1..nc {
                let mut s = kc[i * nc + j];
                let (ri, rj) = (i * nc, j * nc);
                for k in 0..j { s -= kc[ri + k] * kc[rj + k]; }
                kc[i * nc + j] = s / djj;
            }
        }
        kc_l = kc;
    }
    let t_c = ms(t1);
    (Precond { bj, omega: if mode == 2 { 0.6 } else { 1.0 }, agg_of, agg_ctr, nagg, kc_l, mode }, t_bj, t_c)
}

fn apply_bj(p: &Precond, r: &[f64], z: &mut [f64]) {
    for i in 0..p.bj.len() { let s = chol6_solve(&p.bj[i], &r[6 * i..6 * i + 6]); for k in 0..6 { z[6 * i + k] = p.omega * s[k]; } }
}

fn coarse_correct(p: &Precond, g: &Graph, r: &[f64], z: &mut [f64]) {
    let nc = 6 * p.nagg;
    let mut rc = vec![0.0; nc];
    for (i, nd) in g.nodes.iter().enumerate() {
        let a = p.agg_of[i]; if a == u32::MAX { continue; } let a = a as usize;
        let c = p.agg_ctr[a]; let rm = rmap([nd.com[0] - c[0], nd.com[1] - c[1], nd.com[2] - c[2]]);
        for col in 0..6 { let mut acc = 0.0; for m in 0..6 { acc += rm[m][col] * r[6 * i + m]; } rc[6 * a + col] += acc; }
    }
    let l = &p.kc_l;
    for i in 0..nc { let mut s = rc[i]; for k in 0..i { s -= l[i * nc + k] * rc[k]; } rc[i] = s / l[i * nc + i]; }
    for i in (0..nc).rev() { let mut s = rc[i]; for k in i + 1..nc { s -= l[k * nc + i] * rc[k]; } rc[i] = s / l[i * nc + i]; }
    for (i, nd) in g.nodes.iter().enumerate() {
        let a = p.agg_of[i]; if a == u32::MAX { continue; } let a = a as usize;
        let c = p.agg_ctr[a]; let rm = rmap([nd.com[0] - c[0], nd.com[1] - c[1], nd.com[2] - c[2]]);
        for row in 0..6 { let mut acc = 0.0; for m in 0..6 { acc += rm[row][m] * rc[6 * a + m]; } z[6 * i + row] += acc; }
    }
}

fn apply_prec(p: &Precond, g: &Graph, fixed: &[bool], r: &[f64], z: &mut [f64], tmp: &mut [f64], tmp2: &mut [f64]) -> usize {
    match p.mode {
        0 => { apply_bj(p, r, z); 0 }
        1 => { apply_bj(p, r, z); coarse_correct(p, g, r, z); 0 }
        _ => {
            apply_bj(p, r, z);
            matvec(g, z, tmp, fixed);
            for i in 0..r.len() { tmp[i] = r[i] - tmp[i]; }
            coarse_correct(p, g, tmp, z);
            matvec(g, z, tmp, fixed);
            for i in 0..r.len() { tmp[i] = r[i] - tmp[i]; }
            apply_bj(p, tmp, tmp2);
            for i in 0..r.len() { z[i] += tmp2[i]; }
            2
        }
    }
}

fn pcg(g: &Graph, f: &[f64], x: &mut [f64], fixed: &[bool], prec: &Precond, rtol: f64, maxit: usize) -> (usize, f64, usize, f64) {
    let n = f.len();
    let mut r = vec![0.0; n]; let mut ap = vec![0.0; n];
    let mut tmp = vec![0.0; n]; let mut tmp2 = vec![0.0; n];
    let mut nmv = 1;
    matvec(g, x, &mut ap, fixed);
    for i in 0..n { r[i] = f[i] - ap[i]; }
    for (i, &fx) in fixed.iter().enumerate() { if fx { for k in 0..6 { r[6 * i + k] = 0.0; } } }
    let fnorm = f.iter().map(|v| v * v).sum::<f64>().sqrt();
    let mut z = vec![0.0; n];
    nmv += apply_prec(prec, g, fixed, &r, &mut z, &mut tmp, &mut tmp2);
    let mut p = z.clone();
    let mut rz: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
    let mut it = 0;
    let mut rel = r.iter().map(|v| v * v).sum::<f64>().sqrt() / fnorm;
    let rel0 = rel;
    while it < maxit && rel > rtol {
        matvec(g, &p, &mut ap, fixed); nmv += 1;
        let pap: f64 = p.iter().zip(&ap).map(|(a, b)| a * b).sum();
        if pap <= 0.0 { eprintln!("PCG breakdown pAp={pap}"); break; }
        let alpha = rz / pap;
        for i in 0..n { x[i] += alpha * p[i]; r[i] -= alpha * ap[i]; }
        nmv += apply_prec(prec, g, fixed, &r, &mut z, &mut tmp, &mut tmp2);
        let rz2: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
        let beta = rz2 / rz; rz = rz2;
        for i in 0..n { p[i] = z[i] + beta * p[i]; }
        it += 1;
        rel = r.iter().map(|v| v * v).sum::<f64>().sqrt() / fnorm;
    }
    (it, rel, nmv, rel0)
}

