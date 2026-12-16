//! `vx-bench-frames`: frame-time tail statistics from `FrameRecord` JSONL streams (see
//! `vx_bench::frames`). Exit status: 0 success, 2 usage or input error.

fn main() {
    let r = vx_bench::config::utf8_args(std::env::args_os().skip(1))
        .and_then(|args| vx_bench::frames::run_cli(&args));
    if let Err(e) = r {
        eprintln!("vx-bench-frames: {e}");
        std::process::exit(2);
    }
}
