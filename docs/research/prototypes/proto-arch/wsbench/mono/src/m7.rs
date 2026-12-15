#![allow(dead_code, unused)]

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_0 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_0 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 0.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(0);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_0(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_0::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 0.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_1 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_1 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 1.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(1);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_1(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_1::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 1.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_2 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_2 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 2.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(2);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_2(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_2::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 2.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_3 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_3 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 3.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(3);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_3(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_3::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 3.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_4 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_4 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 4.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(4);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_4(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_4::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 4.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_5 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_5 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 5.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(5);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_5(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_5::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 5.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_6 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_6 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 6.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(6);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_6(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_6::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 6.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_7 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_7 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 7.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(7);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_7(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_7::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 7.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_8 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_8 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 8.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(8);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_8(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_8::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 8.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_9 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_9 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 9.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(9);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_9(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_9::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 9.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_10 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_10 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 10.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(10);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_10(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_10::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 10.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_11 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_11 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 11.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(11);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_11(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_11::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 11.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_12 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_12 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 12.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(12);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_12(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_12::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 12.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_13 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_13 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 13.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(13);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_13(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_13::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 13.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_14 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_14 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 14.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(14);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_14(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_14::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 14.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_15 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_15 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 15.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(15);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_15(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_15::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 15.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_16 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_16 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 16.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(16);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_16(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_16::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 16.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_17 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_17 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 17.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(17);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_17(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_17::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 17.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_18 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_18 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 18.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(18);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_18(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_18::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 18.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_19 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_19 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 19.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(19);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_19(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_19::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 19.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_20 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_20 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 20.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(20);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_20(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_20::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 20.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_21 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_21 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 21.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(21);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_21(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_21::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 21.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_22 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_22 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 22.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(22);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_22(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_22::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 22.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_23 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_23 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 23.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(23);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_23(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_23::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 23.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_24 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_24 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 24.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(24);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_24(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_24::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 24.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_25 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_25 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 25.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(25);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_25(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_25::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 25.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_26 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_26 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 26.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(26);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_26(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_26::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 26.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_27 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_27 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 27.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(27);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_27(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_27::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 27.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_28 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_28 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 28.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(28);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_28(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_28::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 28.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_29 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_29 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 29.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(29);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_29(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_29::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 29.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_30 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_30 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 30.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(30);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_30(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_30::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 30.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_31 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_31 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 31.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(31);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_31(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_31::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 31.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_32 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_32 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 32.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(32);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_32(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_32::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 32.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_33 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_33 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 33.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(33);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_33(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_33::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 33.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_34 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_34 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 34.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(34);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_34(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_34::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 34.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_35 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_35 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 35.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(35);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_35(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_35::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 35.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_36 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_36 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 36.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(36);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_36(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_36::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 36.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_37 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_37 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 37.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(37);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_37(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_37::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 37.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_38 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_38 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 38.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(38);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_38(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_38::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 38.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_39 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_39 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 39.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(39);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_39(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_39::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 39.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_40 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_40 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 40.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(40);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_40(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_40::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 40.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_41 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_41 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 41.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(41);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_41(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_41::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 41.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_42 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_42 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 42.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(42);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_42(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_42::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 42.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_43 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_43 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 43.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(43);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_43(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_43::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 43.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_44 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_44 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 44.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(44);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_44(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_44::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 44.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_45 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_45 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 45.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(45);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_45(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_45::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 45.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_46 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_46 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 46.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(46);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_46(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_46::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 46.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_47 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_47 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 47.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(47);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_47(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_47::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 47.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_48 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_48 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 48.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(48);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_48(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_48::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 48.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_49 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_49 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 49.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(49);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_49(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_49::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 49.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_50 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_50 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 50.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(50);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_50(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_50::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 50.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_51 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_51 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 51.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(51);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_51(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_51::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 51.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_52 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_52 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 52.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(52);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_52(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_52::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 52.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_53 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_53 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 53.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(53);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_53(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_53::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 53.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_54 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_54 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 54.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(54);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_54(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_54::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 54.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_55 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_55 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 55.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(55);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_55(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_55::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 55.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_56 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_56 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 56.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(56);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_56(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_56::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 56.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_57 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_57 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 57.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(57);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_57(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_57::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 57.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_58 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_58 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 58.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(58);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_58(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_58::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 58.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_59 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_59 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 59.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(59);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_59(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_59::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 59.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_60 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_60 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 60.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(60);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_60(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_60::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 60.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_61 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_61 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 61.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(61);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_61(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_61::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 61.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_62 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_62 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 62.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(62);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_62(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_62::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 62.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_63 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_63 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 63.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(63);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_63(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_63::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 63.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_64 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_64 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 64.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(64);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_64(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_64::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 64.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_65 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_65 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 65.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(65);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_65(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_65::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 65.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_66 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_66 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 66.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(66);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_66(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_66::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 66.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_67 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_67 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 67.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(67);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_67(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_67::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 67.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_68 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_68 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 68.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(68);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_68(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_68::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 68.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_69 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_69 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 69.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(69);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_69(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_69::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 69.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_70 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_70 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 70.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(70);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_70(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_70::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 70.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_71 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_71 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 71.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(71);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_71(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_71::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 71.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_72 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_72 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 72.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(72);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_72(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_72::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 72.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_73 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_73 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 73.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(73);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_73(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_73::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 73.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_74 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_74 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 74.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(74);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_74(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_74::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 74.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_75 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_75 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 75.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(75);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_75(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_75::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 75.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_76 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_76 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 76.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(76);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_76(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_76::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 76.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_77 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_77 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 77.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(77);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_77(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_77::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 77.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_78 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_78 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 78.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(78);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_78(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_78::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 78.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_79 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_79 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 79.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(79);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_79(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_79::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 79.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_80 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_80 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 80.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(80);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_80(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_80::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 80.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_81 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_81 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 81.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(81);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_81(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_81::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 81.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_82 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_82 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 82.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(82);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_82(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_82::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 82.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_83 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_83 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 83.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(83);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_83(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_83::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 83.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_84 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_84 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 84.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(84);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_84(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_84::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 84.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_85 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_85 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 85.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(85);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_85(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_85::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 85.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_86 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_86 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 86.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(86);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_86(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_86::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 86.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_87 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_87 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 87.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(87);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_87(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_87::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 87.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_88 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_88 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 88.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(88);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_88(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_88::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 88.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S7_89 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S7_89 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 89.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(89);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f7_89(xs: &[f32], b: u32) -> f32 {
    let mut s = S7_89::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 89.0 + b as f32); }
    t
}
pub fn run7(xs: &[f32]) -> f32 { let mut t = 0.0; t += f7_0(xs, 0) + crate::m0::f0_0(xs, 0); t += f7_1(xs, 1) + crate::m0::f0_1(xs, 1); t += f7_2(xs, 2) + crate::m0::f0_2(xs, 2); t += f7_3(xs, 3) + crate::m0::f0_3(xs, 3); t += f7_4(xs, 4) + crate::m0::f0_4(xs, 4); t += f7_5(xs, 5) + crate::m0::f0_5(xs, 5); t += f7_6(xs, 6) + crate::m0::f0_6(xs, 6); t += f7_7(xs, 7) + crate::m0::f0_7(xs, 7); t += f7_8(xs, 8) + crate::m0::f0_8(xs, 8); t += f7_9(xs, 9) + crate::m0::f0_9(xs, 9); t += f7_10(xs, 10) + crate::m0::f0_10(xs, 10); t += f7_11(xs, 11) + crate::m0::f0_11(xs, 11); t += f7_12(xs, 12) + crate::m0::f0_12(xs, 12); t += f7_13(xs, 13) + crate::m0::f0_13(xs, 13); t += f7_14(xs, 14) + crate::m0::f0_14(xs, 14); t += f7_15(xs, 15) + crate::m0::f0_15(xs, 15); t += f7_16(xs, 16) + crate::m0::f0_16(xs, 16); t += f7_17(xs, 17) + crate::m0::f0_17(xs, 17); t += f7_18(xs, 18) + crate::m0::f0_18(xs, 18); t += f7_19(xs, 19) + crate::m0::f0_19(xs, 19); t += f7_20(xs, 20) + crate::m0::f0_20(xs, 20); t += f7_21(xs, 21) + crate::m0::f0_21(xs, 21); t += f7_22(xs, 22) + crate::m0::f0_22(xs, 22); t += f7_23(xs, 23) + crate::m0::f0_23(xs, 23); t += f7_24(xs, 24) + crate::m0::f0_24(xs, 24); t += f7_25(xs, 25) + crate::m0::f0_25(xs, 25); t += f7_26(xs, 26) + crate::m0::f0_26(xs, 26); t += f7_27(xs, 27) + crate::m0::f0_27(xs, 27); t += f7_28(xs, 28) + crate::m0::f0_28(xs, 28); t += f7_29(xs, 29) + crate::m0::f0_29(xs, 29); t += f7_30(xs, 30) + crate::m0::f0_30(xs, 30); t += f7_31(xs, 31) + crate::m0::f0_31(xs, 31); t += f7_32(xs, 32) + crate::m0::f0_32(xs, 32); t += f7_33(xs, 33) + crate::m0::f0_33(xs, 33); t += f7_34(xs, 34) + crate::m0::f0_34(xs, 34); t += f7_35(xs, 35) + crate::m0::f0_35(xs, 35); t += f7_36(xs, 36) + crate::m0::f0_36(xs, 36); t += f7_37(xs, 37) + crate::m0::f0_37(xs, 37); t += f7_38(xs, 38) + crate::m0::f0_38(xs, 38); t += f7_39(xs, 39) + crate::m0::f0_39(xs, 39); t += f7_40(xs, 40) + crate::m0::f0_40(xs, 40); t += f7_41(xs, 41) + crate::m0::f0_41(xs, 41); t += f7_42(xs, 42) + crate::m0::f0_42(xs, 42); t += f7_43(xs, 43) + crate::m0::f0_43(xs, 43); t += f7_44(xs, 44) + crate::m0::f0_44(xs, 44); t += f7_45(xs, 45) + crate::m0::f0_45(xs, 45); t += f7_46(xs, 46) + crate::m0::f0_46(xs, 46); t += f7_47(xs, 47) + crate::m0::f0_47(xs, 47); t += f7_48(xs, 48) + crate::m0::f0_48(xs, 48); t += f7_49(xs, 49) + crate::m0::f0_49(xs, 49); t += f7_50(xs, 50) + crate::m0::f0_50(xs, 50); t += f7_51(xs, 51) + crate::m0::f0_51(xs, 51); t += f7_52(xs, 52) + crate::m0::f0_52(xs, 52); t += f7_53(xs, 53) + crate::m0::f0_53(xs, 53); t += f7_54(xs, 54) + crate::m0::f0_54(xs, 54); t += f7_55(xs, 55) + crate::m0::f0_55(xs, 55); t += f7_56(xs, 56) + crate::m0::f0_56(xs, 56); t += f7_57(xs, 57) + crate::m0::f0_57(xs, 57); t += f7_58(xs, 58) + crate::m0::f0_58(xs, 58); t += f7_59(xs, 59) + crate::m0::f0_59(xs, 59); t += f7_60(xs, 60) + crate::m0::f0_60(xs, 60); t += f7_61(xs, 61) + crate::m0::f0_61(xs, 61); t += f7_62(xs, 62) + crate::m0::f0_62(xs, 62); t += f7_63(xs, 63) + crate::m0::f0_63(xs, 63); t += f7_64(xs, 64) + crate::m0::f0_64(xs, 64); t += f7_65(xs, 65) + crate::m0::f0_65(xs, 65); t += f7_66(xs, 66) + crate::m0::f0_66(xs, 66); t += f7_67(xs, 67) + crate::m0::f0_67(xs, 67); t += f7_68(xs, 68) + crate::m0::f0_68(xs, 68); t += f7_69(xs, 69) + crate::m0::f0_69(xs, 69); t += f7_70(xs, 70) + crate::m0::f0_70(xs, 70); t += f7_71(xs, 71) + crate::m0::f0_71(xs, 71); t += f7_72(xs, 72) + crate::m0::f0_72(xs, 72); t += f7_73(xs, 73) + crate::m0::f0_73(xs, 73); t += f7_74(xs, 74) + crate::m0::f0_74(xs, 74); t += f7_75(xs, 75) + crate::m0::f0_75(xs, 75); t += f7_76(xs, 76) + crate::m0::f0_76(xs, 76); t += f7_77(xs, 77) + crate::m0::f0_77(xs, 77); t += f7_78(xs, 78) + crate::m0::f0_78(xs, 78); t += f7_79(xs, 79) + crate::m0::f0_79(xs, 79); t += f7_80(xs, 80) + crate::m0::f0_80(xs, 80); t += f7_81(xs, 81) + crate::m0::f0_81(xs, 81); t += f7_82(xs, 82) + crate::m0::f0_82(xs, 82); t += f7_83(xs, 83) + crate::m0::f0_83(xs, 83); t += f7_84(xs, 84) + crate::m0::f0_84(xs, 84); t += f7_85(xs, 85) + crate::m0::f0_85(xs, 85); t += f7_86(xs, 86) + crate::m0::f0_86(xs, 86); t += f7_87(xs, 87) + crate::m0::f0_87(xs, 87); t += f7_88(xs, 88) + crate::m0::f0_88(xs, 88); t += f7_89(xs, 89) + crate::m0::f0_89(xs, 89); t }
