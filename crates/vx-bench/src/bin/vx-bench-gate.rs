//! `vx-bench-gate`: compares two `vx-bench/1` JSONL result sets and prints a machine-readable
//! verdict (see `vx_bench::gate`). Exit status: 0 pass, 1 fail, 2 usage or input error (an input
//! error includes a record key that occurs twice in the baseline or in the candidate).

use vx_bench::gate;

fn fail(msg: &str) -> ! {
    eprintln!("vx-bench-gate: {msg}");
    std::process::exit(2);
}

fn main() {
    let args = vx_bench::config::utf8_args(std::env::args_os().skip(1)).unwrap_or_else(|e| fail(&e));
    let g = gate::parse_gate_args(&args).unwrap_or_else(|e| fail(&e));
    if g.help {
        print!("{}", gate::GATE_USAGE);
        return;
    }
    // One record per key in each result set; the history may repeat keys.
    let base = gate::read_unique_records(&g.baseline).unwrap_or_else(|e| fail(&e));
    let cand = gate::read_unique_records(&g.candidate).unwrap_or_else(|e| fail(&e));
    let hist = gate::read_records(&g.history).unwrap_or_else(|e| fail(&e));
    let rep = gate::compare(&base, &cand, &hist, &g.cfg);
    let j = gate::report_json(&rep, &g.cfg);
    println!("{}", if g.pretty { j.to_pretty() } else { j.to_compact() });
    std::process::exit(if rep.verdict() == "fail" { 1 } else { 0 });
}
