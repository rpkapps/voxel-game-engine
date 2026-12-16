#!/usr/bin/env bash
# M0 exit gate (4) (docs/research/SYNTHESIS.md §6, M0 row): the vx-bench icount mode, with the
# cachegrind LL pinned to 9 / 16 / 32 MiB (ADR 0019 L18), has a record in docs/benchmarks.
# The record is docs/benchmarks/0005-m0-icount-ll-pins.md. Run from the repository root.
#
#   tools/m0/gate4-icount.sh run       Build the kernel benchmarks of vx-core, vx-json and
#                                      vx-image for x86-64-v3 and the gate, then measure:
#                                        1. icount, N fixed, LL 9m,16m,32m          -> run 1
#                                        2. the same again                          -> run 2
#                                        3. icount of the allocating kernels, LL 32m, with glibc's
#                                           tcache and fastbins disabled (diagnostic)
#                                        4. alloc mode (exact allocation counts)
#                                        5. wall mode, reduced protocol, output discarded (a
#                                           smoke test only: no wall number is recorded)
#                                      and finally runs `analyze`.
#   tools/m0/gate4-icount.sh analyze   Checks and tables from the JSONL files only (builds the
#                                      gate binary if needed; runs no benchmark).
#   tools/m0/gate4-icount.sh pid-check Shows why valgrind gets --vgdb=no: the instruction count of
#                                      the core bench executable's --help under cachegrind, with
#                                      --vgdb=yes (valgrind's default) and --vgdb=no, at client PIDs
#                                      of 3, 4 and 5 digits, in fresh PID namespaces (`unshare -p
#                                      -f`, needs root or user namespaces). Runs valgrind directly:
#                                      see pid_check below for why and for the record's version.
#
# Added by the independent review (docs/benchmarks/0005-m0-icount-ll-pins.md, "Independent review"):
#   tools/m0/gate4-icount.sh compare DIR   Compares a complete re-run in DIR (made with GATE4_OUT=DIR
#                                      ... run) with the committed record: record by record, every
#                                      event, and vx-bench-gate committed run 1 -> DIR run 1 without
#                                      and with --gate-misses. Reports only; exits 0 if the files exist.
#   tools/m0/gate4-icount.sh selftest  Plants single differences in copies of the committed JSONL
#                                      and checks that `analyze` fails on each (and passes the
#                                      unchanged copy); also prints the gate's verdict for each.
#                                      Runs no benchmark. Exits 1 if a planted difference is missed.
#   tools/m0/gate4-icount.sh env-check Shows that per-iteration simulated misses depend on the
#                                      command line, environment and executable path (data
#                                      addresses) while Ir does not: core/dmath/f64/exp, N = 8, LL
#                                      32m, six variants of the same binary under target/gate4-env/.
#   tools/m0/gate4-icount.sh mutation-check
#                                      Builds a mutated copy of HEAD's benchmarks (git archive, in a
#                                      temporary directory outside the repository) and checks that
#                                      (1) a +50% Ir change of core/morton/encode3 is a gate
#                                      regression, (2) a +2 Ir/iter change of the four f64 dmath
#                                      kernels is below the gate's 0.5% floor but differs exactly,
#                                      (3) unchanged kernels keep their exact Ir, and (4) a parsed
#                                      JSON object with 32 members (RandomState-keyed index) makes
#                                      json/parse differ between two runs. Exits 1 if one fails.
#
# Environment (the record used the defaults):
#   GATE4_OUT    directory of the JSONL files        default docs/benchmarks/results
#   GATE4_ITERS  icount iterations N (runs N/2N/3N)  default 8
# `run` sets VALGRIND_OPTS=--vgdb=no (valgrind reads extra options from it): with vgdb enabled,
# the client's /proc/self/maps lists /tmp/vgdb-pipe-shared-mem-vgdb-<pid>-..., which glibc's
# pthread_getattr_np parses at start-up, so the start-up instruction count can change with the
# number of digits of the PID (`pid-check`). Since 2026-12-16 vx-bench also passes --vgdb=no on
# valgrind's command line (erratum 14(a)), which takes precedence over VALGRIND_OPTS; the export
# is then redundant and stays so that `run` is the command of the record. `run` also clears
# GLIBC_TUNABLES and the MALLOC_* variables, which change glibc's allocator, except for the
# diagnostic step that sets GLIBC_TUNABLES itself. Records made since 2026-12-16 carry the values
# of VALGRIND_OPTS, GLIBC_TUNABLES and MALLOC_* in env (erratum 14(b)).
# `run` refuses to append to existing result files. Needs cargo, valgrind and jq. Linux only
# (valgrind); this script is not part of any crate's build.
set -euo pipefail

OUT=${GATE4_OUT:-docs/benchmarks/results}
N=${GATE4_ITERS:-8}
TD=target/x86-64-v3
RUN1=$OUT/0005-icount-run1.jsonl
RUN2=$OUT/0005-icount-run2.jsonl
DIAG=$OUT/0005-icount-glibc-no-tcache-fastbins.jsonl
ALLOC=$OUT/0005-alloc.jsonl
TUNABLES=glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0
GATE=$TD/release/vx-bench-gate
# The three LL pins of ADR 0019 L18 (vx-bench presets 9m, 16m, 32m).
PINS='["9437184,9,64","16777216,16,64","33554432,16,64"]'

die() {
    echo "gate4-icount: error: $*" >&2
    exit 1
}

[ -f Cargo.toml ] && [ -d crates/vx-bench ] || die "run this script from the repository root"
command -v jq > /dev/null || die "jq is required"

# RUSTFLAGS replaces the rustflags of .cargo/config.toml, so the linker flag is repeated.
build_gate() {
    RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
        cargo build --release -p vx-bench --bin vx-bench-gate --target-dir "$TD"
}

# Sets CORE, JSON and IMAGE to the bench executables (their names carry a cargo hash).
build_benches() {
    local msgs
    msgs=$(mktemp)
    RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
        cargo bench --no-run -p vx-core -p vx-json -p vx-image \
        --bench core_kernels --bench json_kernels --bench image_kernels \
        --target-dir "$TD" --message-format=json-render-diagnostics > "$msgs"
    exe() {
        jq -r --arg n "$1" \
            'select(.reason == "compiler-artifact" and .target.name == $n and .executable != null) | .executable' \
            "$msgs" | tail -n 1
    }
    CORE=$(exe core_kernels)
    JSON=$(exe json_kernels)
    IMAGE=$(exe image_kernels)
    rm -f "$msgs"
    for e in "$CORE" "$JSON" "$IMAGE"; do
        [ -x "$e" ] || die "bench executable not found (got '$e')"
    done
}

# Environment of every measurement: no allocator tuning, valgrind without vgdb (see the header).
measurement_env() {
    unset GLIBC_TUNABLES
    local v
    for v in $(env | sed -n 's/^\(MALLOC_[A-Za-z0-9_]*\)=.*/\1/p'); do
        unset "$v"
    done
    export VALGRIND_OPTS=--vgdb=no
}

run() {
    command -v valgrind > /dev/null || die "valgrind is required"
    mkdir -p "$OUT"
    for f in "$RUN1" "$RUN2" "$DIAG" "$ALLOC"; do
        [ ! -e "$f" ] || die "$f exists; move it away first (results are appended)"
    done
    measurement_env
    echo "== context"
    date -u '+%Y-%m-%dT%H:%M:%SZ'
    git rev-parse HEAD
    git status --porcelain --untracked-files=no
    uptime
    valgrind --version
    rustc -vV | sed -n '1p;/^host/p;/^LLVM/p'
    echo "N = $N"
    env | grep -E '^(VALGRIND_OPTS|GLIBC_TUNABLES|MALLOC_|LD_PRELOAD)' || true
    echo "== build"
    build_gate
    build_benches
    echo "core:  $CORE"
    echo "json:  $JSON"
    echo "image: $IMAGE"
    for exe in "$CORE" "$JSON" "$IMAGE"; do
        "$exe" --list
    done
    for run in 1 2; do
        echo "== icount run $run (load: $(cut -d' ' -f1-3 /proc/loadavg))"
        for exe in "$CORE" "$JSON" "$IMAGE"; do
            "$exe" --mode icount --icount-iters "$N" --ll 9m,16m,32m --out "$OUT/0005-icount-run$run.jsonl"
        done
    done
    echo "== icount diagnostic: GLIBC_TUNABLES=$TUNABLES (allocating kernels, LL 32m)"
    GLIBC_TUNABLES=$TUNABLES "$JSON" --mode icount --icount-iters "$N" --ll 32m --out "$DIAG"
    GLIBC_TUNABLES=$TUNABLES "$IMAGE" --mode icount --icount-iters "$N" --ll 32m --out "$DIAG"
    echo "== alloc"
    for exe in "$CORE" "$JSON" "$IMAGE"; do
        "$exe" --mode alloc --out "$ALLOC"
    done
    echo "== wall smoke test (reduced protocol, output discarded)"
    for exe in "$CORE" "$JSON" "$IMAGE"; do
        "$exe" --mode wall --warmup-ms 20 --samples 3 --invocations 1 --min-sample-ms 0 --out none --quiet
    done
    echo "wall smoke test: every benchmark completed (exit status 0)"
    analyze
}

# Markdown helpers (jq): L1 and LL misses are the sums over instruction and data events.
JQ_DEFS='
def l1($p): $p.I1mr + $p.D1mr + $p.D1mw;
def ll($p): $p.ILmr + $p.DLmr + $p.DLmw;
def order: (to_entries | group_by(.value.id) | map(min_by(.key)) | sort_by(.key) | map(.value.id));
'

analyze() {
    local fail=0
    for f in "$RUN1" "$RUN2" "$DIAG" "$ALLOC"; do
        [ -s "$f" ] || die "$f is missing or empty"
    done
    build_gate > /dev/null 2>&1 || die "cannot build vx-bench-gate"

    echo "== record counts"
    jq -s -c --arg f "$(basename "$RUN1")" '{file: $f, records: length, kernels: (map(.id) | unique | length)}' "$RUN1"
    jq -s -c --arg f "$(basename "$RUN2")" '{file: $f, records: length, kernels: (map(.id) | unique | length)}' "$RUN2"
    jq -s -c --arg f "$(basename "$DIAG")" '{file: $f, records: length}' "$DIAG"
    jq -s -c --arg f "$(basename "$ALLOC")" '{file: $f, records: length}' "$ALLOC"

    echo "== provenance checks (each icount run separately)"
    local prov f
    for f in "$RUN1" "$RUN2"; do
        prov=$(jq -s -c --argjson pins "$PINS" --arg f "$(basename "$f")" '
            {
              file: $f,
              kind_icount: all(.[]; .kind == "icount"),
              every_kernel_exactly_the_3_pins: (group_by(.id) | all(.[]; (map(.harness.cache.LL) | sort) == ($pins | sort))),
              ll_as_reported_by_cachegrind: all(.[]; (.harness.cache.LL | split(",")) as [$s, $a, $l]
                | any(.harness.cache.simulated[]; test("^LL cache: +" + $s + " B, " + $l + " B, " + $a + "-way associative$"))),
              l1_geometry: (map(.harness.cache.I1, .harness.cache.D1) | unique),
              iters: (map(.harness.iters) | unique),
              target_cpu: (map(.toolchain.target_cpu) | unique),
              debug_assertions: (map(.toolchain.debug_assertions) | unique),
              valgrind: (map(.harness.valgrind) | unique),
              git_commit: (map(.git.commit) | unique),
              git_dirty: (map(.git.dirty) | unique)
            }' "$f")
        echo "$prov"
        echo "$prov" | jq -e '.kind_icount and .every_kernel_exactly_the_3_pins and .ll_as_reported_by_cachegrind
            and .l1_geometry == ["32768,8,64"] and (.iters | length) == 1 and .target_cpu == ["x86-64-v3"]
            and .debug_assertions == [false] and (.git_commit | length) == 1 and .git_dirty == [false]' > /dev/null || {
            echo "FAIL: provenance of $f"
            fail=1
        }
    done
    if ! jq -s -e '(map(.git.commit) | unique | length) == 1 and (map(.harness.iters) | unique | length) == 1' "$RUN1" "$RUN2" > /dev/null; then
        echo "FAIL: runs 1 and 2 differ in git commit or N"
        fail=1
    fi

    echo "== run 1 vs run 2, record by record"
    local key='{id, ll: .harness.cache.LL, iters: .harness.iters, params, ir_exact: .harness.ir_exact, per_iter, per_iter_check, summary}'
    if diff <(jq -c "$key" "$RUN1" | sort) <(jq -c "$key" "$RUN2" | sort) > /dev/null; then
        echo "per-iteration values identical in all $(jq -s length "$RUN1") records (every cachegrind event in per_iter and per_iter_check, summary, ir_exact)"
    else
        echo "FAIL: per-iteration values of run 1 and run 2 differ in these records (id, LL):"
        diff <(jq -c "$key" "$RUN1" | sort) <(jq -c "$key" "$RUN2" | sort) | sed -n 's/^< //p' |
            jq -r '"  \(.id) \(.ll)"' || true
        fail=1
    fi
    local raw='{id, ll: .harness.cache.LL, counters}'
    echo "raw counter totals (every event at N, 2N and 3N): $(diff <(jq -c "$raw" "$RUN1" | sort) <(jq -c "$raw" "$RUN2" | sort) | grep -c '^<' || true) of $(jq -s length "$RUN1") records differ"

    echo "== vx-bench-gate --baseline run 1 --candidate run 2 --gate-misses"
    local g verdict
    set +e
    g=$("$GATE" --baseline "$RUN1" --candidate "$RUN2" --gate-misses)
    set -e
    echo "$g" | jq -c '{verdict, counts, failure_reasons}'
    echo "$g" | jq -c '{statuses_by_metric: ([.comparisons[] | {metric, status}] | group_by(.metric) | map({(.[0].metric): (map(.status) | unique)}) | add)}'
    verdict=$(echo "$g" | jq -r '.verdict')
    if [ "$verdict" != pass ] || ! echo "$g" | jq -e '[.comparisons[].status] | unique == ["unchanged"]' > /dev/null; then
        echo "FAIL: gate verdict $verdict or a comparison other than unchanged"
        fail=1
    fi

    echo "== across the three pins (run 1): Ir/iter and L1 misses/iter do not depend on the LL geometry"
    jq -s -c "$JQ_DEFS"'
        group_by(.id) | {
          kernels: length,
          ir_same_at_all_pins: (map(select((map(.per_iter.Ir) | unique | length) == 1)) | length),
          l1_same_at_all_pins: (map(select((map(l1(.per_iter)) | unique | length) == 1)) | length)
        }' "$RUN1"

    echo "== ir_exact (N/2N/3N linearity) per record, run 1"
    jq -s -c '{records: length, ir_exact_true: map(select(.harness.ir_exact)) | length, ir_exact_false: map(select(.harness.ir_exact | not)) | length}' "$RUN1"
    jq -s -r "$JQ_DEFS"'. as $all | order as $o | $o[] as $id | [$all[] | select(.id == $id)] as $g
        | select(any($g[]; .harness.ir_exact | not))
        | "  not exact: \($id) at \([$g[] | select(.harness.ir_exact | not) | .harness.cache.ll_preset] | join(","))  Ir/iter window N..2N \($g[0].per_iter.Ir), window 2N..3N \($g[0].per_iter_check.Ir), difference \($g[0].per_iter_check.Ir - $g[0].per_iter.Ir) (\(($g[0].per_iter_check.Ir - $g[0].per_iter.Ir) / $g[0].per_iter.Ir * 1e9 | round / 1e3) ppm)"' "$RUN1"

    echo "== miss counts: window N..2N vs window 2N..3N (run 1; per_iter vs per_iter_check)"
    jq -s -c "$JQ_DEFS"'{records: length,
        l1_equal: map(select(l1(.per_iter) == l1(.per_iter_check))) | length,
        ll_equal: map(select(ll(.per_iter) == ll(.per_iter_check))) | length}' "$RUN1"
    jq -r "$JQ_DEFS"'select(l1(.per_iter) != l1(.per_iter_check) or ll(.per_iter) != ll(.per_iter_check))
        | "  differs: \(.id) \(.harness.cache.ll_preset)  L1 \(l1(.per_iter)) vs \(l1(.per_iter_check))  LL \(ll(.per_iter)) vs \(ll(.per_iter_check))"' "$RUN1"

    echo "== Table 1: per-iteration counts, run 1 (= run 2), N = $(jq -s '.[0].harness.iters' "$RUN1")"
    echo
    echo "| kernel | Ir/iter | Ir exact (N/2N/3N) | L1 misses/iter (I1mr+D1mr+D1mw) | LL misses/iter, 9 MiB pin | LL misses/iter, 16 MiB pin | LL misses/iter, 32 MiB pin |"
    echo "|---|---|---|---|---|---|---|"
    jq -s -r "$JQ_DEFS"'. as $all | order as $o | $o[] as $id | [$all[] | select(.id == $id)] as $g
        | ($g | map({key: .harness.cache.ll_preset, value: .}) | from_entries) as $p
        | "| `\($id)` | \($p["32m"].per_iter.Ir) | \(if all($g[]; .harness.ir_exact) then "yes" elif all($g[]; .harness.ir_exact | not) then "no" else "mixed" end) | \(l1($p["32m"].per_iter)) | \(ll($p["9m"].per_iter)) | \(ll($p["16m"].per_iter)) | \(ll($p["32m"].per_iter)) |"' "$RUN1"
    echo

    echo "== Table 2: allocating kernels, LL 32 MiB: glibc defaults (run 1) vs GLIBC_TUNABLES=$TUNABLES"
    echo
    echo "| kernel | Ir/iter, defaults | Ir exact, defaults | Ir/iter, no tcache/fastbins | Ir exact, no tcache/fastbins | params.env_glibc_tunables |"
    echo "|---|---|---|---|---|---|"
    jq -s -r --slurpfile run1 "$RUN1" "$JQ_DEFS"'. as $d | order as $o | $o[] as $id
        | ($d[] | select(.id == $id)) as $t
        | ($run1[] | select(.id == $id and .harness.cache.ll_preset == "32m")) as $r
        | "| `\($id)` | \($r.per_iter.Ir) | \(if $r.harness.ir_exact then "yes" else "no" end) | \($t.per_iter.Ir) | \(if $t.harness.ir_exact then "yes" else "no" end) | `\($t.params.env_glibc_tunables)` |"' "$DIAG"
    echo

    echo "== Table 3: alloc mode (exact counts; $(jq -s '.[0].harness.iters' "$ALLOC") measured iterations after 1 warm-up)"
    echo
    echo "| kernel | allocs/iter | reallocs/iter | deallocs/iter | bytes allocated/iter | peak live bytes above start |"
    echo "|---|---|---|---|---|---|"
    jq -r '"| `\(.id)` | \(.per_iter.allocs) | \(.per_iter.reallocs) | \(.per_iter.deallocs) | \(.per_iter.bytes_allocated) | \(.counters.peak_live_bytes_above_start) |"' "$ALLOC"
    echo

    echo "== load averages and dates (1-minute load at start and end of each record)"
    for f in "$RUN1" "$RUN2" "$DIAG" "$ALLOC"; do
        jq -s -c --arg f "$(basename "$f")" '{file: $f, load_1min: ([.[].env.load_start[0], .[].env.load_end[0]] | [min, max]), first: (map(.date_utc) | min), last: (map(.date_utc) | max), machine_cpu: (map(.machine.cpu) | unique)}' "$f"
    done

    if [ "$fail" -ne 0 ]; then
        die "one or more checks failed (see FAIL above)"
    fi
    echo "== all checks passed"
}

# Valgrind's instruction count of one fixed start-up path (the core bench executable's --help:
# the Rust runtime's start-up, which calls glibc's pthread_getattr_np, then argument parsing) at
# client PIDs of 3, 4 and 5 digits: each in a fresh PID namespace, after starting 120, 1100 or
# 10100 short processes there, with --vgdb=yes (valgrind's default) and --vgdb=no. The version
# whose output B-0005 quotes measured core/dmath/f32/exp through vx-bench with VALGRIND_OPTS set
# to "" or --vgdb=no. vx-bench now passes --vgdb=no itself (erratum 14(a)), which takes
# precedence over VALGRIND_OPTS, so that version would show --vgdb=no twice; this one runs
# valgrind directly, and its totals are whole-program counts, not comparable with B-0005's N.Ir.
pid_check() {
    command -v valgrind > /dev/null || die "valgrind is required"
    command -v unshare > /dev/null || die "unshare is required"
    unshare -p -f true 2> /dev/null || die "cannot create a PID namespace (needs root or user namespaces)"
    measurement_env
    unset VALGRIND_OPTS
    build_benches > /dev/null
    echo "binary: $CORE --help"
    local vgdb n
    for vgdb in yes no; do
        for n in 120 1100 10100; do
            # stderr (valgrind's summary) into the pipe, the usage text on stdout discarded.
            unshare -p -f sh -c '
                i=0; while [ "$i" -lt "$1" ]; do /bin/true; i=$((i + 1)); done
                valgrind --vgdb="$3" --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null \
                    "$2" --help 2>&1 > /dev/null' sh "$n" "$CORE" "$vgdb" |
                sed -n "s/^==[0-9]*== I *refs: *\(.*\)\$/--vgdb=$vgdb, $n processes started first: I refs \1/p"
        done
    done
}

# Prints how many records of icount files $1 and $2 (matched by id and LL) agree, per metric.
record_agreement() {
    jq -n -c --slurpfile a "$1" --slurpfile b "$2" --arg a_name "$3" --arg b_name "$4" "$JQ_DEFS"'
        ($a | map({key: "\(.id) \(.harness.cache.LL)", value: .}) | from_entries) as $A
        | ($b | map({key: "\(.id) \(.harness.cache.LL)", value: .}) | from_entries) as $B
        | [$A | keys[] | select($B[.] != null)] as $k
        | {a: $a_name, b: $b_name, matched_records: ($k | length),
           every_event_identical: ([$k[] | select($A[.].per_iter == $B[.].per_iter and $A[.].per_iter_check == $B[.].per_iter_check)] | length),
           ir_identical: ([$k[] | select($A[.].per_iter.Ir == $B[.].per_iter.Ir and $A[.].per_iter_check.Ir == $B[.].per_iter_check.Ir)] | length),
           l1_misses_identical: ([$k[] | select(l1($A[.].per_iter) == l1($B[.].per_iter) and l1($A[.].per_iter_check) == l1($B[.].per_iter_check))] | length),
           ll_misses_identical: ([$k[] | select(ll($A[.].per_iter) == ll($B[.].per_iter) and ll($A[.].per_iter_check) == ll($B[.].per_iter_check))] | length),
           raw_counters_identical: ([$k[] | select($A[.].counters == $B[.].counters)] | length)}'
}

# Gate run: prints the verdict, the comparisons that are not `unchanged` (one line per distinct
# comparison, with the number of pins it occurs at) and the largest |ratio - 1| per metric.
gate_report() {
    local g status
    set +e
    g=$("$GATE" "$@")
    status=$?
    set -e
    echo "exit status $status"
    echo "$g" | jq -c '{verdict, counts: (.counts | with_entries(select(.value > 0))), failure_reasons}'
    echo "$g" | jq -c '.comparisons[] | select(.status != "unchanged") | {id, metric, gating, status, base, cand}' | sort | uniq -c
    echo "$g" | jq -c '{largest_abs_ratio_minus_1: ([.comparisons[] | select(.ratio != null) | {metric, d: ((.ratio - 1) | fabs)}]
        | group_by(.metric) | map({(.[0].metric): (map(.d) | max)}) | add)}'
}

compare() {
    local dir=${1:-}
    [ -n "$dir" ] || die "usage: tools/m0/gate4-icount.sh compare DIR"
    local c1=$dir/0005-icount-run1.jsonl c2=$dir/0005-icount-run2.jsonl f
    for f in "$RUN1" "$c1" "$c2"; do
        [ -s "$f" ] || die "$f is missing or empty"
    done
    build_gate > /dev/null 2>&1 || die "cannot build vx-bench-gate"
    echo "== re-run: $dir"
    jq -s -c '{records: length, git_commit: (map(.git.commit) | unique), git_dirty: (map(.git.dirty) | unique),
        iters: (map(.harness.iters) | unique), exe: (map(.harness.exe) | unique), first: (map(.date_utc) | min),
        last: (map(.date_utc) | max)}' "$c1" "$c2"
    echo "== record by record (all 9 events of per_iter and per_iter_check)"
    record_agreement "$c1" "$c2" "re-run run 1" "re-run run 2"
    record_agreement "$RUN1" "$c1" "committed run 1" "re-run run 1"
    echo "== kernels that differ, committed run 1 -> re-run run 1 (Ir and L1 misses at the 32m pin, LL misses at every pin)"
    jq -n -r --slurpfile a "$RUN1" --slurpfile b "$c1" "$JQ_DEFS"'
        def at($r; $id; $p): first($r[] | select(.id == $id and .harness.cache.ll_preset == $p));
        def ppm($x; $y): "\((($y - $x) / $x * 1e9 | round) / 1e3) ppm";
        def pct($x; $y): if $x == 0 then "from 0" else "\((($y / $x - 1) * 1e5 | round) / 1e3)%" end;
        $a | order | .[] as $id
        | at($a; $id; "32m") as $x | at($b; $id; "32m") as $y
        | [ (if $x.per_iter.Ir != $y.per_iter.Ir then "Ir \($x.per_iter.Ir) -> \($y.per_iter.Ir) (\(ppm($x.per_iter.Ir; $y.per_iter.Ir)))" else empty end),
            (if l1($x.per_iter) != l1($y.per_iter) then "L1 \(l1($x.per_iter)) -> \(l1($y.per_iter)) (\(pct(l1($x.per_iter); l1($y.per_iter))))" else empty end),
            (("9m", "16m", "32m") as $p | at($a; $id; $p) as $u | at($b; $id; $p) as $v
              | if ll($u.per_iter) != ll($v.per_iter) then "LL \($p) \(ll($u.per_iter)) -> \(ll($v.per_iter))" else empty end) ]
        | select(length > 0) | "  \($id): \(join("; "))"'
    echo "== vx-bench-gate --baseline committed run 1 --candidate re-run run 1 (Ir gates; misses informational)"
    gate_report --baseline "$RUN1" --candidate "$c1"
    echo "== vx-bench-gate --baseline committed run 1 --candidate re-run run 1 --gate-misses"
    gate_report --baseline "$RUN1" --candidate "$c1" --gate-misses
}

# One planted difference per case: name | file (run1 or run2) | jq filter over the slurped records.
SELFTEST_CASES=(
    'control: no change|run2|.'
    'Ir/iter +1 (core/rng/u64, 32m)|run2|map(if .id == "core/rng/u64" and .harness.cache.ll_preset == "32m" then .per_iter.Ir += 1 else . end)'
    'Ir/iter +1% (core/rng/u64, 32m)|run2|map(if .id == "core/rng/u64" and .harness.cache.ll_preset == "32m" then .per_iter.Ir *= 1.01 else . end)'
    'LL misses 0 -> 0.125 (core/xxh64/4MiB, 9m)|run2|map(if .id == "core/xxh64/4MiB" and .harness.cache.ll_preset == "9m" then .per_iter.DLmr = 0.125 else . end)'
    'per_iter_check.D1mr +1 only (core/pool/churn, 16m)|run2|map(if .id == "core/pool/churn" and .harness.cache.ll_preset == "16m" then .per_iter_check.D1mr += 1 else . end)'
    'record missing (png/decode/level6, 16m)|run2|map(select((.id == "png/decode/level6" and .harness.cache.ll_preset == "16m") | not))'
    'git dirty in one record|run1|.[5].git.dirty = true'
    'a 9m record relabelled with the 32m pin (core/rng/f32)|run1|map(if .id == "core/rng/f32" and .harness.cache.ll_preset == "9m" then .harness.cache.LL = "33554432,16,64" else . end)'
    'LL geometry reported by cachegrind differs from the pin (core/dmath/f32/ln, 16m)|run1|map(if .id == "core/dmath/f32/ln" and .harness.cache.ll_preset == "16m" then .harness.cache.simulated[2] = "LL cache:         16777216 B, 64 B, 8-way associative" else . end)'
    'N = 16 in one record (core/dmath/f64/sin, 32m)|run2|map(if .id == "core/dmath/f64/sin" and .harness.cache.ll_preset == "32m" then .harness.iters = 16 else . end)'
    'ir_exact flipped (core/morton/decode3, 9m)|run2|map(if .id == "core/morton/decode3" and .harness.cache.ll_preset == "9m" then .harness.ir_exact = false else . end)'
)

selftest() {
    local tmp
    tmp=$(mktemp -d)
    trap "rm -rf '$tmp'" EXIT
    build_gate > /dev/null 2>&1 || die "cannot build vx-bench-gate"
    local i=0 missed=0 c name which filter d a want gs g
    for c in "${SELFTEST_CASES[@]}"; do
        IFS='|' read -r name which filter <<< "$c"
        i=$((i + 1))
        d=$tmp/case$i
        mkdir -p "$d"
        cp "$RUN1" "$RUN2" "$DIAG" "$ALLOC" "$d"/
        jq -s -c "$filter" "$OUT/0005-icount-$which.jsonl" | jq -c '.[]' > "$d/0005-icount-$which.jsonl"
        set +e
        GATE4_OUT=$d "$0" analyze > "$d/analyze.log" 2>&1
        a=$?
        g=$("$GATE" --baseline "$d/0005-icount-run1.jsonl" --candidate "$d/0005-icount-run2.jsonl" --gate-misses)
        gs=$?
        set -e
        want=1
        [ "$i" -ne 1 ] || want=0
        echo "== case $i: $name"
        echo "   analyze: exit $a (expected $want)"
        grep -E '^(FAIL|  [a-z]+/[^ ]+ [0-9])' "$d/analyze.log" | sed 's/^/     /' || true
        echo "   gate run 1 vs run 2 --gate-misses: exit $gs $(echo "$g" | jq -c '{verdict, counts: (.counts | with_entries(select(.value > 0)))}')"
        if [ "$a" -ne "$want" ]; then
            echo "   NOT DETECTED"
            missed=1
        fi
    done
    [ "$missed" -eq 0 ] || die "analyze missed a planted difference (or failed the control)"
    echo "== selftest passed: analyze passed the unchanged copy and failed each of the $((i - 1)) planted differences"
}

env_check() {
    command -v valgrind > /dev/null || die "valgrind is required"
    measurement_env
    build_benches > /dev/null
    local d=$PWD/target/gate4-env k=core/dmath/f64/exp
    rm -rf "$d"
    mkdir -p "$d/cwd"
    cp "$CORE" "$d/ck"
    local -a args=(--mode icount --icount-iters 8 --ll 32m --quiet)
    show() {
        jq -r --arg c "$1" '"\($c): Ir/iter \(.per_iter.Ir), L1 misses/iter \(.per_iter.I1mr + .per_iter.D1mr + .per_iter.D1mw) (window 2N..3N: \(.per_iter_check.I1mr + .per_iter_check.D1mr + .per_iter_check.D1mw)), N.Ir \(.counters["N.Ir"])"' "$2"
    }
    echo "binary: $CORE ($k)"
    "$CORE" "${args[@]}" --out "$d/a.jsonl" "$k"
    show "baseline                                   " "$d/a.jsonl"
    "$CORE" "${args[@]}" --out "$d/b.jsonl" "$k"
    show "baseline again (output name of equal length)" "$d/b.jsonl"
    "$CORE" "${args[@]}" --out "$d/output-file-name-longer-by-32-bytes.jsonl" "$k"
    show "--out path 32 bytes longer                 " "$d/output-file-name-longer-by-32-bytes.jsonl"
    VX_GATE4_PAD=$(printf '%500s' '' | tr ' ' p) "$CORE" "${args[@]}" --out "$d/c.jsonl" "$k"
    show "one more 500-byte environment variable     " "$d/c.jsonl"
    (cd "$d/cwd" && "$CORE" "${args[@]}" --out "$d/d.jsonl" "$k")
    show "other working directory (and PWD)          " "$d/d.jsonl"
    "$d/ck" "${args[@]}" --out "$d/e.jsonl" "$k"
    show "the same executable copied to a short path " "$d/e.jsonl"
}

mutation_check() {
    command -v valgrind > /dev/null || die "valgrind is required"
    command -v perl > /dev/null || die "perl is required"
    measurement_env
    build_gate > /dev/null 2>&1 || die "cannot build vx-bench-gate"
    local gate run1 tmp
    gate=$(realpath "$GATE")
    run1=$(realpath "$RUN1")
    tmp=$(mktemp -d "${TMPDIR:-/tmp}/vx-gate4-mutation.XXXXXX")
    trap "rm -rf '$tmp'" EXIT
    # Outside any repository, so the mutated records carry git commit null, not HEAD's.
    ! git -C "$tmp" rev-parse --git-dir > /dev/null 2>&1 || die "$tmp is inside a git repository"
    git archive HEAD | tar -x -C "$tmp"
    local cs=crates/vx-core/benches/core_kernels.rs js=crates/vx-json/benches/json_kernels.rs
    # (1) core/morton/encode3: one more pass over the keys (its params are unchanged, so the gate
    #     matches it with the committed record).
    perl -0777 -pi -e 's/(r\.bench\("core\/morton\/encode3".*?for _ in 0\.\.PASSES)( \{)/${1} + 1${2}/s or die "mutation 1 not applied\n"' "$tmp/$cs"
    # (2) the four f64 dmath kernels: an extra `^ black_box(1)` per iteration.
    perl -0777 -pi -e 's/(let mut acc = 0u64;\n\s*for &x in black_box\(&xs\) \{\n\s*acc = acc\.wrapping_add\(f\(x\)\.to_bits\(\)\);\n\s*\}\n\s*)acc\n/${1}acc ^ black_box(1u64)\n/ or die "mutation 2 not applied\n"' "$tmp/$cs"
    # (4) the JSON document's top-level object gets 24 more members (32 > INDEX_THRESHOLD = 8).
    perl -0777 -pi -e 's/\n(\s*)(let text = vx_json::to_string\(&doc\)\.expect\("finite document"\);)/\n${1}let mut doc = doc;\n${1}if let Value::Object(m) = &mut doc {\n${1}    for i in 0..24u64 {\n${1}        m.insert(&format!("extra_member_{i}"), Value::from(i));\n${1}    }\n${1}}\n${1}${2}/ or die "mutation 4 not applied\n"' "$tmp/$js"
    echo "== mutations (diff against HEAD)"
    diff -u <(git show "HEAD:$cs") "$tmp/$cs" | sed -n '3,$p' || true
    diff -u <(git show "HEAD:$js") "$tmp/$js" | sed -n '3,$p' || true
    echo "== build (x86-64-v3, own target directory)"
    (cd "$tmp" && RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
        cargo bench --no-run -p vx-core -p vx-json --bench core_kernels --bench json_kernels \
        --target-dir "$tmp/target" --message-format=json-render-diagnostics > "$tmp/msgs")
    local core json
    core=$(jq -r 'select(.reason == "compiler-artifact" and .target.name == "core_kernels" and .executable != null) | .executable' "$tmp/msgs" | tail -n 1)
    json=$(jq -r 'select(.reason == "compiler-artifact" and .target.name == "json_kernels" and .executable != null) | .executable' "$tmp/msgs" | tail -n 1)
    [ -x "$core" ] && [ -x "$json" ] || die "mutated bench executables not found"
    echo "== icount N = $N (working directory $tmp)"
    (cd "$tmp" && "$core" --mode icount --icount-iters "$N" --ll 9m,16m,32m --quiet --out "$tmp/core.jsonl" \
        core/dmath/f64 core/morton core/rng/u64)
    local run
    for run in 1 2; do
        (cd "$tmp" && "$json" --mode icount --icount-iters "$N" --ll 32m --quiet --out "$tmp/json-run$run.jsonl" json/parse)
    done
    echo "== committed run 1 -> mutated (Ir/iter at each pin; exact difference; gate status of Ir)"
    local g fail=0
    set +e
    g=$("$gate" --baseline "$run1" --candidate "$tmp/core.jsonl" --allow-missing)
    set -e
    echo "gate (Ir gates; --allow-missing because the candidate is a subset): $(echo "$g" | jq -c '{verdict, counts: (.counts | with_entries(select(.value > 0))), failure_reasons}')"
    local table
    table=$(jq -n -c --slurpfile a "$run1" --slurpfile b "$tmp/core.jsonl" --argjson g "$g" '
        $b[] as $y | first($a[] | select(.id == $y.id and .harness.cache.LL == $y.harness.cache.LL)) as $x
        | {id: $y.id, pin: $y.harness.cache.ll_preset, committed: $x.per_iter.Ir, mutated: $y.per_iter.Ir,
           difference: ($y.per_iter.Ir - $x.per_iter.Ir), mutated_ir_exact: $y.harness.ir_exact,
           gate_ir: ([$g.comparisons[] | select(.id == $y.id and .metric == "Ir") | .status] | unique)}')
    echo "$table"
    echo "$table" | jq -s -e 'map(select(.id == "core/morton/encode3")) | length == 3 and all(.[]; .gate_ir == ["regression"])' > /dev/null || {
        echo "FAIL: (1) the +50% change of core/morton/encode3 is not a gate regression at every pin"
        fail=1
    }
    echo "$table" | jq -s -e 'map(select(.id | startswith("core/dmath/f64/"))) | length == 12
        and all(.[]; .difference > 0 and .difference < 0.005 * .committed and .gate_ir == ["unchanged"])' > /dev/null || {
        echo "FAIL: (2) the small change of the f64 dmath kernels is not an exact difference below the gate floor"
        fail=1
    }
    echo "$table" | jq -s -e 'map(select(.id == "core/morton/decode3" or .id == "core/rng/u64")) | length == 6
        and all(.[]; .difference == 0)' > /dev/null || {
        echo "FAIL: (3) an unchanged kernel changed its Ir"
        fail=1
    }
    echo "== json/parse with a 32-member top-level object, two runs (LL 32m)"
    jq -c '{run: input_filename | sub(".*/"; ""), ir_exact: .harness.ir_exact, per_iter_Ir: .per_iter.Ir, per_iter_check_Ir: .per_iter_check.Ir}' \
        "$tmp/json-run1.jsonl" "$tmp/json-run2.jsonl"
    jq -n -e --slurpfile a "$tmp/json-run1.jsonl" --slurpfile b "$tmp/json-run2.jsonl" '$a[0].per_iter.Ir != $b[0].per_iter.Ir' > /dev/null || {
        echo "FAIL: (4) the RandomState-indexed document gave the same Ir/iter in both runs"
        fail=1
    }
    [ "$fail" -eq 0 ] || die "mutation check failed"
    echo "== mutation check passed"
}

case "${1:-}" in
    run) run ;;
    analyze) analyze ;;
    pid-check) pid_check ;;
    compare) compare "${2:-}" ;;
    selftest) selftest ;;
    env-check) env_check ;;
    mutation-check) mutation_check ;;
    *)
        echo "usage: tools/m0/gate4-icount.sh run|analyze|pid-check|compare DIR|selftest|env-check|mutation-check" >&2
        exit 2
        ;;
esac
