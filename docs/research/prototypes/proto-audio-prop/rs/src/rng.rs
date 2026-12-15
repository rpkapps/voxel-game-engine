// Deterministic PCG32 (O'Neill) - no external deps.
pub struct Pcg32 { state: u64, inc: u64 }
impl Pcg32 {
    pub fn new(seed: u64, seq: u64) -> Self {
        let mut r = Pcg32 { state: 0, inc: (seq << 1) | 1 };
        r.next_u32(); r.state = r.state.wrapping_add(seed); r.next_u32(); r
    }
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(6364136223846793005).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }
    /// uniform in [0,1)
    pub fn f64(&mut self) -> f64 { (self.next_u32() as f64) * (1.0 / 4294967296.0) }
}
