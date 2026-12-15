#![allow(dead_code, unused)]

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_0 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_0 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 0.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(0);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_0(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_0::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 0.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_1 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_1 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 1.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(1);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_1(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_1::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 1.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_2 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_2 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 2.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(2);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_2(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_2::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 2.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_3 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_3 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 3.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(3);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_3(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_3::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 3.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_4 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_4 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 4.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(4);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_4(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_4::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 4.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_5 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_5 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 5.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(5);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_5(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_5::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 5.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_6 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_6 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 6.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(6);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_6(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_6::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 6.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_7 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_7 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 7.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(7);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_7(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_7::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 7.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_8 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_8 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 8.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(8);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_8(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_8::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 8.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_9 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_9 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 9.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(9);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_9(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_9::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 9.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_10 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_10 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 10.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(10);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_10(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_10::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 10.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_11 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_11 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 11.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(11);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_11(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_11::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 11.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_12 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_12 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 12.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(12);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_12(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_12::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 12.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_13 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_13 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 13.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(13);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_13(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_13::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 13.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_14 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_14 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 14.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(14);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_14(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_14::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 14.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_15 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_15 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 15.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(15);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_15(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_15::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 15.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_16 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_16 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 16.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(16);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_16(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_16::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 16.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_17 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_17 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 17.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(17);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_17(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_17::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 17.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_18 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_18 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 18.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(18);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_18(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_18::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 18.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_19 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_19 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 19.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(19);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_19(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_19::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 19.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_20 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_20 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 20.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(20);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_20(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_20::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 20.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_21 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_21 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 21.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(21);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_21(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_21::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 21.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_22 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_22 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 22.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(22);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_22(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_22::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 22.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_23 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_23 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 23.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(23);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_23(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_23::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 23.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_24 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_24 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 24.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(24);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_24(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_24::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 24.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_25 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_25 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 25.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(25);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_25(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_25::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 25.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_26 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_26 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 26.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(26);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_26(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_26::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 26.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_27 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_27 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 27.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(27);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_27(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_27::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 27.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_28 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_28 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 28.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(28);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_28(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_28::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 28.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_29 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_29 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 29.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(29);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_29(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_29::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 29.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_30 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_30 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 30.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(30);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_30(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_30::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 30.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_31 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_31 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 31.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(31);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_31(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_31::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 31.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_32 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_32 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 32.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(32);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_32(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_32::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 32.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_33 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_33 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 33.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(33);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_33(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_33::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 33.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_34 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_34 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 34.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(34);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_34(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_34::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 34.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_35 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_35 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 35.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(35);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_35(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_35::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 35.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_36 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_36 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 36.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(36);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_36(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_36::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 36.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_37 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_37 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 37.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(37);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_37(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_37::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 37.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_38 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_38 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 38.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(38);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_38(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_38::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 38.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_39 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_39 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 39.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(39);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_39(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_39::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 39.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_40 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_40 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 40.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(40);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_40(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_40::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 40.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_41 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_41 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 41.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(41);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_41(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_41::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 41.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_42 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_42 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 42.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(42);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_42(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_42::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 42.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_43 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_43 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 43.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(43);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_43(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_43::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 43.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_44 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_44 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 44.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(44);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_44(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_44::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 44.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_45 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_45 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 45.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(45);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_45(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_45::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 45.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_46 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_46 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 46.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(46);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_46(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_46::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 46.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_47 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_47 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 47.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(47);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_47(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_47::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 47.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_48 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_48 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 48.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(48);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_48(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_48::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 48.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_49 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_49 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 49.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(49);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_49(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_49::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 49.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_50 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_50 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 50.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(50);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_50(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_50::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 50.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_51 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_51 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 51.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(51);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_51(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_51::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 51.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_52 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_52 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 52.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(52);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_52(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_52::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 52.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_53 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_53 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 53.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(53);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_53(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_53::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 53.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_54 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_54 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 54.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(54);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_54(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_54::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 54.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_55 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_55 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 55.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(55);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_55(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_55::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 55.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_56 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_56 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 56.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(56);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_56(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_56::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 56.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_57 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_57 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 57.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(57);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_57(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_57::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 57.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_58 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_58 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 58.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(58);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_58(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_58::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 58.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_59 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_59 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 59.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(59);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_59(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_59::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 59.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_60 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_60 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 60.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(60);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_60(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_60::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 60.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_61 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_61 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 61.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(61);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_61(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_61::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 61.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_62 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_62 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 62.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(62);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_62(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_62::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 62.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_63 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_63 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 63.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(63);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_63(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_63::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 63.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_64 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_64 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 64.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(64);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_64(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_64::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 64.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_65 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_65 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 65.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(65);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_65(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_65::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 65.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_66 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_66 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 66.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(66);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_66(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_66::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 66.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_67 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_67 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 67.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(67);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_67(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_67::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 67.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_68 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_68 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 68.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(68);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_68(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_68::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 68.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_69 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_69 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 69.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(69);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_69(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_69::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 69.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_70 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_70 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 70.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(70);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_70(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_70::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 70.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_71 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_71 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 71.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(71);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_71(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_71::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 71.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_72 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_72 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 72.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(72);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_72(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_72::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 72.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_73 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_73 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 73.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(73);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_73(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_73::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 73.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_74 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_74 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 74.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(74);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_74(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_74::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 74.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_75 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_75 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 75.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(75);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_75(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_75::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 75.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_76 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_76 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 76.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(76);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_76(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_76::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 76.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_77 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_77 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 77.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(77);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_77(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_77::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 77.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_78 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_78 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 78.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(78);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_78(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_78::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 78.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_79 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_79 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 79.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(79);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_79(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_79::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 79.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_80 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_80 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 80.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(80);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_80(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_80::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 80.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_81 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_81 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 81.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(81);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_81(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_81::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 81.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_82 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_82 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 82.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(82);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_82(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_82::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 82.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_83 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_83 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 83.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(83);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_83(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_83::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 83.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_84 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_84 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 84.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(84);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_84(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_84::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 84.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_85 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_85 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 85.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(85);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_85(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_85::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 85.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_86 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_86 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 86.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(86);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_86(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_86::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 86.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_87 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_87 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 87.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(87);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_87(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_87::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 87.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_88 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_88 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 88.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(88);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_88(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_88::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 88.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S9_89 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S9_89 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 89.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(89);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f9_89(xs: &[f32], b: u32) -> f32 {
    let mut s = S9_89::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 89.0 + b as f32); }
    t
}
pub fn run9(xs: &[f32]) -> f32 { let mut t = 0.0; t += f9_0(xs, 0) + crate::m0::f0_0(xs, 0); t += f9_1(xs, 1) + crate::m0::f0_1(xs, 1); t += f9_2(xs, 2) + crate::m0::f0_2(xs, 2); t += f9_3(xs, 3) + crate::m0::f0_3(xs, 3); t += f9_4(xs, 4) + crate::m0::f0_4(xs, 4); t += f9_5(xs, 5) + crate::m0::f0_5(xs, 5); t += f9_6(xs, 6) + crate::m0::f0_6(xs, 6); t += f9_7(xs, 7) + crate::m0::f0_7(xs, 7); t += f9_8(xs, 8) + crate::m0::f0_8(xs, 8); t += f9_9(xs, 9) + crate::m0::f0_9(xs, 9); t += f9_10(xs, 10) + crate::m0::f0_10(xs, 10); t += f9_11(xs, 11) + crate::m0::f0_11(xs, 11); t += f9_12(xs, 12) + crate::m0::f0_12(xs, 12); t += f9_13(xs, 13) + crate::m0::f0_13(xs, 13); t += f9_14(xs, 14) + crate::m0::f0_14(xs, 14); t += f9_15(xs, 15) + crate::m0::f0_15(xs, 15); t += f9_16(xs, 16) + crate::m0::f0_16(xs, 16); t += f9_17(xs, 17) + crate::m0::f0_17(xs, 17); t += f9_18(xs, 18) + crate::m0::f0_18(xs, 18); t += f9_19(xs, 19) + crate::m0::f0_19(xs, 19); t += f9_20(xs, 20) + crate::m0::f0_20(xs, 20); t += f9_21(xs, 21) + crate::m0::f0_21(xs, 21); t += f9_22(xs, 22) + crate::m0::f0_22(xs, 22); t += f9_23(xs, 23) + crate::m0::f0_23(xs, 23); t += f9_24(xs, 24) + crate::m0::f0_24(xs, 24); t += f9_25(xs, 25) + crate::m0::f0_25(xs, 25); t += f9_26(xs, 26) + crate::m0::f0_26(xs, 26); t += f9_27(xs, 27) + crate::m0::f0_27(xs, 27); t += f9_28(xs, 28) + crate::m0::f0_28(xs, 28); t += f9_29(xs, 29) + crate::m0::f0_29(xs, 29); t += f9_30(xs, 30) + crate::m0::f0_30(xs, 30); t += f9_31(xs, 31) + crate::m0::f0_31(xs, 31); t += f9_32(xs, 32) + crate::m0::f0_32(xs, 32); t += f9_33(xs, 33) + crate::m0::f0_33(xs, 33); t += f9_34(xs, 34) + crate::m0::f0_34(xs, 34); t += f9_35(xs, 35) + crate::m0::f0_35(xs, 35); t += f9_36(xs, 36) + crate::m0::f0_36(xs, 36); t += f9_37(xs, 37) + crate::m0::f0_37(xs, 37); t += f9_38(xs, 38) + crate::m0::f0_38(xs, 38); t += f9_39(xs, 39) + crate::m0::f0_39(xs, 39); t += f9_40(xs, 40) + crate::m0::f0_40(xs, 40); t += f9_41(xs, 41) + crate::m0::f0_41(xs, 41); t += f9_42(xs, 42) + crate::m0::f0_42(xs, 42); t += f9_43(xs, 43) + crate::m0::f0_43(xs, 43); t += f9_44(xs, 44) + crate::m0::f0_44(xs, 44); t += f9_45(xs, 45) + crate::m0::f0_45(xs, 45); t += f9_46(xs, 46) + crate::m0::f0_46(xs, 46); t += f9_47(xs, 47) + crate::m0::f0_47(xs, 47); t += f9_48(xs, 48) + crate::m0::f0_48(xs, 48); t += f9_49(xs, 49) + crate::m0::f0_49(xs, 49); t += f9_50(xs, 50) + crate::m0::f0_50(xs, 50); t += f9_51(xs, 51) + crate::m0::f0_51(xs, 51); t += f9_52(xs, 52) + crate::m0::f0_52(xs, 52); t += f9_53(xs, 53) + crate::m0::f0_53(xs, 53); t += f9_54(xs, 54) + crate::m0::f0_54(xs, 54); t += f9_55(xs, 55) + crate::m0::f0_55(xs, 55); t += f9_56(xs, 56) + crate::m0::f0_56(xs, 56); t += f9_57(xs, 57) + crate::m0::f0_57(xs, 57); t += f9_58(xs, 58) + crate::m0::f0_58(xs, 58); t += f9_59(xs, 59) + crate::m0::f0_59(xs, 59); t += f9_60(xs, 60) + crate::m0::f0_60(xs, 60); t += f9_61(xs, 61) + crate::m0::f0_61(xs, 61); t += f9_62(xs, 62) + crate::m0::f0_62(xs, 62); t += f9_63(xs, 63) + crate::m0::f0_63(xs, 63); t += f9_64(xs, 64) + crate::m0::f0_64(xs, 64); t += f9_65(xs, 65) + crate::m0::f0_65(xs, 65); t += f9_66(xs, 66) + crate::m0::f0_66(xs, 66); t += f9_67(xs, 67) + crate::m0::f0_67(xs, 67); t += f9_68(xs, 68) + crate::m0::f0_68(xs, 68); t += f9_69(xs, 69) + crate::m0::f0_69(xs, 69); t += f9_70(xs, 70) + crate::m0::f0_70(xs, 70); t += f9_71(xs, 71) + crate::m0::f0_71(xs, 71); t += f9_72(xs, 72) + crate::m0::f0_72(xs, 72); t += f9_73(xs, 73) + crate::m0::f0_73(xs, 73); t += f9_74(xs, 74) + crate::m0::f0_74(xs, 74); t += f9_75(xs, 75) + crate::m0::f0_75(xs, 75); t += f9_76(xs, 76) + crate::m0::f0_76(xs, 76); t += f9_77(xs, 77) + crate::m0::f0_77(xs, 77); t += f9_78(xs, 78) + crate::m0::f0_78(xs, 78); t += f9_79(xs, 79) + crate::m0::f0_79(xs, 79); t += f9_80(xs, 80) + crate::m0::f0_80(xs, 80); t += f9_81(xs, 81) + crate::m0::f0_81(xs, 81); t += f9_82(xs, 82) + crate::m0::f0_82(xs, 82); t += f9_83(xs, 83) + crate::m0::f0_83(xs, 83); t += f9_84(xs, 84) + crate::m0::f0_84(xs, 84); t += f9_85(xs, 85) + crate::m0::f0_85(xs, 85); t += f9_86(xs, 86) + crate::m0::f0_86(xs, 86); t += f9_87(xs, 87) + crate::m0::f0_87(xs, 87); t += f9_88(xs, 88) + crate::m0::f0_88(xs, 88); t += f9_89(xs, 89) + crate::m0::f0_89(xs, 89); t }
