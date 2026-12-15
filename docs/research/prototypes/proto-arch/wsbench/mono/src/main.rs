mod m0;
mod m1;
mod m2;
mod m3;
mod m4;
mod m5;
mod m6;
mod m7;
mod m8;
mod m9;
mod m10;
fn main() { let xs = vec![1.0f32; 16]; let mut t = 0.0; t += m0::run0(&xs); t += m1::run1(&xs); t += m2::run2(&xs); t += m3::run3(&xs); t += m4::run4(&xs); t += m5::run5(&xs); t += m6::run6(&xs); t += m7::run7(&xs); t += m8::run8(&xs); t += m9::run9(&xs); t += m10::run10(&xs); println!("{t}"); }
