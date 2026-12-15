#![allow(dead_code, unused)]

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_0 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_0 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 0.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(0);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_0(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_0::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 0.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_1 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_1 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 1.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(1);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_1(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_1::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 1.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_2 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_2 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 2.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(2);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_2(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_2::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 2.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_3 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_3 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 3.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(3);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_3(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_3::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 3.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_4 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_4 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 4.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(4);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_4(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_4::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 4.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_5 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_5 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 5.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(5);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_5(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_5::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 5.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_6 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_6 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 6.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(6);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_6(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_6::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 6.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_7 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_7 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 7.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(7);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_7(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_7::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 7.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_8 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_8 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 8.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(8);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_8(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_8::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 8.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_9 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_9 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 9.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(9);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_9(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_9::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 9.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_10 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_10 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 10.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(10);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_10(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_10::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 10.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_11 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_11 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 11.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(11);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_11(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_11::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 11.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_12 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_12 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 12.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(12);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_12(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_12::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 12.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_13 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_13 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 13.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(13);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_13(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_13::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 13.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_14 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_14 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 14.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(14);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_14(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_14::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 14.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_15 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_15 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 15.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(15);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_15(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_15::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 15.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_16 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_16 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 16.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(16);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_16(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_16::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 16.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_17 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_17 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 17.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(17);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_17(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_17::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 17.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_18 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_18 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 18.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(18);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_18(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_18::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 18.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_19 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_19 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 19.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(19);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_19(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_19::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 19.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_20 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_20 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 20.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(20);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_20(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_20::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 20.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_21 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_21 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 21.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(21);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_21(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_21::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 21.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_22 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_22 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 22.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(22);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_22(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_22::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 22.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_23 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_23 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 23.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(23);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_23(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_23::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 23.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_24 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_24 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 24.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(24);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_24(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_24::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 24.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_25 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_25 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 25.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(25);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_25(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_25::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 25.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_26 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_26 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 26.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(26);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_26(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_26::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 26.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_27 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_27 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 27.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(27);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_27(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_27::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 27.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_28 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_28 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 28.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(28);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_28(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_28::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 28.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_29 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_29 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 29.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(29);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_29(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_29::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 29.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_30 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_30 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 30.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(30);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_30(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_30::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 30.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_31 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_31 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 31.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(31);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_31(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_31::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 31.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_32 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_32 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 32.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(32);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_32(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_32::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 32.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_33 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_33 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 33.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(33);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_33(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_33::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 33.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_34 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_34 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 34.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(34);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_34(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_34::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 34.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_35 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_35 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 35.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(35);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_35(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_35::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 35.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_36 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_36 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 36.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(36);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_36(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_36::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 36.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_37 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_37 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 37.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(37);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_37(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_37::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 37.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_38 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_38 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 38.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(38);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_38(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_38::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 38.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_39 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_39 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 39.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(39);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_39(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_39::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 39.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_40 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_40 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 40.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(40);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_40(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_40::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 40.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_41 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_41 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 41.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(41);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_41(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_41::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 41.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_42 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_42 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 42.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(42);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_42(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_42::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 42.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_43 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_43 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 43.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(43);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_43(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_43::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 43.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_44 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_44 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 44.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(44);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_44(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_44::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 44.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_45 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_45 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 45.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(45);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_45(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_45::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 45.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_46 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_46 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 46.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(46);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_46(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_46::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 46.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_47 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_47 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 47.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(47);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_47(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_47::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 47.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_48 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_48 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 48.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(48);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_48(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_48::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 48.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_49 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_49 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 49.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(49);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_49(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_49::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 49.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_50 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_50 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 50.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(50);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_50(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_50::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 50.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_51 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_51 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 51.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(51);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_51(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_51::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 51.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_52 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_52 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 52.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(52);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_52(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_52::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 52.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_53 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_53 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 53.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(53);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_53(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_53::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 53.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_54 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_54 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 54.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(54);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_54(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_54::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 54.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_55 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_55 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 55.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(55);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_55(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_55::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 55.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_56 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_56 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 56.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(56);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_56(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_56::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 56.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_57 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_57 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 57.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(57);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_57(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_57::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 57.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_58 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_58 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 58.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(58);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_58(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_58::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 58.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_59 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_59 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 59.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(59);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_59(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_59::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 59.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_60 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_60 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 60.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(60);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_60(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_60::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 60.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_61 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_61 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 61.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(61);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_61(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_61::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 61.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_62 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_62 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 62.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(62);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_62(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_62::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 62.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_63 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_63 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 63.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(63);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_63(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_63::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 63.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_64 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_64 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 64.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(64);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_64(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_64::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 64.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_65 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_65 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 65.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(65);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_65(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_65::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 65.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_66 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_66 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 66.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(66);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_66(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_66::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 66.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_67 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_67 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 67.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(67);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_67(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_67::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 67.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_68 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_68 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 68.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(68);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_68(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_68::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 68.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_69 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_69 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 69.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(69);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_69(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_69::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 69.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_70 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_70 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 70.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(70);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_70(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_70::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 70.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_71 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_71 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 71.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(71);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_71(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_71::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 71.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_72 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_72 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 72.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(72);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_72(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_72::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 72.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_73 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_73 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 73.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(73);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_73(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_73::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 73.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_74 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_74 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 74.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(74);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_74(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_74::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 74.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_75 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_75 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 75.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(75);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_75(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_75::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 75.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_76 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_76 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 76.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(76);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_76(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_76::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 76.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_77 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_77 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 77.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(77);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_77(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_77::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 77.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_78 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_78 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 78.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(78);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_78(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_78::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 78.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_79 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_79 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 79.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(79);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_79(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_79::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 79.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_80 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_80 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 80.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(80);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_80(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_80::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 80.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_81 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_81 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 81.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(81);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_81(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_81::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 81.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_82 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_82 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 82.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(82);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_82(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_82::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 82.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_83 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_83 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 83.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(83);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_83(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_83::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 83.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_84 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_84 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 84.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(84);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_84(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_84::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 84.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_85 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_85 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 85.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(85);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_85(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_85::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 85.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_86 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_86 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 86.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(86);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_86(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_86::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 86.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_87 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_87 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 87.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(87);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_87(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_87::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 87.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_88 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_88 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 88.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(88);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_88(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_88::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 88.0 + b as f32); }
    t
}

#[derive(Clone, Copy, Debug, Default)]
pub struct S0_89 { pub a: f32, pub b: u32, pub c: [f32; 4] }
impl S0_89 {
    pub fn step(&mut self, dt: f32) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..4 { self.c[k] = self.c[k] * 0.99 + dt * (k as f32 + 89.0); acc += self.c[k]; }
        self.a += acc * 0.5; self.b = self.b.wrapping_mul(1664525).wrapping_add(89);
        acc
    }
    pub fn map<F: Fn(f32) -> f32>(&self, f: F) -> f32 { f(self.a) + self.c.iter().map(|x| f(*x)).sum::<f32>() }
}
pub fn f0_89(xs: &[f32], b: u32) -> f32 {
    let mut s = S0_89::default();
    let mut t = 0.0;
    for (k, v) in xs.iter().enumerate() { s.a = *v; t += s.step(k as f32 * 0.01) + s.map(|x| x * 89.0 + b as f32); }
    t
}
pub fn run0(xs: &[f32]) -> f32 { let mut t = 0.0; t += f0_0(xs, 0); t += f0_1(xs, 1); t += f0_2(xs, 2); t += f0_3(xs, 3); t += f0_4(xs, 4); t += f0_5(xs, 5); t += f0_6(xs, 6); t += f0_7(xs, 7); t += f0_8(xs, 8); t += f0_9(xs, 9); t += f0_10(xs, 10); t += f0_11(xs, 11); t += f0_12(xs, 12); t += f0_13(xs, 13); t += f0_14(xs, 14); t += f0_15(xs, 15); t += f0_16(xs, 16); t += f0_17(xs, 17); t += f0_18(xs, 18); t += f0_19(xs, 19); t += f0_20(xs, 20); t += f0_21(xs, 21); t += f0_22(xs, 22); t += f0_23(xs, 23); t += f0_24(xs, 24); t += f0_25(xs, 25); t += f0_26(xs, 26); t += f0_27(xs, 27); t += f0_28(xs, 28); t += f0_29(xs, 29); t += f0_30(xs, 30); t += f0_31(xs, 31); t += f0_32(xs, 32); t += f0_33(xs, 33); t += f0_34(xs, 34); t += f0_35(xs, 35); t += f0_36(xs, 36); t += f0_37(xs, 37); t += f0_38(xs, 38); t += f0_39(xs, 39); t += f0_40(xs, 40); t += f0_41(xs, 41); t += f0_42(xs, 42); t += f0_43(xs, 43); t += f0_44(xs, 44); t += f0_45(xs, 45); t += f0_46(xs, 46); t += f0_47(xs, 47); t += f0_48(xs, 48); t += f0_49(xs, 49); t += f0_50(xs, 50); t += f0_51(xs, 51); t += f0_52(xs, 52); t += f0_53(xs, 53); t += f0_54(xs, 54); t += f0_55(xs, 55); t += f0_56(xs, 56); t += f0_57(xs, 57); t += f0_58(xs, 58); t += f0_59(xs, 59); t += f0_60(xs, 60); t += f0_61(xs, 61); t += f0_62(xs, 62); t += f0_63(xs, 63); t += f0_64(xs, 64); t += f0_65(xs, 65); t += f0_66(xs, 66); t += f0_67(xs, 67); t += f0_68(xs, 68); t += f0_69(xs, 69); t += f0_70(xs, 70); t += f0_71(xs, 71); t += f0_72(xs, 72); t += f0_73(xs, 73); t += f0_74(xs, 74); t += f0_75(xs, 75); t += f0_76(xs, 76); t += f0_77(xs, 77); t += f0_78(xs, 78); t += f0_79(xs, 79); t += f0_80(xs, 80); t += f0_81(xs, 81); t += f0_82(xs, 82); t += f0_83(xs, 83); t += f0_84(xs, 84); t += f0_85(xs, 85); t += f0_86(xs, 86); t += f0_87(xs, 87); t += f0_88(xs, 88); t += f0_89(xs, 89); t }
