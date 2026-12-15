use std::hint::black_box;
#[target_feature(enable = "avx512f")]
unsafe fn add512(a: &[i32; 16], b: &[i32; 16]) -> [i32; 16] {
    use std::arch::x86_64::*;
    let mut out = [0i32; 16];
    // SAFETY: arrays are exactly 16 i32 = 64 bytes; unaligned loads/stores are used.
    unsafe {
        let va = _mm512_loadu_si512(a.as_ptr() as *const _);
        let vb = _mm512_loadu_si512(b.as_ptr() as *const _);
        _mm512_storeu_si512(out.as_mut_ptr() as *mut _, _mm512_add_epi32(va, vb));
    }
    out
}
fn main() {
    let a = black_box([1i32; 16]);
    let b = black_box([2i32; 16]);
    let has = is_x86_feature_detected!("avx512f");
    println!("cpu avx512f detected: {has}");
    if has {
        // SAFETY: feature detected above.
        let r = unsafe { add512(&a, &b) };
        println!("sum lane0 = {}", r[0]);
    }
    // auto-vectorizable loop; with target-cpu=native this may use zmm registers
    let v: Vec<u32> = (0..100_000u32).collect();
    let s: u32 = black_box(&v).iter().map(|x| x.wrapping_mul(2654435761)).fold(0u32, |a, b| a.wrapping_add(b));
    println!("s={s}");
}
