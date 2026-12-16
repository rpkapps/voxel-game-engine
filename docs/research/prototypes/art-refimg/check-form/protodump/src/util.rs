//! Small deterministic helpers: integer hashing, value noise, vector math (f64, `dmath` only for
//! transcendentals), and a tiny JSON writer.

use vx_core::dmath::f64 as dm;

#[inline]
pub fn mix64(mut z: u64) -> u64 {
    // splitmix64 finaliser
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
pub fn hash3(x: i64, y: i64, z: i64, salt: u64) -> u64 {
    let h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (z as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
        ^ salt.wrapping_mul(0x27D4_EB2F_1656_67C5);
    mix64(h)
}

/// Uniform in [0, 1) from a hash.
#[inline]
pub fn unit(h: u64) -> f64 {
    (h >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}

#[inline]
fn fade(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// 3-D value noise in [-1, 1], lattice spacing 1, trilinear with smoothstep.
pub fn vnoise3(p: [f64; 3], seed: u64) -> f64 {
    let f = [p[0].floor(), p[1].floor(), p[2].floor()];
    let i = [f[0] as i64, f[1] as i64, f[2] as i64];
    let t = [fade(p[0] - f[0]), fade(p[1] - f[1]), fade(p[2] - f[2])];
    let v = |dx: i64, dy: i64, dz: i64| unit(hash3(i[0] + dx, i[1] + dy, i[2] + dz, seed)) * 2.0 - 1.0;
    let x00 = v(0, 0, 0) + (v(1, 0, 0) - v(0, 0, 0)) * t[0];
    let x10 = v(0, 1, 0) + (v(1, 1, 0) - v(0, 1, 0)) * t[0];
    let x01 = v(0, 0, 1) + (v(1, 0, 1) - v(0, 0, 1)) * t[0];
    let x11 = v(0, 1, 1) + (v(1, 1, 1) - v(0, 1, 1)) * t[0];
    let y0 = x00 + (x10 - x00) * t[1];
    let y1 = x01 + (x11 - x01) * t[1];
    y0 + (y1 - y0) * t[2]
}

pub type V3 = [f64; 3];

#[inline]
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
pub fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
pub fn len(a: V3) -> f64 {
    dm::sqrt(dot(a, a))
}
#[inline]
pub fn norm(a: V3) -> V3 {
    let l = len(a);
    scale(a, 1.0 / l)
}

/// A unit vector from two uniforms (deterministic, `dmath`).
pub fn unit_vec(u1: f64, u2: f64) -> V3 {
    let z = 2.0 * u1 - 1.0;
    let r = dm::sqrt((1.0 - z * z).max(0.0));
    let (s, c) = dm::sin_cos(2.0 * core::f64::consts::PI * u2);
    [r * c, z, r * s]
}

/// Mean and population standard deviation.
pub fn mean_sd(v: &[f64]) -> (f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0);
    }
    let n = v.len() as f64;
    let m = v.iter().sum::<f64>() / n;
    let var = v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / n;
    (m, dm::sqrt(var))
}

/// Minimal JSON value builder (objects keep insertion order).
#[derive(Clone, Debug)]
pub enum J {
    Num(f64),
    Int(i64),
    U(u64),
    Str(String),
    Bool(bool),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    pub fn obj() -> J {
        J::Obj(Vec::new())
    }
    pub fn put(mut self, k: &str, v: J) -> J {
        if let J::Obj(ref mut o) = self {
            o.push((k.to_string(), v));
        }
        self
    }
    pub fn s(v: &str) -> J {
        J::Str(v.to_string())
    }
    pub fn render(&self, ind: usize, out: &mut String) {
        let pad = |n: usize| " ".repeat(n);
        match self {
            J::Num(x) => {
                if x.is_finite() {
                    out.push_str(&format!("{}", (x * 1e6).round() / 1e6));
                } else {
                    out.push_str("null");
                }
            }
            J::Int(x) => out.push_str(&x.to_string()),
            J::U(x) => out.push_str(&x.to_string()),
            J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            J::Str(s) => {
                out.push('"');
                for ch in s.chars() {
                    match ch {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        c => out.push(c),
                    }
                }
                out.push('"');
            }
            J::Arr(a) => {
                if a.iter().all(|x| matches!(x, J::Num(_) | J::Int(_) | J::U(_))) {
                    out.push('[');
                    for (i, x) in a.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        x.render(0, out);
                    }
                    out.push(']');
                } else {
                    out.push_str("[\n");
                    for (i, x) in a.iter().enumerate() {
                        out.push_str(&pad(ind + 1));
                        x.render(ind + 1, out);
                        if i + 1 < a.len() {
                            out.push(',');
                        }
                        out.push('\n');
                    }
                    out.push_str(&pad(ind));
                    out.push(']');
                }
            }
            J::Obj(o) => {
                out.push_str("{\n");
                for (i, (k, v)) in o.iter().enumerate() {
                    out.push_str(&pad(ind + 1));
                    out.push_str(&format!("\"{k}\": "));
                    v.render(ind + 1, out);
                    if i + 1 < o.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                out.push_str(&pad(ind));
                out.push('}');
            }
        }
    }
    pub fn to_string_pretty(&self) -> String {
        let mut s = String::new();
        self.render(0, &mut s);
        s.push('\n');
        s
    }
}
