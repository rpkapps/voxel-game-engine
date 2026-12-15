//! `vx-bench-frames`: frame-time tail statistics from `FrameRecord` JSONL streams (see
//! `vx_bench::frames`). Exit status: 0 success, 2 usage or input error.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = vx_bench::frames::run_cli(&args) {
        eprintln!("vx-bench-frames: {e}");
        std::process::exit(2);
    }
}
