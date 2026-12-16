#!/usr/bin/env bash
# M0 exit gate 3 (docs/research/SYNTHESIS.md §6, M0 row): the vx-jobs ordered-combine workload
# gives 1 bit pattern over 1,000 separate process runs with 1-7 workers and schedule fuzzing, and
# that pattern equals the workers = 0 (inline, item-order) reference computed in the same binary.
# The pass must not be vacuous: every run must publish parallel calls, and in every configuration
# with workers, worker threads must have run chunks in at least one run. A negative control (an
# intentionally unordered f32 accumulation, `--control`), repeated with identical arguments so that
# only thread timing differs, must give more than one digest, which shows that this harness
# detects scheduling nondeterminism.
#
# Record: docs/benchmarks/0004-m0-vx-jobs-1000-runs.md. Example:
# crates/vx-jobs/examples/determinism_runs.rs.
#
# Run from the repository root (Linux: reads /proc/loadavg and /proc/stat; needs cargo, git,
# python3 and coreutils `timeout`):
#
#     tools/m0/gate3-jobs-1000.sh
#
# Environment (the defaults are the recorded configuration): RUNS=1000, CONTROL_RUNS=100,
# PROCESS_TIMEOUT=600 (seconds per process; a process that hangs, e.g. in a deadlock, is killed
# and counted as a failed run with exit status 124), RESULTS_DIR=docs/benchmarks/results.
# Raw output goes to target/m0-gate3/raw/.
# Exit status: 0 if the gate passes and the control detects nondeterminism, 1 otherwise,
# 2 for usage errors. Wall times are indicative only (shared VM, not a benchmark).
set -eu
set -o pipefail

RUNS=${RUNS:-1000}
CONTROL_RUNS=${CONTROL_RUNS:-100}
PROCESS_TIMEOUT=${PROCESS_TIMEOUT:-600}
# Every control process gets the same run index, so its fuzz seeds and spin mode are fixed and
# only thread timing can differ between control processes.
CONTROL_RUN_INDEX=0
RESULTS_DIR=${RESULTS_DIR:-docs/benchmarks/results}
TARGET_DIR=target/m0-gate3
RAW_DIR=$TARGET_DIR/raw
BIN=$TARGET_DIR/release/examples/determinism_runs
# The flags of .cargo/config.toml for x86_64-unknown-linux-gnu (x86-64-v3 baseline, ADR 0019 L20),
# set explicitly so that an inherited RUSTFLAGS cannot change the build.
BUILD_RUSTFLAGS="-C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v3"

if [ ! -f Cargo.toml ] || [ ! -f crates/vx-jobs/Cargo.toml ]; then
    echo "gate3: run from the repository root" >&2
    exit 2
fi
if [ ! -r /proc/loadavg ] || [ ! -r /proc/stat ]; then
    echo "gate3: needs Linux (/proc/loadavg, /proc/stat); see the record for what a Windows run would need" >&2
    exit 2
fi
if ! command -v timeout > /dev/null; then
    echo "gate3: needs coreutils timeout" >&2
    exit 2
fi
case "$RUNS$CONTROL_RUNS$PROCESS_TIMEOUT" in
    *[!0-9]*) echo "gate3: RUNS, CONTROL_RUNS and PROCESS_TIMEOUT must be integers" >&2; exit 2 ;;
esac

loadavg() { cut -d' ' -f1-3 /proc/loadavg; }
# Steal time of all CPUs (USER_HZ ticks, the 8th value of the aggregate "cpu" line of /proc/stat).
steal_ticks() { awk '$1 == "cpu" { print $9 }' /proc/stat; }
utc() { date -u +%Y-%m-%dT%H:%M:%SZ; }

export G3_START_UTC G3_START_S G3_LOAD_START G3_COMMIT G3_SOURCE_CHANGES G3_RUSTFLAGS
G3_START_UTC=$(utc)
G3_START_S=$(date +%s)
G3_LOAD_START=$(loadavg)
G3_COMMIT=$(git rev-parse HEAD)
# Uncommitted changes (tracked or untracked) in paths that affect the binary or this script.
G3_SOURCE_CHANGES=$(git status --porcelain=v1 --untracked-files=all -- \
    crates Cargo.toml Cargo.lock .cargo rust-toolchain.toml tools/m0 | wc -l | tr -d ' ')
G3_RUSTFLAGS=$BUILD_RUSTFLAGS

echo "gate3: commit $G3_COMMIT, source changes $G3_SOURCE_CHANGES, load $G3_LOAD_START, $G3_START_UTC"
unset CARGO_ENCODED_RUSTFLAGS
RUSTFLAGS=$BUILD_RUSTFLAGS cargo build --release -p vx-jobs --example determinism_runs \
    --target-dir "$TARGET_DIR"

mkdir -p "$RAW_DIR" "$RESULTS_DIR"
for f in selftest.json configs.json runs.jsonl control.jsonl meta.tsv stderr.txt; do
    : > "$RAW_DIR/$f"
done
if ! "$BIN" --selftest > "$RAW_DIR/selftest.json"; then
    echo "gate3: the example's selftest failed: $RAW_DIR/selftest.json" >&2
    exit 1
fi
"$BIN" --list-configs > "$RAW_DIR/configs.json"

# One line per process in <mode>.jsonl (empty if the process failed) and one row in meta.tsv:
# mode, process index, run index passed to --run, 1-minute load average when the process started,
# exit status. The gate processes get run index = process index; the control processes all get
# CONTROL_RUN_INDEX.
run_series() {
    mode=$1
    count=$2
    fixed_run=$3
    flag=$4
    i=0
    while [ "$i" -lt "$count" ]; do
        run=${fixed_run:-$i}
        load1=$(cut -d' ' -f1 /proc/loadavg)
        # shellcheck disable=SC2086 # $flag is empty or a single word
        if out=$(timeout "$PROCESS_TIMEOUT" "$BIN" --run "$run" $flag 2>>"$RAW_DIR/stderr.txt"); then
            status=0
        else
            status=$?
            out=""
        fi
        printf '%s\n' "$out" >> "$RAW_DIR/$mode.jsonl"
        printf '%s\t%s\t%s\t%s\t%s\n' "$mode" "$i" "$run" "$load1" "$status" >> "$RAW_DIR/meta.tsv"
        i=$((i + 1))
    done
}

export G3_LOAD_BEFORE_RUNS G3_RUNS_START_S G3_LOAD_AFTER_RUNS G3_RUNS_END_S G3_LOAD_AFTER_CONTROL
export G3_END_S G3_END_UTC G3_RUNS G3_CONTROL_RUNS G3_CONTROL_RUN_INDEX G3_PROCESS_TIMEOUT
export G3_STEAL_BEFORE_RUNS G3_STEAL_AFTER_RUNS G3_STEAL_AFTER_CONTROL
G3_RUNS=$RUNS
G3_CONTROL_RUNS=$CONTROL_RUNS
G3_CONTROL_RUN_INDEX=$CONTROL_RUN_INDEX
G3_PROCESS_TIMEOUT=$PROCESS_TIMEOUT
G3_LOAD_BEFORE_RUNS=$(loadavg)
G3_STEAL_BEFORE_RUNS=$(steal_ticks)
G3_RUNS_START_S=$(date +%s)
echo "gate3: $RUNS gate runs, load $G3_LOAD_BEFORE_RUNS"
run_series runs "$RUNS" "" ""
G3_LOAD_AFTER_RUNS=$(loadavg)
G3_STEAL_AFTER_RUNS=$(steal_ticks)
G3_RUNS_END_S=$(date +%s)
echo "gate3: $CONTROL_RUNS control runs (all --run $CONTROL_RUN_INDEX --control), load $G3_LOAD_AFTER_RUNS"
run_series control "$CONTROL_RUNS" "$CONTROL_RUN_INDEX" --control
G3_LOAD_AFTER_CONTROL=$(loadavg)
G3_STEAL_AFTER_CONTROL=$(steal_ticks)
G3_END_S=$(date +%s)
G3_END_UTC=$(utc)

python3 -I - "$RAW_DIR" "$RESULTS_DIR" <<'PY'
"""Counts distinct digests, checks them against the inline reference, writes the record files."""
import json
import os
import platform
import statistics
import subprocess
import sys

raw_dir, results_dir = sys.argv[1], sys.argv[2]
env = os.environ


def lines(path):
    with open(path, encoding="utf-8") as f:
        return f.read().split("\n")[:-1]


def spread(values):
    if not values:
        return None
    return {"min": min(values), "median": statistics.median(values), "max": max(values)}


def command_output(args):
    try:
        return subprocess.run(args, capture_output=True, text=True, check=True).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return "not available"


with open(os.path.join(raw_dir, "selftest.json"), encoding="utf-8") as f:
    selftest = json.load(f)
with open(os.path.join(raw_dir, "configs.json"), encoding="utf-8") as f:
    configs = json.load(f)
meta = [row.split("\t") for row in lines(os.path.join(raw_dir, "meta.tsv"))]


def series(mode):
    """(process index, run index, load1 at start, exit status, parsed record or None) per process."""
    outputs = lines(os.path.join(raw_dir, mode + ".jsonl"))
    rows = [r for r in meta if r[0] == mode]
    assert len(outputs) == len(rows), (mode, len(outputs), len(rows))
    parsed = []
    for out, (_, process, run, load1, status) in zip(outputs, rows):
        rec = json.loads(out) if status == "0" and out else None
        if rec is not None:
            assert rec["run"] == int(run) and rec["mode"] == ("ordered" if mode == "runs" else "control")
            assert len(rec["config_digests"]) == len(configs) == len(rec["diag"]["worker_chunks"])
        parsed.append((int(process), int(run), float(load1), int(status), rec))
    return parsed


VARYING = ("run", "sched", "diag")


def analyse(parsed):
    ok = [rec for _, _, _, status, rec in parsed if status == 0 and rec is not None]
    digests, lines_seen = {}, {}
    for rec in ok:
        digests[rec["digest"]] = digests.get(rec["digest"], 0) + 1
        key = json.dumps({k: v for k, v in rec.items() if k not in VARYING}, sort_keys=False)
        lines_seen[key] = lines_seen.get(key, 0) + 1
    config_digests = {}
    config_equal_reference = 0
    for rec in ok:
        for d in rec["config_digests"]:
            config_digests[d] = config_digests.get(d, 0) + 1
            config_equal_reference += d == rec["reference"]
    worker_share = [
        rec["diag"]["chunks_by_workers"] / (rec["diag"]["chunks_by_workers"] + rec["diag"]["chunks_by_callers"])
        for rec in ok
        if rec["diag"]["chunks_by_workers"] + rec["diag"]["chunks_by_callers"] > 0
    ]
    run_indices = [run for _, run, _, _, _ in parsed]
    exit_statuses = {}
    for _, _, _, status, _ in parsed:
        exit_statuses[str(status)] = exit_statuses.get(str(status), 0) + 1
    # Per configuration with workers: in how many runs worker threads ran at least one chunk
    # (lower bound, see the example's `Diag`), and how many chunks.
    participation = []
    for idx, cfg in enumerate(configs):
        if cfg["workers"] == 0:
            continue
        values = [rec["diag"]["worker_chunks"][idx] for rec in ok]
        participation.append({
            "index": idx,
            "workers": cfg["workers"],
            "chunking": cfg["chunking"],
            "fuzz": cfg["fuzz"],
            "runs_with_worker_chunks": sum(v > 0 for v in values),
            "worker_chunks": spread(values),
        })
    return {
        "runs": len(parsed),
        "runs_exit_ok": len(ok),
        "exit_statuses": exit_statuses,
        "run_indices": {"distinct": len(set(run_indices)), "min": min(run_indices), "max": max(run_indices)}
        if run_indices else None,
        "load1_at_run_start": spread([load1 for _, _, load1, _, _ in parsed]),
        "distinct_digests": len(digests),
        "digest_counts": dict(sorted(digests.items(), key=lambda kv: -kv[1])),
        "distinct_expected": sorted({rec["expected"] for rec in ok}),
        "runs_digest_equals_expected": sum(rec["digest"] == rec["expected"] for rec in ok),
        "distinct_reference": sorted({rec["reference"] for rec in ok}),
        "runs_reference_equals_independent": sum(rec["reference"] == rec["independent"] for rec in ok),
        "config_results": sum(len(rec["config_digests"]) for rec in ok),
        "distinct_config_digests": len(config_digests),
        "config_results_equal_reference": config_equal_reference,
        "distinct_lines_excluding_run_sched_diag": len(lines_seen),
        "spin_modes": {
            m: sum(rec["sched"]["spin"] == m for rec in ok) for m in sorted({rec["sched"]["spin"] for rec in ok})
        },
        "diag": {
            "note": "JobStats counters, timing-dependent; sums over the 56 configurations with workers, except "
                    "worker_participation (per configuration). Worker chunk counts are lower bounds.",
            "parallel_calls_values": sorted({rec["diag"]["parallel_calls"] for rec in ok}),
            "inline_calls_values": sorted({rec["diag"]["inline_calls"] for rec in ok}),
            "parallel_configs_with_worker_chunks": spread([rec["diag"]["parallel_configs_with_worker_chunks"] for rec in ok]),
            "parallel_configs_with_worker_chunks_total": sum(rec["diag"]["parallel_configs_with_worker_chunks"] for rec in ok),
            "parallel_configs_total": sum(rec["diag"]["parallel_configs"] for rec in ok),
            "share_of_chunks_run_by_workers": spread([round(s, 4) for s in worker_share]),
            "worker_parks": spread([rec["diag"]["worker_parks"] for rec in ok]),
            "distinct_chunks_by_workers_values": len({rec["diag"]["chunks_by_workers"] for rec in ok}),
            "worker_participation": participation,
        },
    }, lines_seen


gate_parsed = series("runs")
control_parsed = series("control")
gate, gate_lines = analyse(gate_parsed)
control, _ = analyse(control_parsed)

ok_gate = [rec for _, _, _, s, rec in gate_parsed if s == 0 and rec is not None]
participation = gate["diag"]["worker_participation"]
# Correctness: one bit pattern, and it is the inline reference's, which is the documented shape.
# Non-vacuity: the parallel path really ran (calls were published in every run, and worker threads
# ran chunks in every configuration with workers in at least one run).
gate["checks"] = {
    "every_process_exited_0_with_a_record": gate["runs"] > 0 and gate["runs_exit_ok"] == gate["runs"],
    "exactly_1_distinct_run_digest": gate["distinct_digests"] == 1,
    "digest_equals_expected_in_every_run": gate["runs_digest_equals_expected"] == gate["runs"],
    "expected_identical_in_every_run": len(gate["distinct_expected"]) == 1,
    "reference_equals_independent_in_every_run": gate["runs_reference_equals_independent"] == gate["runs"],
    "every_config_digest_equals_reference": gate["distinct_config_digests"] == 1
    and gate["config_results_equal_reference"] == gate["config_results"],
    "parallel_calls_published_in_every_run": len(ok_gate) > 0
    and all(rec["diag"]["parallel_calls"] > 0 for rec in ok_gate),
    "workers_ran_chunks_in_every_config_with_workers": len(participation) > 0
    and all(p["runs_with_worker_chunks"] > 0 for p in participation),
}
gate_pass = all(gate["checks"].values())
gate["verdict"] = "pass" if gate_pass else "fail"

# Control: which configurations deviated, and how often. All control processes get the same
# arguments, so every difference between them comes from thread timing.
ok_control = [rec for _, _, _, s, rec in control_parsed if s == 0 and rec is not None]
per_config = []
for idx, cfg in enumerate(configs):
    values = [rec["config_digests"][idx] for rec in ok_control]
    per_config.append({
        "index": idx,
        "workers": cfg["workers"],
        "chunking": cfg["chunking"],
        "fuzz": cfg["fuzz"],
        "distinct": len(set(values)),
        "equal_reference": sum(v == rec["reference"] for v, rec in zip(values, ok_control)),
    })
control["runs_differing_from_expected"] = sum(rec["digest"] != rec["expected"] for rec in ok_control)
control["configs_differing_from_reference_per_run"] = spread(
    [len(rec["config_digests"]) - rec["configs_matching_reference"] for rec in ok_control])
unfuzzed = [c for c in per_config if not c["fuzz"]]
control["unfuzzed_configs_with_more_than_one_digest"] = sum(c["distinct"] > 1 for c in unfuzzed)
control["unfuzzed_configs"] = len(unfuzzed)
control["configs_with_more_than_one_digest"] = sum(c["distinct"] > 1 for c in per_config)
control["per_config"] = per_config
control["checks"] = {
    "at_least_2_processes_with_a_record": control["runs_exit_ok"] > 1,
    "identical_arguments_in_every_process": len({run for _, run, _, _, _ in control_parsed}) == 1,
    "more_than_1_distinct_run_digest": control["distinct_digests"] > 1,
}
control_detects = all(control["checks"].values())
control["verdict"] = "detected nondeterminism" if control_detects else "did NOT detect nondeterminism"

selftest_pass = selftest.get("selftest") == "pass"
verdict = "pass" if gate_pass and control_detects and selftest_pass else "fail"

with open("/proc/cpuinfo", encoding="utf-8") as f:
    cpuinfo = f.read().splitlines()
with open("/proc/meminfo", encoding="utf-8") as f:
    meminfo = f.read().splitlines()
model = next((l.split(":", 1)[1].strip() for l in cpuinfo if l.startswith("model name")), "unknown")
flags = next((l.split(":", 1)[1].split() for l in cpuinfo if l.startswith("flags")), [])
mem_kib = next((int(l.split()[1]) for l in meminfo if l.startswith("MemTotal")), None)
rustflags = env["G3_RUSTFLAGS"]
target_cpu = rustflags.split("target-cpu=", 1)[1].split()[0] if "target-cpu=" in rustflags else "default"
stderr_text = open(os.path.join(raw_dir, "stderr.txt"), encoding="utf-8", errors="replace").read()
steal = [int(env[k]) for k in ("G3_STEAL_BEFORE_RUNS", "G3_STEAL_AFTER_RUNS", "G3_STEAL_AFTER_CONTROL")]

start, runs_start, runs_end, end = (int(env[k]) for k in ("G3_START_S", "G3_RUNS_START_S", "G3_RUNS_END_S", "G3_END_S"))
summary = {
    "record": "docs/benchmarks/0004-m0-vx-jobs-1000-runs.md",
    "gate": "M0 exit gate 3 (docs/research/SYNTHESIS.md section 6)",
    "command": "tools/m0/gate3-jobs-1000.sh",
    "parameters": {
        "RUNS": int(env["G3_RUNS"]),
        "CONTROL_RUNS": int(env["G3_CONTROL_RUNS"]),
        "CONTROL_RUN_INDEX": int(env["G3_CONTROL_RUN_INDEX"]),
        "PROCESS_TIMEOUT_S": int(env["G3_PROCESS_TIMEOUT"]),
    },
    "verdict": verdict,
    "git": {"commit": env["G3_COMMIT"], "source_changes_at_start": int(env["G3_SOURCE_CHANGES"])},
    "machine": {
        "cpu_model": model,
        "logical_cpus": os.cpu_count(),
        "avx512f_in_cpuinfo_flags": "avx512f" in flags,
        "hypervisor_in_cpuinfo_flags": "hypervisor" in flags,
        "mem_total_kib": mem_kib,
        "kernel": platform.release(),
        "virtualization": command_output(["systemd-detect-virt"]),
    },
    "toolchain": {
        "rustc": command_output(["rustc", "-V"]),
        "cargo": command_output(["cargo", "-V"]),
        "rustflags": rustflags,
        "target_cpu": target_cpu,
        "profile": "release",
        "binary_target_features": selftest.get("target_features"),
    },
    "time_utc": {"start": env["G3_START_UTC"], "end": env["G3_END_UTC"]},
    "load_average_1_5_15": {
        "script_start": env["G3_LOAD_START"],
        "before_gate_runs": env["G3_LOAD_BEFORE_RUNS"],
        "after_gate_runs": env["G3_LOAD_AFTER_RUNS"],
        "after_control_runs": env["G3_LOAD_AFTER_CONTROL"],
    },
    "steal_ticks_all_cpus": {
        "note": "/proc/stat aggregate cpu steal, USER_HZ ticks summed over all CPUs",
        "user_hz": os.sysconf("SC_CLK_TCK"),
        "during_gate_runs": steal[1] - steal[0],
        "during_control_runs": steal[2] - steal[1],
    },
    "wall_seconds": {
        "note": "indicative, shared VM, not a benchmark",
        "build_and_selftest": runs_start - start,
        "gate_runs": runs_end - runs_start,
        "control_runs": end - runs_end,
        "script_until_analysis": end - start,
    },
    "stderr": {"bytes": len(stderr_text.encode("utf-8")), "tail": stderr_text.splitlines()[-20:]},
    "selftest": selftest,
    "configs": configs,
    "gate_runs": gate,
    "control_runs": control,
}

os.makedirs(results_dir, exist_ok=True)
with open(os.path.join(results_dir, "0004-gate3-summary.json"), "w", encoding="utf-8") as f:
    json.dump(summary, f, indent=2)
    f.write("\n")
with open(os.path.join(results_dir, "0004-gate3-runs.tsv"), "w", encoding="utf-8") as f:
    columns = ("mode", "process", "run", "load1_start", "exit", "digest", "configs_matching_reference", "spin",
               "parallel_configs_with_worker_chunks", "parallel_calls", "inline_calls", "chunks_by_callers",
               "chunks_by_workers", "worker_parks")
    f.write("\t".join(columns) + "\n")
    for mode, parsed in (("ordered", gate_parsed), ("control", control_parsed)):
        for process, run, load1, status, rec in parsed:
            row = [mode, process, run, load1, status]
            if rec is None:
                row += [""] * (len(columns) - len(row))
            else:
                d = rec["diag"]
                row += [rec["digest"], rec["configs_matching_reference"], rec["sched"]["spin"],
                        d["parallel_configs_with_worker_chunks"], d["parallel_calls"], d["inline_calls"],
                        d["chunks_by_callers"], d["chunks_by_workers"], d["worker_parks"]]
            f.write("\t".join(str(x) for x in row) + "\n")
with open(os.path.join(results_dir, "0004-gate3-distinct-lines.jsonl"), "w", encoding="utf-8") as f:
    for key, count in sorted(gate_lines.items(), key=lambda kv: -kv[1]):
        f.write(json.dumps({"runs": count, "line_without_run_sched_diag": json.loads(key)}) + "\n")
with open(os.path.join(results_dir, "0004-gate3-control.jsonl"), "w", encoding="utf-8") as f:
    for _, _, _, _, rec in control_parsed:
        f.write((json.dumps(rec, separators=(",", ":")) if rec is not None else "") + "\n")

print(json.dumps({
    "verdict": verdict,
    "selftest": selftest.get("selftest"),
    "gate": {k: gate[k] for k in ("verdict", "checks", "runs", "runs_exit_ok", "distinct_digests",
                                  "runs_digest_equals_expected", "distinct_config_digests", "config_results",
                                  "config_results_equal_reference")},
    "control": {k: control[k] for k in ("verdict", "checks", "runs", "distinct_digests", "runs_differing_from_expected",
                                        "configs_with_more_than_one_digest")},
    "wall_seconds_indicative": summary["wall_seconds"],
}, indent=2))
sys.exit(0 if verdict == "pass" else 1)
PY
