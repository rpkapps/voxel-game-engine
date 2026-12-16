//! Cachegrind support for `icount` mode: cache-geometry presets, the command line, the output
//! parser and the AVX-512 guard (report 07 §4.1(b), §6.1; ADR 0004 §2, §4).

use std::collections::BTreeMap;

/// One simulated cache level: total size, associativity and line size in bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheGeometry {
    /// Name used in records ("32m", or "custom").
    pub name: String,
    /// Total size in bytes.
    pub size: u64,
    /// Associativity (ways).
    pub assoc: u64,
    /// Line size in bytes.
    pub line: u64,
}

/// Pinned I1 and D1 geometry: 32 KiB, 8-way, 64 B lines (typical consumer L1; pinning makes
/// counts independent of the host CPU, whose L1D here is 48 KiB 12-way).
pub const L1_ARG: &str = "32768,8,64";

/// LL presets. Cachegrind requires a power-of-two set count, so 9 MiB must be 9-way and 96 MiB
/// 12-way (ADR 0004 follow-ups: 9 MiB is rejected at 16/12-way, 96 MiB at 16-way).
pub const LL_PRESETS: &[(&str, u64, u64)] = &[
    ("8m", 8 << 20, 16),
    ("9m", 9 << 20, 9),
    ("16m", 16 << 20, 16),
    ("32m", 32 << 20, 16),
    ("96m", 96 << 20, 12),
];

/// The default LL: 32 MiB, 16-way, 64 B (report 07 §6.1, `--LL=33554432,16,64`).
pub const DEFAULT_LL: &str = "32m";

impl CacheGeometry {
    /// Parses a preset name (`8m`, `9m`, `16m`, `32m`, `96m`) or `size,assoc,line` in bytes.
    pub fn parse(s: &str) -> Result<CacheGeometry, String> {
        let s = s.trim();
        if let Some(&(name, size, assoc)) = LL_PRESETS.iter().find(|p| p.0.eq_ignore_ascii_case(s)) {
            let g = CacheGeometry { name: name.to_string(), size, assoc, line: 64 };
            g.validate()?;
            return Ok(g);
        }
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() != 3 {
            return Err(format!(
                "invalid cache geometry {s:?}: expected a preset ({}) or size,assoc,line",
                LL_PRESETS.iter().map(|p| p.0).collect::<Vec<_>>().join(", ")
            ));
        }
        let num = |p: &str| p.trim().parse::<u64>().map_err(|_| format!("invalid number {p:?} in {s:?}"));
        let g = CacheGeometry {
            name: "custom".to_string(),
            size: num(parts[0])?,
            assoc: num(parts[1])?,
            line: num(parts[2])?,
        };
        g.validate()?;
        Ok(g)
    }

    /// Checks the constraints cachegrind enforces: positive values, power-of-two line size, and
    /// `size / (assoc * line)` an exact power of two.
    pub fn validate(&self) -> Result<(), String> {
        if self.size == 0 || self.assoc == 0 || self.line == 0 {
            return Err(format!("cache geometry {} has a zero field", self.arg()));
        }
        if !self.line.is_power_of_two() {
            return Err(format!("cache line size {} is not a power of two", self.line));
        }
        // Checked: `assoc` and `line` come from the command line, and an overflowing product
        // would panic (debug) or wrap to a bogus divisor (release).
        let way_bytes = self
            .assoc
            .checked_mul(self.line)
            .ok_or_else(|| format!("cache geometry {}: assoc * line overflows u64", self.arg()))?;
        if !self.size.is_multiple_of(way_bytes) {
            return Err(format!("cache size {} is not a multiple of assoc*line = {}", self.size, way_bytes));
        }
        let sets = self.size / way_bytes;
        if !sets.is_power_of_two() {
            return Err(format!(
                "cache geometry {} has {} sets; cachegrind requires a power of two (choose another associativity)",
                self.arg(),
                sets
            ));
        }
        Ok(())
    }

    /// The `size,assoc,line` argument string.
    pub fn arg(&self) -> String {
        format!("{},{},{}", self.size, self.assoc, self.line)
    }
}

/// The valgrind arguments (before the client command) for one run.
///
/// `--vgdb=no` comes first: with valgrind's default (`--vgdb=yes`) the client's
/// `/proc/self/maps` lists a vgdb file whose name contains the PID, glibc's
/// `pthread_getattr_np` parses that file at start-up, so the start-up instruction count can
/// depend on the number of digits of the PID and does not cancel when the N, 2N and 3N runs
/// straddle a change of PID length (docs/benchmarks/0005-m0-icount-ll-pins.md,
/// `tools/m0/gate4-icount.sh pid-check`).
/// Command-line options take precedence over `VALGRIND_OPTS` and `.valgrindrc` files (checked
/// with valgrind 3.22 for `VALGRIND_OPTS=--vgdb=yes` and a `./.valgrindrc`), so this holds
/// whatever the environment says.
pub fn valgrind_args(ll: &CacheGeometry, out_file: &str) -> Vec<String> {
    vec![
        "--vgdb=no".to_string(),
        "--tool=cachegrind".to_string(),
        "--cache-sim=yes".to_string(),
        format!("--I1={L1_ARG}"),
        format!("--D1={L1_ARG}"),
        format!("--LL={}", ll.arg()),
        format!("--cachegrind-out-file={out_file}"),
    ]
}

/// The parts of a `cachegrind.out` file that `icount` mode uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CgOut {
    /// `desc:` lines (cache geometry actually simulated).
    pub desc: Vec<String>,
    /// `cmd:` line.
    pub cmd: Option<String>,
    /// Event name → whole-program total from the `summary:` line.
    pub totals: BTreeMap<String, u64>,
    /// Event names in file order.
    pub events: Vec<String>,
}

/// Parses the text of a `cachegrind.out.<pid>` file. Requires an `events:` line and a
/// `summary:` line with the same number of fields.
pub fn parse_cg_out(text: &str) -> Result<CgOut, String> {
    let mut desc = Vec::new();
    let mut cmd = None;
    let mut events: Option<Vec<String>> = None;
    let mut summary: Option<Vec<u64>> = None;
    for line in text.lines() {
        if let Some(d) = line.strip_prefix("desc:") {
            desc.push(d.trim().to_string());
        } else if let Some(c) = line.strip_prefix("cmd:") {
            cmd = Some(c.trim().to_string());
        } else if let Some(e) = line.strip_prefix("events:") {
            events = Some(e.split_whitespace().map(str::to_string).collect());
        } else if let Some(s) = line.strip_prefix("summary:") {
            let vals: Result<Vec<u64>, _> = s.split_whitespace().map(str::parse::<u64>).collect();
            summary = Some(vals.map_err(|e| format!("cachegrind.out: bad summary line {line:?}: {e}"))?);
        }
    }
    let events = events.ok_or("cachegrind.out: no 'events:' line")?;
    let summary = summary.ok_or("cachegrind.out: no 'summary:' line")?;
    if events.is_empty() || events.len() != summary.len() {
        return Err(format!("cachegrind.out: {} events but {} summary values", events.len(), summary.len()));
    }
    let totals = events.iter().cloned().zip(summary).collect();
    Ok(CgOut { desc, cmd, totals, events })
}

/// The refusal message for AVX-512 builds (valgrind 3.22 cannot decode EVEX instructions; a
/// `target-cpu=native` build dies with SIGILL, report 07 §4.1(b)).
pub fn avx512_refusal(features: &[&str]) -> String {
    let avx: Vec<&str> = features.iter().copied().filter(|f| f.starts_with("avx512")).collect();
    format!(
        "refusing to run icount mode: this binary was compiled with AVX-512 target features ({}).\n\
         Valgrind 3.22 cannot decode AVX-512 (EVEX-prefixed) instructions; the run would die with SIGILL\n\
         (\"unhandled instruction bytes 0x62 ...\"). Build an x86-64-v3 binary instead (the benchmark/CI\n\
         baseline, ADR 0004 R2), for example:\n\
         \n    RUSTFLAGS=\"-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld\" \\\n        \
         cargo build --release -p <crate> --example <bench> --target-dir target/x86-64-v3\n\
         \nRUSTFLAGS replaces the rustflags of .cargo/config.toml, hence the repeated lld flag. Note that\n\
         code using runtime detection (is_x86_feature_detected!) silently takes its non-AVX-512 path\n\
         under valgrind.",
        if avx.is_empty() { "avx512*".to_string() } else { avx.join(", ") }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_valid_and_match_the_documented_arguments() {
        assert_eq!(CacheGeometry::parse("32m").unwrap().arg(), "33554432,16,64");
        assert_eq!(CacheGeometry::parse("8m").unwrap().arg(), "8388608,16,64");
        assert_eq!(CacheGeometry::parse("96M").unwrap().arg(), "100663296,12,64");
        assert_eq!(CacheGeometry::parse("9m").unwrap().arg(), "9437184,9,64");
        assert_eq!(CacheGeometry::parse("16m").unwrap().arg(), "16777216,16,64");
        assert_eq!(CacheGeometry::parse("33554432,16,64").unwrap().name, "custom");
    }

    #[test]
    fn invalid_geometries_are_rejected() {
        // 96 MiB at 16-way: 98304 sets (not a power of two), as measured in ADR 0004.
        assert!(CacheGeometry::parse("100663296,16,64").is_err());
        // 9 MiB at 16-way and 12-way: rejected.
        assert!(CacheGeometry::parse("9437184,16,64").is_err());
        assert!(CacheGeometry::parse("9437184,12,64").is_err());
        assert!(CacheGeometry::parse("1000,1,48").is_err());
        assert!(CacheGeometry::parse("0,1,64").is_err());
        assert!(CacheGeometry::parse("12m").is_err());
        assert!(CacheGeometry::parse("1,2").is_err());
        // assoc * line overflows u64: an error, not a panic (debug) or a wrapped divisor (release).
        // 2^62 * 64 wraps to 0 mod 2^64; 2^58 * 2^7 = 2^65 wraps to 0 as well.
        let e = CacheGeometry::parse("64,4611686018427387904,64").unwrap_err();
        assert!(e.contains("overflows"), "{e}");
        assert!(CacheGeometry::parse("128,288230376151711744,128").is_err());
    }

    #[test]
    fn parse_real_output_shape() {
        // Shape of a valgrind 3.22 cachegrind.out (header, cost lines, summary).
        let text = "desc: I1 cache:         32768 B, 64 B, 8-way associative\n\
desc: D1 cache:         32768 B, 64 B, 8-way associative\n\
desc: LL cache:         33554432 B, 64 B, 16-way associative\n\
cmd: /bin/true\n\
events: Ir I1mr ILmr Dr D1mr DLmr Dw D1mw DLmw \n\
fl=./csu/../csu/libc-start.c\n\
fn=__libc_start_main@@GLIBC_2.34\n\
128 2 1 1 2 0 0 0 0 0\n\
summary: 277615 1164 1140 59114 1543 1274 14431 344 318\n";
        let cg = parse_cg_out(text).unwrap();
        assert_eq!(cg.events, ["Ir", "I1mr", "ILmr", "Dr", "D1mr", "DLmr", "Dw", "D1mw", "DLmw"]);
        assert_eq!(cg.totals["Ir"], 277_615);
        assert_eq!(cg.totals["DLmw"], 318);
        assert_eq!(cg.cmd.as_deref(), Some("/bin/true"));
        assert_eq!(cg.desc.len(), 3);
    }

    #[test]
    fn parse_errors() {
        assert!(parse_cg_out("events: Ir\n").is_err());
        assert!(parse_cg_out("summary: 1\n").is_err());
        assert!(parse_cg_out("events: Ir Dr\nsummary: 1\n").is_err());
        assert!(parse_cg_out("events: Ir\nsummary: x\n").is_err());
    }

    #[test]
    fn refusal_mentions_features_and_fix() {
        let m = avx512_refusal(&["avx2", "avx512f", "avx512bw"]);
        assert!(m.contains("avx512f, avx512bw"));
        assert!(m.contains("target-cpu=x86-64-v3"));
        assert!(m.contains("SIGILL"));
    }

    #[test]
    fn args_layout() {
        let a = valgrind_args(&CacheGeometry::parse("32m").unwrap(), "/tmp/x.out");
        // --vgdb=no is passed to valgrind itself (B-0005: the vgdb file name in /proc/self/maps
        // carries the PID, so start-up Ir depended on the PID's length); before 2026-12-16 only
        // tools/m0/gate4-icount.sh set it, through VALGRIND_OPTS.
        assert_eq!(
            a,
            [
                "--vgdb=no",
                "--tool=cachegrind",
                "--cache-sim=yes",
                "--I1=32768,8,64",
                "--D1=32768,8,64",
                "--LL=33554432,16,64",
                "--cachegrind-out-file=/tmp/x.out"
            ]
        );
    }
}
