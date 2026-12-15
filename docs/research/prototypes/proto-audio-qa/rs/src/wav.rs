//! Minimal WAV reader (PCM 16/24/32, float 32/64). Returns (channels, fs, samples per channel).
pub fn read_wav(path: &str) -> Result<(Vec<Vec<f64>>, u32), String> {
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not RIFF/WAVE".into());
    }
    let u16le = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32le = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let mut pos = 12;
    let (mut fmt_tag, mut ch, mut fs, mut bits) = (0u16, 0u16, 0u32, 0u16);
    let mut data: Option<(usize, usize)> = None;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let sz = u32le(pos + 4) as usize;
        let body = pos + 8;
        if id == b"fmt " {
            fmt_tag = u16le(body);
            ch = u16le(body + 2);
            fs = u32le(body + 4);
            bits = u16le(body + 14);
            if fmt_tag == 0xFFFE && sz >= 26 {
                fmt_tag = u16le(body + 24); // subformat GUID first 2 bytes
            }
        } else if id == b"data" {
            data = Some((body, sz.min(b.len() - body)));
        }
        pos = body + sz + (sz & 1);
    }
    let (start, len) = data.ok_or("no data chunk")?;
    let bps = (bits / 8) as usize;
    let nch = ch as usize;
    let frames = len / (bps * nch);
    let mut out = vec![Vec::with_capacity(frames); nch];
    for f in 0..frames {
        for c in 0..nch {
            let i = start + (f * nch + c) * bps;
            let v = match (fmt_tag, bits) {
                (1, 16) => i16::from_le_bytes([b[i], b[i + 1]]) as f64 / 32768.0,
                (1, 24) => {
                    let x = ((b[i] as i32) << 8 | (b[i + 1] as i32) << 16 | (b[i + 2] as i32) << 24) >> 8;
                    x as f64 / 8_388_608.0
                }
                (1, 32) => i32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as f64 / 2_147_483_648.0,
                (3, 32) => f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as f64,
                (3, 64) => f64::from_le_bytes(b[i..i + 8].try_into().unwrap()),
                _ => return Err(format!("unsupported fmt {fmt_tag} bits {bits}")),
            };
            out[c].push(v);
        }
    }
    Ok((out, fs))
}
