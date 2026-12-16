#!/usr/bin/env bash
# M0 exit gate 5: the VM half of CAL-1 (docs/ACCEPTANCE.md §1.6; ADR 0004 §5-6; SYN §6, M0 row).
# Record, protocol and owner instructions: docs/benchmarks/0006-cal1-vm-half.md.
# Kernels: crates/vx-bench/examples/cal1.rs.
#
# Run from the repository root:
#
#   tools/m0/gate5-cal1.sh [wall]        full wall protocol on an idle VM
#                                        -> docs/benchmarks/results/0006-cal1-wall.jsonl (+ -cpuid.json)
#   tools/m0/gate5-cal1.sh counters      icount (LL 32 MiB, N = 16) twice, compared, and alloc mode
#                                        -> docs/benchmarks/results/0006-cal1-icount.jsonl, -alloc.jsonl
#   tools/m0/gate5-cal1.sh smoke DIR     reduced wall protocol and self-checks; writes only into DIR,
#                                        which must not be under docs/benchmarks/results
#   tools/m0/gate5-cal1.sh build         builds the benchmark binary only
#   tools/m0/gate5-cal1.sh summary WALL.jsonl
#   tools/m0/gate5-cal1.sh factor VM_WALL.jsonl PC_WALL.jsonl [--smoke]
#                                        the conversion factor (a proposal for the M8 ADR); --smoke
#                                        accepts reduced-protocol, loaded, incomplete or dirty records
#                                        (self-tests only)
#   tools/m0/gate5-cal1.sh reference     compares `cal1 --goldens` with an independent Python
#                                        re-implementation of every kernel's input and first checksum
#
# Exit status: 0 success; 1 a check failed; 2 usage error, wrong directory, uncommitted changes or
# an existing output file; 3 the VM is not idle (wall: refused before anything is measured);
# 4 the 1-minute load exceeded the limit during the wall run (the session is discarded: the
# results file is moved out of docs/benchmarks/results). After any failure or interruption of a
# recorded run, its partial output files are moved to a scratch directory in the same way.
#
# Recorded runs build the binary from HEAD and require every record to carry that commit and
# `dirty: false`. vx-bench stamps the git state of the working tree at run time, not the commit the
# binary was built from, so this check catches a commit made while a recorded run is in progress.
#
# Test hook: CAL1_LOADAVG (default /proc/loadavg) is the file the script's own idle and per-pass
# load checks read. The records' load fields are read by vx-bench from /proc/loadavg directly, and
# the final validation applies the load rule to those, so the hook cannot make a loaded run pass.
set -euo pipefail

MAX_LOAD=1.5           # ADR 0004 §5: discard wall runs that start above 1-minute load 1.5
IDLE_SECS=60           # the load must stay <= MAX_LOAD for this long before the wall run
IDLE_STEP=5            # seconds between load samples during the idle check
PIN_CPU=3              # taskset CPU for the single-threaded kernels (ADR 0004 §5)
PASSES=3               # complete passes over all kernels in one wall session
INVOCATIONS=5          # processes per arm and pass (A/A pairs, ABAB: 10 per kernel and pass)
ICOUNT_ITERS=16        # pinned icount N (runs at N, 2N, 3N); misses depend on N for stateful kernels
LL=32m                 # ADR 0019 L18: 32 MiB = --LL=33554432,16,64 (CI default)
TARGET_DIR=target/x86-64-v3
BIN=$TARGET_DIR/release/examples/cal1
RES=docs/benchmarks/results
LOADAVG=${CAL1_LOADAVG:-/proc/loadavg}

die() {
    local code=$1
    shift
    echo "gate5-cal1: $*" >&2
    exit "$code"
}

[ -f Cargo.toml ] && [ -f crates/vx-bench/examples/cal1.rs ] && [ -d "$RES" ] ||
    die 2 "run this script from the repository root"

build() {
    # RUSTFLAGS replaces the rustflags of .cargo/config.toml, so both flags are repeated here; this
    # also ignores any RUSTFLAGS of the caller (vx-bench README, "icount").
    RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
        cargo build --release --locked -p vx-bench --example cal1 --target-dir "$TARGET_DIR"
}

load1() {
    cut -d' ' -f1 "$LOADAVG"
}

# le A B: true if the decimal number A <= B.
le() {
    awk -v a="$1" -v b="$2" 'BEGIN { exit !(a + 0 <= b + 0) }'
}

require_idle() {
    local t=0 l
    while :; do
        l=$(load1)
        if ! le "$l" "$MAX_LOAD"; then
            die 3 "refusing to run: the 1-minute load is $l (> $MAX_LOAD) after ${t} s of the ${IDLE_SECS} s \
idle check (ADR 0004 §5). A wall run on a loaded VM is not a CAL-1 result. Run again when the VM is \
idle (if this script just compiled the binary, wait a minute first)."
        fi
        echo "gate5-cal1: idle check: t = ${t} s, 1-minute load $l" >&2
        [ "$t" -ge "$IDLE_SECS" ] && break
        sleep "$IDLE_STEP"
        t=$((t + IDLE_STEP))
    done
}

require_clean() {
    # Records carry git.dirty; recorded runs must measure committed code. Result files do not count
    # (vx-bench excludes docs/benchmarks/results from its dirty check too).
    if [ -n "$(git status --porcelain -- . ':(exclude)docs/benchmarks/results')" ]; then
        die 2 "the working tree has uncommitted changes outside $RES; commit them first"
    fi
}

refuse_existing() {
    local f
    for f in "$@"; do
        [ ! -e "$f" ] || die 2 "$f exists; a recorded run never appends to or replaces a record"
    done
}

kernel_ids() {
    "$BIN" --list | sed 's/  (A\/B)$//' | paste -sd, -
}

# Files a recorded run writes into $RES. Unless the run completes and passes its checks, the EXIT
# trap moves them out of $RES into a scratch directory, so a failed or interrupted run leaves no
# partial record behind.
PENDING=()
REJECTED=""
move_pending_aside() {
    local status=$? f
    if [ "$status" -ne 0 ]; then
        for f in ${PENDING[@]+"${PENDING[@]}"}; do
            if [ -e "$f" ]; then
                [ -n "$REJECTED" ] || REJECTED=$(mktemp -d)
                mv "$f" "$REJECTED/"
                echo "gate5-cal1: not recorded: $f moved to $REJECTED/" >&2
            fi
        done
    fi
    exit "$status"
}
trap move_pending_aside EXIT

# The checks and the analysis (Python standard library only).
py() {
    python3 -I - "$@" <<'PY'
import copy, json, statistics, subprocess, sys

MAX_LOAD = 1.5
PROPOSAL = ("proposal for the M8 ADR (docs/benchmarks/0006-cal1-vm-half.md, 'Conversion factor'); "
            "not adopted")


class Fail(Exception):
    def __init__(self, msg, code=1):
        super().__init__(msg)
        self.code = code


def load(path):
    recs = []
    with open(path) as f:
        for n, line in enumerate(f, 1):
            if line.strip():
                try:
                    recs.append(json.loads(line))
                except json.JSONDecodeError as e:
                    raise Fail(f"{path}:{n}: not JSON: {e}")
    if not recs:
        raise Fail(f"{path}: no records")
    return recs


def need(cond, msg):
    if not cond:
        raise Fail(msg)


def check_build(r, where):
    tc = r.get("toolchain") or {}
    need(tc.get("target_cpu") == "x86-64-v3", f"{where}: target_cpu {tc.get('target_cpu')!r} is not x86-64-v3")
    need(tc.get("profile") == "release", f"{where}: profile {tc.get('profile')!r} is not release")
    need(not any(f.startswith("avx512") for f in tc.get("target_features", [])), f"{where}: AVX-512 build")
    p = r.get("params") or {}
    need("golden_input" in p and "golden_checksum" in p, f"{where}: params without goldens")


def where(r):
    return f"{r.get('id')} [{r.get('arm')}] {r.get('date_utc')}"


def per_key(recs):
    out = {}
    for r in recs:
        out.setdefault((r["id"], r["arm"]), []).append(r)
    return out


def check_session(recs, label, head):
    """One record set of one session: one host CPU, one parameter set per kernel and, when `head`
    is given, every record from that commit with a clean tree (vx-bench stamps the git state at
    run time, so a commit made during the run would otherwise go unnoticed)."""
    cpus = {(r["machine"].get("cpu"), r["machine"].get("cpu_id")) for r in recs}
    need(len(cpus) == 1, f"{label}: records from more than one host CPU: {sorted(cpus)}")
    params = {}
    for r in recs:
        p = params.setdefault(r["id"], r.get("params"))
        need(p == r.get("params"), f"{label}: {where(r)}: params differ between records of one kernel")
    if head is not None:
        for r in recs:
            g = r.get("git") or {}
            need(g.get("commit") == head and g.get("dirty") is False,
                 f"{label}: {where(r)}: git {g} is not the clean commit {head} the binary was built from")


def check_wall(path, ids, passes, protocol, pin, head):
    recs = load(path)
    for r in recs:
        w = where(r)
        need(r.get("schema") == "vx-bench/1" and r.get("kind") == "wall", f"{w}: not a vx-bench/1 wall record")
        need(r["id"] in ids and r.get("arm") in ("A", "B"), f"{w}: unexpected id or arm")
        check_build(r, w)
        h = r["harness"]
        need(h.get("protocol") == protocol, f"{w}: protocol {h.get('protocol')!r}, expected {protocol!r}")
        need(h.get("interleaving") == "ABAB", f"{w}: not ABAB-interleaved")
        need(len(r["summary"]["per_invocation_medians"]) == h["invocations"], f"{w}: invocation count")
        if r["arm"] == "B":
            need(isinstance((r.get("ab") or {}).get("ratio"), float), f"{w}: A/A ratio missing")
    keys = per_key(recs)
    for i in ids:
        for arm in ("A", "B"):
            n = len(keys.get((i, arm), []))
            need(n == passes, f"{i} [{arm}]: {n} records, expected {passes}")
    need(len(recs) == 2 * passes * len(ids), f"{len(recs)} records, expected {2 * passes * len(ids)}")
    check_session(recs, path, head)
    if pin is not None:
        for r in recs:
            g = r.get("git") or {}
            need(g.get("commit") and g.get("dirty") is False, f"{where(r)}: not a clean committed build")
            need(r["env"].get("pinned_cpu") == pin, f"{where(r)}: not pinned to CPU {pin}")
        bad = [r for r in recs if r["env"].get("load_start") is None or r["env"]["load_start"][0] > MAX_LOAD]
        if bad:
            raise Fail("the load rule (ADR 0004 §5) rejects this session: "
                       + ", ".join(f"{where(r)} started at load {r['env'].get('load_start')}" for r in bad), 4)
    print(f"check-wall: {path}: {len(recs)} records ({len(ids)} kernels x 2 arms x {passes} passes), "
          f"protocol {protocol}, one host CPU and parameter set{', commit ' + head if head else ''}: ok")


def check_icount(p1, p2, ids, iters, ll, head):
    runs = [load(p1), load(p2)]
    for recs, path in zip(runs, (p1, p2)):
        need(len(recs) == 2 * len(ids), f"{path}: {len(recs)} records, expected {2 * len(ids)}")
        for r in recs:
            w = where(r)
            need(r.get("kind") == "icount" and r["id"] in ids, f"{w}: not an expected icount record")
            check_build(r, w)
            g = r.get("git") or {}
            need(g.get("commit") and g.get("dirty") is False, f"{w}: not a clean committed build")
            need(r["harness"].get("iters") == iters, f"{w}: N = {r['harness'].get('iters')}, expected {iters}")
            need(r["harness"]["cache"].get("LL") == ll, f"{w}: LL {r['harness']['cache'].get('LL')}")
            need(r["harness"].get("ir_exact") is True, f"{w}: N/2N/3N not exactly linear (ir_exact false)")
        check_session(recs, path, head)
        keys = per_key(recs)
        for i in ids:
            a, b = keys.get((i, "A"), []), keys.get((i, "B"), [])
            need(len(a) == 1 and len(b) == 1, f"{path}: {i}: expected one record per arm")
            for f in ("per_iter", "per_iter_check"):
                need(a[0][f] == b[0][f], f"{path}: {i}: {f} of arms A and B differ (A/A)")
            need(b[0]["ab"]["ratio"] == 1.0, f"{path}: {i}: A/A Ir ratio {b[0]['ab']['ratio']} != 1")
    fields = ("command", "git", "machine", "toolchain", "params", "harness", "counters", "per_iter",
              "per_iter_check", "ab")
    k1, k2 = per_key(runs[0]), per_key(runs[1])
    need(sorted(k1) == sorted(k2), "the two runs measured different kernels")
    for k in sorted(k1):
        for f in fields:
            need(k1[k][0].get(f) == k2[k][0].get(f), f"{k}: field {f!r} differs between the two runs")
    print(f"check-icount: {p1} and {p2}: {len(k1)} records each; {', '.join(fields)} identical in every "
          f"record; per_iter and per_iter_check equal between arms A and B; ir_exact everywhere: ok")


def check_alloc(path, ids, head):
    recs = load(path)
    need(len(recs) == 2 * len(ids), f"{path}: {len(recs)} records, expected {2 * len(ids)}")
    for r in recs:
        w = where(r)
        need(r.get("kind") == "alloc" and r["id"] in ids, f"{w}: not an expected alloc record")
        check_build(r, w)
        g = r.get("git") or {}
        need(g.get("commit") and g.get("dirty") is False, f"{w}: not a clean committed build")
        c = r["counters"]
        need(all(c[k] == 0 for k in ("allocs", "deallocs", "reallocs", "bytes_allocated", "bytes_freed",
                                     "peak_live_bytes_above_start")), f"{w}: the measured loop allocates: {c}")
    check_session(recs, path, head)
    print(f"check-alloc: {path}: {len(recs)} records, no allocation, free or realloc in any measured loop: ok")


def kernel_times(recs, strict, label):
    """Per kernel: pooled per-invocation medians (ns/iter) of every pass and both arms. `strict`
    requires the full protocol and a start below the load limit (a missing load reading, as on
    Windows, is accepted)."""
    by_id = {}
    for r in recs:
        w = f"{label}: {where(r)}"
        need(r.get("kind") == "wall", f"{w}: not a wall record")
        check_build(r, w)
        ls = r["env"].get("load_start")
        if strict:
            need(r["harness"].get("protocol") == "full", f"{w}: reduced protocol")
            need(r["harness"].get("interleaving") == "ABAB", f"{w}: not ABAB-interleaved")
            need(ls is None or ls[0] <= MAX_LOAD, f"{w}: started at load {ls} (> {MAX_LOAD}); discard the session")
            g = r.get("git") or {}
            need(g.get("commit") and g.get("dirty") is False,
                 f"{w}: git {g} is not a clean committed build (git must be on PATH)")
        k = by_id.setdefault(r["id"], {"params": r["params"], "meds": [], "records": 0, "aa": [], "arms": [],
                                       "cpu_ids": set(), "commits": set(), "loads": [], "protocols": set()})
        k["arms"].append(r["arm"])
        k["loads"].append(None if ls is None else ls[0])
        k["protocols"].add(r["harness"].get("protocol"))
        need(k["params"] == r["params"], f"{w}: params differ between records of one kernel")
        k["meds"].extend(r["summary"]["per_invocation_medians"])
        k["records"] += 1
        k["cpu_ids"].add((r["machine"].get("cpu"), r["machine"].get("cpu_id")))
        k["commits"].add(((r.get("git") or {}).get("commit"), (r.get("git") or {}).get("dirty")))
        if r["arm"] == "B" and r.get("ab"):
            k["aa"].append((r["ab"]["ratio"], r["ab"]["ci95"], r["ab"]["ci_excludes_1"]))
    return by_id


def summary(path):
    """Describes a wall record set without judging it (`factor` applies the protocol and load rules)."""
    by_id = kernel_times(load(path), False, path)
    rows = []
    for i, k in by_id.items():
        m = k["meds"]
        known = [x for x in k["loads"] if x is not None]
        rows.append({"id": i, "records": k["records"], "invocations": len(m), "t_ns": statistics.median(m),
                     "min_ns": min(m), "max_ns": max(m), "max_over_min": max(m) / min(m),
                     "aa_ratios": [a[0] for a in k["aa"]], "aa_cis_excluding_1": sum(a[2] for a in k["aa"]),
                     "protocols": sorted(k["protocols"]),
                     "load_start_1min": [min(known), max(known)] if known else None,
                     "load_rule_ok": all(x is None or x <= MAX_LOAD for x in k["loads"]),
                     "machines": sorted(map(list, k["cpu_ids"])), "builds": sorted(map(list, k["commits"]))})
    print(json.dumps({"file": path, "kernels": rows}, indent=2))
    print("| kernel | invocations | t (ns/iter, median of invocation medians) | min | max | max/min | "
          "A/A ratios | A/A CIs excluding 1 |", file=sys.stderr)
    print("|---|---|---|---|---|---|---|---|", file=sys.stderr)
    for r in rows:
        print(f"| {r['id']} | {r['invocations']} | {r['t_ns']:.1f} | {r['min_ns']:.1f} | {r['max_ns']:.1f} | "
              f"{r['max_over_min']:.3f} | {', '.join(f'{a:.4f}' for a in r['aa_ratios'])} | "
              f"{r['aa_cis_excluding_1']}/{len(r['aa_ratios'])} |", file=sys.stderr)


# Files whose content decides what the CAL-1 binary computes and how it is measured. In strict
# mode the VM and PC commits must agree on all of them (`git diff --quiet VM PC -- SOURCES`).
SOURCES = ["crates/vx-bench/src", "crates/vx-bench/build.rs", "crates/vx-bench/Cargo.toml",
           "crates/vx-bench/examples/cal1.rs", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo"]


def strict_session(recs, by_id, label, passes, invocations):
    """A complete session from one clean commit and one machine; returns the commit."""
    commits = {(r.get("git") or {}).get("commit") for r in recs}
    need(len(commits) == 1, f"{label}: records from more than one commit: {sorted(map(str, commits))}")
    cpus = {(r["machine"].get("cpu"), r["machine"].get("cpu_id")) for r in recs}
    need(len(cpus) == 1, f"{label}: records from more than one machine: {sorted(cpus)}")
    for i, k in by_id.items():
        need(sorted(k["arms"]) == ["A"] * passes + ["B"] * passes,
             f"{label}: {i}: arms {sorted(k['arms'])}, expected {passes} records per arm")
        need(len(k["meds"]) == 2 * passes * invocations,
             f"{label}: {i}: {len(k['meds'])} invocation medians, expected {2 * passes * invocations}")
    return commits.pop()


def same_sources(c_vm, c_pc):
    if c_vm == c_pc:
        return
    r = subprocess.run(["git", "diff", "--quiet", c_vm, c_pc, "--", *SOURCES], capture_output=True)
    if r.returncode == 1:
        raise Fail(f"the benchmark sources differ between the VM commit {c_vm} and the PC commit {c_pc} "
                   f"(git diff {c_vm} {c_pc} -- {' '.join(SOURCES)})")
    need(r.returncode == 0, f"cannot compare the commits {c_vm} and {c_pc} (fetch them first): "
                            f"{r.stderr.decode(errors='replace').strip()}")


def factor_of(vm_recs, pc_recs, strict, passes=None, invocations=None):
    vm = kernel_times(vm_recs, strict, "VM")
    pc = kernel_times(pc_recs, strict, "PC")
    need(sorted(vm) == sorted(pc), f"different kernel sets: {sorted(vm)} vs {sorted(pc)}")
    vm_cpus = set().union(*(k["cpu_ids"] for k in vm.values()))
    need(len(vm_cpus) == 1, f"the VM records come from more than one host CPU: {sorted(vm_cpus)}")
    commits = None
    if strict:
        # The VM half is a Linux run: its host CPU and its load readings must be known (a missing
        # reading is accepted only on the PC side, where vx-bench cannot read them on Windows).
        need(all(c[1] not in (None, "unknown") for c in vm_cpus),
             f"the VM records do not name their host CPU: {sorted(map(str, vm_cpus))}")
        need(all(r["env"].get("load_start") is not None for r in vm_recs),
             "a VM record has no load reading; the load rule (ADR 0004 §5) cannot be applied")
        commits = [strict_session(vm_recs, vm, "VM", passes, invocations),
                   strict_session(pc_recs, pc, "PC", passes, invocations)]
        tcs = {tuple((r.get("toolchain") or {}).get(f) for f in ("rustc", "profile", "opt_level"))
               for r in vm_recs + pc_recs}
        need(len(tcs) == 1, f"the machines used different compilers or profiles: {sorted(map(str, tcs))}")
        same_sources(*commits)
    rows = []
    for i in sorted(vm):
        need(vm[i]["params"] == pc[i]["params"], f"{i}: params (sizes, goldens) differ between the machines")
        mv, mp = vm[i]["meds"], pc[i]["meds"]
        tv, tp = statistics.median(mv), statistics.median(mp)
        rows.append({"id": i, "t_vm_ns": tv, "t_pc_ns": tp, "f": tp / tv,
                     "f_lo": min(mp) / max(mv), "f_hi": max(mp) / min(mv),
                     "invocations_vm": len(mv), "invocations_pc": len(mp)})
    fs = [r["f"] for r in rows]
    return {"status": PROPOSAL, "direction": "t_tier = factor * t_vm (ACCEPTANCE §1.6)",
            "strict": strict, "commits_vm_pc": commits,
            "vm_cpu": sorted(map(list, vm_cpus)),
            "pc_cpu": sorted(map(list, set().union(*(k["cpu_ids"] for k in pc.values())))),
            "kernels": rows, "factor": statistics.median(fs), "range": [min(fs), max(fs)],
            "envelope": [min(r["f_lo"] for r in rows), max(r["f_hi"] for r in rows)]}


def factor(vm_path, pc_path, strict, passes, invocations):
    out = factor_of(load(vm_path), load(pc_path), strict, passes, invocations)
    print(json.dumps(out, indent=2))
    print("| kernel | t VM (ns) | t PC (ns) | f = t PC / t VM | f lo..hi (min/max of invocation medians) |",
          file=sys.stderr)
    print("|---|---|---|---|---|", file=sys.stderr)
    for r in out["kernels"]:
        print(f"| {r['id']} | {r['t_vm_ns']:.1f} | {r['t_pc_ns']:.1f} | {r['f']:.4f} | "
              f"{r['f_lo']:.4f}..{r['f_hi']:.4f} |", file=sys.stderr)
    print(f"factor (median of f) {out['factor']:.4f}; range {out['range'][0]:.4f}..{out['range'][1]:.4f}; "
          f"envelope {out['envelope'][0]:.4f}..{out['envelope'][1]:.4f}", file=sys.stderr)


def selftest_factor(path):
    """The factor of a record set against itself is exactly 1, against a copy with every
    per-invocation median doubled exactly 2 (doubling is exact in binary floating point)."""
    recs = load(path)
    one = factor_of(recs, recs, False)
    need(all(r["f"] == 1.0 and r["f_lo"] <= 1.0 <= r["f_hi"] for r in one["kernels"]), "self factor != 1")
    need(one["factor"] == 1.0 and one["range"] == [1.0, 1.0], "self factor != 1")
    doubled = copy.deepcopy(recs)
    for r in doubled:
        r["summary"]["per_invocation_medians"] = [2.0 * m for m in r["summary"]["per_invocation_medians"]]
        r["machine"] = dict(r["machine"], cpu="synthetic 2x machine")
    two = factor_of(recs, doubled, False)
    need(all(r["f"] == 2.0 for r in two["kernels"]), "doubled factor != 2")
    need(two["factor"] == 2.0 and two["range"] == [2.0, 2.0], "doubled factor != 2")
    flipped = factor_of(doubled, recs, False)
    need(flipped["factor"] == 0.5, "inverse factor != 0.5")
    print(f"selftest-factor: {path}: factor vs itself 1.0, vs a 2x copy 2.0, inverse 0.5, "
          f"{len(one['kernels'])} kernels: ok")


def main(a):
    cmd = a[0]
    if cmd == "check-wall":
        check_wall(a[1], a[2].split(","), int(a[3]), a[4], int(a[5]) if a[5] != "-" else None,
                   a[6] if a[6] != "-" else None)
    elif cmd == "check-icount":
        check_icount(a[1], a[2], a[3].split(","), int(a[4]), a[5], a[6])
    elif cmd == "check-alloc":
        check_alloc(a[1], a[2].split(","), a[3])
    elif cmd == "summary":
        summary(a[1])
    elif cmd == "factor":
        if a[5:] not in ([], [""], ["--smoke"]):
            raise Fail("usage: factor VM_WALL.jsonl PC_WALL.jsonl [--smoke]", 2)
        factor(a[1], a[2], a[5:] != ["--smoke"], int(a[3]), int(a[4]))
    elif cmd == "selftest-factor":
        selftest_factor(a[1])
    else:
        raise Fail(f"unknown python subcommand {cmd}", 2)


try:
    main(sys.argv[1:])
except Fail as e:
    print(f"gate5-cal1: {e}", file=sys.stderr)
    sys.exit(e.code)
PY
}

# Independent reference for the CAL-1 goldens (Python standard library only; written in review).
# It re-implements every kernel's input generation, input fingerprint and first checksum from
# their definitions in cal1.rs, with exact integers and f32 rounding emulated through struct
# (round to nearest even; an f32 sum or product rounded once through f64 is correctly rounded).
# The popcount and RLE statistics are counted per voxel on dense data, and the voxel-edit kernel
# is replayed on a dense 128^3 world with the predicate dx^2 + dy^2 + dz^2 <= r^2, not with the
# brick-mask bit tricks of the Rust code. Takes about a minute (the 64 MiB and 256 MiB inputs).
pyref() {
    python3 -I - "$@" <<'PY'
import json, struct, sys

M64 = (1 << 64) - 1
FNV_OFFSET = 0xCBF29CE484222325
FNV_PRIME = 0x00000100000001B3


class SplitMix64:
    def __init__(self, seed):
        self.s = seed

    def next(self):
        self.s = (self.s + 0x9E3779B97F4A7C15) & M64
        z = self.s
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M64
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M64
        return z ^ (z >> 31)

    def below(self, n):  # Lemire's multiply-and-reject
        m = self.next() * n
        if m & M64 < n:
            threshold = ((1 << 64) - n) % n
            while m & M64 < threshold:
                m = self.next() * n
        return m >> 64


def mix(h, v):
    return ((h ^ v) * FNV_PRIME) & M64


def fingerprint(words):
    h = [FNV_OFFSET, FNV_OFFSET ^ 1, FNV_OFFSET ^ 2, FNV_OFFSET ^ 3]
    n = 0
    for i, w in enumerate(words):
        h[i & 3] = ((h[i & 3] ^ w) * FNV_PRIME) & M64
        n += 1
    acc = mix(FNV_OFFSET, n)
    for lane in h:
        acc = mix(acc, lane)
    return acc


def popcount():
    rng = SplitMix64(0xCA110001)

    def brick():
        cls, height, out = rng.below(6), rng.below(9), []
        for z in range(8):
            if cls == 0:
                out.append(0)
            elif cls == 1:
                out.append(M64)
            elif cls == 2:
                a = rng.next()
                out.append(a & rng.next())
            elif cls == 3:
                out.append(rng.next())
            elif cls == 4:
                a = rng.next()
                out.append(a | rng.next())
            else:
                out.append(M64 if z < height else 0)
        return out

    a = [brick() for _ in range(1024)]
    b = [brick() for _ in range(1024)]

    def vox(m, x, y, z):  # bit x + 8y of word z; outside the brick is empty
        return 0 <= x < 8 and 0 <= y < 8 and 0 <= z < 8 and (m[z] >> (x + 8 * y)) & 1

    solid = faces = overlap = 0
    for ma, mb in zip(a, b):
        for z in range(8):
            for y in range(8):
                for x in range(8):
                    if vox(ma, x, y, z):
                        solid += 1
                        faces += (not vox(ma, x + 1, y, z)) + (not vox(ma, x, y + 1, z)) + (not vox(ma, x, y, z + 1))
                        overlap += vox(mb, x, y, z)
    return fingerprint([w for m in a + b for w in m]), solid | faces << 21 | overlap << 42


def chase(log2, seed):
    n = 1 << log2
    order = list(range(n))
    rng = SplitMix64(seed)
    for i in range(n - 1, 0, -1):  # Fisher-Yates over the visiting order
        j = rng.below(i + 1)
        order[i], order[j] = order[j], order[i]
    nxt = [0] * n
    for j in range(n):
        nxt[order[j]] = order[(j + 1) % n]
    p = order[0]
    fp = mix(fingerprint(nxt), p)
    for _ in range(1 << 16):  # walk the table itself
        p = nxt[p]
    return fp, p


def stream():
    n, mul, add = 1 << 25, 0xD1B54A32D192ED03, 0x9E3779B97F4A7C15
    fp = fingerprint((i * mul) & M64 for i in range(n))
    return fp, (mul * (n * (n - 1) // 2) + n * add) & M64  # sum of i*M + K over i < n


def rle():
    rng = SplitMix64(0xCA110005)
    s = bytearray()
    for _ in range(4096):
        z = 0
        while z < 256:
            m = 0 if rng.below(100) < 35 else 1 + rng.below(15)
            ln = min(1 + rng.below(16) if rng.below(100) < 70 else 17 + rng.below(48), 256 - z)
            if m < 8 and ln <= 16:
                s.append(m << 4 | (ln - 1))
            else:
                s += bytes([0x80 | m, ln - 1])
            z += ln
    hist, events, tokens, top_sum, p = [0] * 16, 0, 0, 0, 0
    for _col in range(4096):  # dense decode, then a scan per voxel
        column = []
        while len(column) < 256:
            t = s[p]
            m, ln, p = (t >> 4, (t & 15) + 1, p + 1) if t < 0x80 else (t & 15, s[p + 1] + 1, p + 2)
            column += [m] * ln
            tokens += 1
        assert len(column) == 256
        top = 0
        for z, m in enumerate(column):
            hist[m] += 1
            if m:
                top = z + 1
                events += z == 0 or column[z - 1] == 0
        top_sum += top
    assert p == len(s)
    h = FNV_OFFSET
    for c in hist:
        h = mix(h, c)
    return fingerprint(s), mix(mix(mix(h, events), p), top_sum), [len(s), tokens, events]


def f32(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


def f32_bits(v):
    return struct.unpack("<I", struct.pack("<f", v))[0]


def f32_kernel(length, passes, seed):
    rng = SplitMix64(seed)
    rand = lambda: f32((rng.next() >> 40) * 2.0 ** -23 - 1.0)  # exact: 24 significant bits
    x = [rand() for _ in range(length)]
    y = [rand() for _ in range(length)]
    w = [rand() for _ in range(length)]
    total = 0.0
    for p in range(passes):
        a = f32(1.0 + p / 64.0)  # exact
        acc = [0.0] * 16
        for i in range(length):  # z = a*x + y without FMA; lane i mod 16 in index order
            acc[i % 16] = f32(acc[i % 16] + f32(f32(f32(a * x[i]) + y[i]) * w[i]))
        width = 16
        while width > 1:  # lane l += lane l + width/2
            width //= 2
            for lane in range(width):
                acc[lane] = f32(acc[lane] + acc[lane + width])
        total = f32(total + acc[0])
    return fingerprint([f32_bits(v) for v in x + y + w]), f32_bits(total)


def voxel_edit():
    size, slots = 128, 1 << 13
    height = [[40 + (mix(FNV_OFFSET, (x >> 2) | ((y >> 2) << 32)) >> 59) for y in range(size)] for x in range(size)]
    world = bytearray(size ** 3)  # index x + 128 y + 128^2 z
    for x in range(size):
        for y in range(size):
            for z in range(height[x][y]):
                world[x + size * y + size * size * z] = 1
    keys, vals, masks = [M64] * slots, [0] * slots, []
    for bz in range(16):
        for by in range(16):
            for bx in range(16):
                m = []
                for lz in range(8):
                    word = 0
                    for bit in range(64):
                        if world[bx * 8 + (bit & 7) + size * (by * 8 + (bit >> 3)) + size * size * (bz * 8 + lz)]:
                            word |= 1 << bit
                    m.append(word)
                key = bx | by << 21 | bz << 42
                i = ((key * 0x9E3779B97F4A7C15) & M64) >> (64 - 13)
                while keys[i] != M64:  # linear probing
                    i = (i + 1) & (slots - 1)
                keys[i], vals[i] = key, len(masks)
                masks.append(m)
    rng = SplitMix64(0xCA110008)
    edits = []
    for i in range(16):
        c = [10 + rng.below(108), 10 + rng.below(108), 36 + rng.below(48)]
        edits.append((c, 3 + rng.below(8), i % 2 == 0))
    fp = mix(mix(fingerprint([w for m in masks for w in m]), fingerprint([k ^ (v << 32) for k, v in zip(keys, vals)])),
             fingerprint([c[0] | c[1] << 16 | c[2] << 32 | r << 48 | carve << 63 for c, r, carve in edits]))
    h, undo = FNV_OFFSET, 0
    for (cx, cy, cz), r, carve in edits:
        target, changed, bricks = 0 if carve else 1, 0, set()
        for z in range(max(cz - r, 0), min(cz + r, size - 1) + 1):
            for y in range(max(cy - r, 0), min(cy + r, size - 1) + 1):
                for x in range(max(cx - r, 0), min(cx + r, size - 1) + 1):
                    idx = x + size * y + size * size * z
                    if (x - cx) ** 2 + (y - cy) ** 2 + (z - cz) ** 2 <= r * r and world[idx] != target:
                        world[idx] = target
                        changed += 1
                        bricks.add((x >> 3, y >> 3, z >> 3))
        undo += len(bricks)  # one undo entry per changed brick and edit
        h = mix(h, changed)
    return fp, mix(h, undo)


def main(goldens_path):
    got = {}
    with open(goldens_path) as f:
        for line in f:
            g = json.loads(line)
            got[g["id"]] = (int(g["input_fingerprint"], 16), int(g["checksum"], 16), g["ok"])
    fp, first, sizes = rle()
    ref = {"cal1/popcount": popcount(), "cal1/chase-4m": chase(20, 0xCA110002),
           "cal1/chase-64m": chase(24, 0xCA110003), "cal1/stream-256m": stream(),
           "cal1/branchy-rle": (fp, first), "cal1/f32-l1": f32_kernel(1024, 64, 0xCA110006),
           "cal1/f32-l2": f32_kernel(8192, 8, 0xCA110007), "cal1/voxel-edit": voxel_edit()}
    bad = 0
    for i, (fp, first) in ref.items():
        g = got.get(i)
        ok = g is not None and g[0] == fp and g[1] == first and g[2] is True
        bad += not ok
        print(json.dumps({"id": i, "reference_input": f"{fp:#018x}", "reference_checksum": f"{first:#018x}",
                          "cal1_input": None if g is None else f"{g[0]:#018x}",
                          "cal1_checksum": None if g is None else f"{g[1]:#018x}", "match": ok}))
    print(json.dumps({"rle_stream_bytes_tokens_events": sizes}))
    if bad or sorted(got) != sorted(ref):
        print(f"gate5-cal1: reference: {bad} kernels differ from the independent reference", file=sys.stderr)
        sys.exit(1)
    print(f"gate5-cal1: reference: the inputs and first checksums of all {len(ref)} kernels equal the "
          f"independent Python reference", file=sys.stderr)


main(sys.argv[1])
PY
}

cmd_reference() {
    local tmp
    build
    tmp=$(mktemp -d)
    "$BIN" --goldens > "$tmp/goldens.jsonl"
    pyref "$tmp/goldens.jsonl"
    rm -r "$tmp"
}

cmd_wall() {
    local out=$RES/0006-cal1-wall.jsonl cpuid=$RES/0006-cal1-wall-cpuid.json pass l ids rc head
    refuse_existing "$out" "$cpuid"
    require_clean
    head=$(git rev-parse HEAD)
    build
    require_idle
    ids=$(kernel_ids)
    PENDING=("$out" "$cpuid")
    for pass in $(seq 1 "$PASSES"); do
        l=$(load1)
        le "$l" "$MAX_LOAD" || die 4 "the 1-minute load rose to $l before pass $pass; the session is discarded"
        echo "gate5-cal1: wall pass $pass of $PASSES (1-minute load $l)" >&2
        taskset -c "$PIN_CPU" "$BIN" --mode wall --invocations "$INVOCATIONS" --out "$out"
    done
    py check-wall "$out" "$ids" "$PASSES" full "$PIN_CPU" "$head" || {
        rc=$?
        die "$rc" "the session is not recorded"
    }
    taskset -c "$PIN_CPU" "$BIN" --cpuid "$cpuid" > /dev/null
    PENDING=()
    py summary "$out" > /dev/null
    echo "gate5-cal1: recorded $out and $cpuid" >&2
}

cmd_counters() {
    local icount=$RES/0006-cal1-icount.jsonl alloc=$RES/0006-cal1-alloc.jsonl tmp ids n run head
    refuse_existing "$icount" "$alloc"
    require_clean
    head=$(git rev-parse HEAD)
    build
    ids=$(kernel_ids)
    n=$(( 2 * $(echo "$ids" | tr ',' '\n' | wc -l) ))
    PENDING=("$icount" "$alloc")
    # Both runs append to the same file: the records carry the command line (also inside
    # harness.child_command), which must be identical for the run-to-run comparison.
    for run in 1 2; do
        echo "gate5-cal1: icount run $run of 2 (LL $LL, N = $ICOUNT_ITERS)" >&2
        "$BIN" --mode icount --ll "$LL" --icount-iters "$ICOUNT_ITERS" --out "$icount"
    done
    tmp=$(mktemp -d)
    head -n "$n" "$icount" > "$tmp/run1.jsonl"
    tail -n +"$((n + 1))" "$icount" > "$tmp/run2.jsonl"
    py check-icount "$tmp/run1.jsonl" "$tmp/run2.jsonl" "$ids" "$ICOUNT_ITERS" 33554432,16,64 "$head"
    rm -r "$tmp"
    "$BIN" --mode alloc --out "$alloc"
    py check-alloc "$alloc" "$ids" "$head"
    PENDING=()
    echo "gate5-cal1: recorded $icount and $alloc" >&2
}

cmd_smoke() {
    local dir=$1 ids
    # Checked before anything is created (realpath -m does not need the path to exist).
    case "$(realpath -m "$dir")/" in
    "$(realpath -m "$RES")/"*) die 2 "smoke output must not go under $RES (smoke numbers are never recorded)" ;;
    esac
    [ ! -e "$dir/smoke-wall.jsonl" ] || die 2 "$dir/smoke-wall.jsonl exists"
    mkdir -p "$dir"
    build
    ids=$(kernel_ids)
    "$BIN" --goldens > "$dir/smoke-goldens.jsonl"
    "$BIN" --cpuid "$dir/smoke-cpuid.json" > /dev/null
    echo "gate5-cal1: smoke run (reduced protocol: not a result; never record its numbers)" >&2
    taskset -c "$PIN_CPU" "$BIN" --mode wall --warmup-ms 100 --samples 5 --invocations 2 \
        --out "$dir/smoke-wall.jsonl"
    py check-wall "$dir/smoke-wall.jsonl" "$ids" 1 reduced - -
    py summary "$dir/smoke-wall.jsonl" > "$dir/smoke-summary.json"
    py selftest-factor "$dir/smoke-wall.jsonl"
    echo "gate5-cal1: smoke run ok; outputs in $dir" >&2
}

case "${1:-wall}" in
wall)
    [ $# -le 1 ] || die 2 "usage: $0 [wall]"
    cmd_wall
    ;;
counters)
    [ $# -eq 1 ] || die 2 "usage: $0 counters"
    cmd_counters
    ;;
smoke)
    [ $# -eq 2 ] || die 2 "usage: $0 smoke DIR"
    cmd_smoke "$2"
    ;;
build)
    [ $# -eq 1 ] || die 2 "usage: $0 build"
    build
    ;;
summary)
    [ $# -eq 2 ] || die 2 "usage: $0 summary WALL.jsonl"
    py summary "$2"
    ;;
factor)
    [ $# -ge 3 ] && [ $# -le 4 ] || die 2 "usage: $0 factor VM_WALL.jsonl PC_WALL.jsonl [--smoke]"
    py factor "$2" "$3" "$PASSES" "$INVOCATIONS" "${4:-}"
    ;;
reference)
    [ $# -eq 1 ] || die 2 "usage: $0 reference"
    cmd_reference
    ;;
*)
    die 2 "usage: $0 [wall|counters|smoke DIR|build|summary FILE|factor VM PC [--smoke]|reference]"
    ;;
esac
