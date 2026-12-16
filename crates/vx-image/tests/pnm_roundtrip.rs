//! Random-image round trips for binary PGM/PPM and PFM.

mod common;

use common::Rng;
use vx_image::Samples;
use vx_image::pnm::{self, PfmImage, PnmImage};

#[test]
fn pnm_random_round_trips() {
    let mut rng = Rng(31);
    for _ in 0..300 {
        let (w, h) = (1 + rng.below(40) as u32, 1 + rng.below(40) as u32);
        let channels = if rng.below(2) == 0 { 1u8 } else { 3 };
        let maxval = match rng.below(4) {
            0 => 255u16,
            1 => 65_535,
            2 => 1 + rng.below(254) as u16,
            _ => 256 + rng.below(65_279) as u16,
        };
        let n = (w * h) as usize * usize::from(channels);
        let samples = if maxval < 256 {
            Samples::U8((0..n).map(|_| rng.below(u64::from(maxval) + 1) as u8).collect())
        } else {
            Samples::U16((0..n).map(|_| rng.below(u64::from(maxval) + 1) as u16).collect())
        };
        let img = PnmImage { width: w, height: h, channels, maxval, samples };
        let enc = pnm::encode_pnm(&img).unwrap();
        let bps = if maxval < 256 { 1 } else { 2 };
        let header = format!("P{}\n{w} {h}\n{maxval}\n", if channels == 1 { 5 } else { 6 });
        assert!(enc.starts_with(header.as_bytes()));
        assert_eq!(enc.len(), header.len() + n * bps);
        assert_eq!(pnm::decode_pnm(&enc).unwrap(), img);
    }
}

#[test]
fn pfm_random_round_trips_bit_exact() {
    let mut rng = Rng(32);
    for _ in 0..300 {
        let (w, h) = (1 + rng.below(30) as u32, 1 + rng.below(30) as u32);
        let channels = if rng.below(2) == 0 { 1u8 } else { 3 };
        let n = (w * h) as usize * usize::from(channels);
        // Arbitrary bit patterns: NaNs with payloads, infinities, subnormals, signed zeros.
        let data: Vec<f32> = (0..n).map(|_| f32::from_bits(rng.next_u64() as u32)).collect();
        let scale = [1.0f32, 0.5, 3.75, 1e-3][rng.below(4) as usize];
        let img = PfmImage { width: w, height: h, channels, scale, data };
        let dec = pnm::decode_pfm(&pnm::encode_pfm(&img).unwrap()).unwrap();
        assert_eq!((dec.width, dec.height, dec.channels, dec.scale), (w, h, channels, scale));
        let a: Vec<u32> = dec.data.iter().map(|v| v.to_bits()).collect();
        let b: Vec<u32> = img.data.iter().map(|v| v.to_bits()).collect();
        assert_eq!(a, b);
    }
}
