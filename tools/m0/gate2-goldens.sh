#!/usr/bin/env bash
# M0 exit gate 2 (docs/research/SYNTHESIS.md §6, ADR 0002 §7, ADR 0019 L20): the dmath, RNG and
# hash goldens are exact across the x86-64-v3 and AVX-512 builds.
#
# Record and exact command: docs/benchmarks/0003-m0-cross-build-goldens.md.
#
# For every build variant (separate --target-dir each, under $GATE2_OUT):
#   1. cargo test -p vx-core (all tests and doctests; ignored tests included except the timing
#      helpers and the exhaustive sweep), test counts parsed from the log;
#   2. the exhaustive f32 sweep (dmath::tests::exhaustive_f32_unary, all 2^32 inputs of 11
#      functions against glibc) in the variants listed in $GATE2_EXHAUSTIVE;
#   3. the golden-table printer (dmath::tests::print_golden_vectors), output compared with (a);
#   4. the golden dump (crates/vx-core/examples/golden_dump.rs), compared byte for byte with (a);
#   5. objdump -d of the dump binary and of the vx-core unit-test binary: instructions, VEX, EVEX
#      (zmm, k-mask, xmm/ymm/zmm16-31) and FMA (vfmadd*/vfmsub*/vfnmadd*/vfnmsub*) counts, per
#      function group (vx_core, the example, other); the libraries the dump binary needs, and the
#      libm functions it imports or defines (objdump -T, objdump -t);
#   6. supplementary, not part of the gate-2 verdict: the pinned-value and determinism tests of
#      vx-image, vx-wav and vx-jobs ($SUPP_FILTERS below).
#
# Variants: a x86-64-v3 release (.cargo/config.toml, the baseline), b x86-64-v3 debug,
# c x86-64-v4 (AVX-512) release, d native release, e baseline x86-64 release, and x, a negative
# control: x86-64-v3 release with -C llvm-args=-fp-contract=fast, which makes LLVM fuse a * b + c
# into FMA. The control must be DETECTED (dump differs, FMA counted); it is not part of the gate.
#
# Gate 2 passes iff every variant a-e passes its tests (and the exhaustive sweep where run),
# the dumps and golden tables are byte-identical to (a) (and the table printer exits 0), the
# instruction counts (of a non-empty disassembly) show that c and d contain EVEX (AVX-512) code and
# a and b none, and e no VEX/EVEX code, in vx-core (dump and unit-test binaries) and the example,
# no variant has an FMA instruction anywhere in either binary, the dump binary neither imports nor
# defines a libm function, and the control is detected. The verdict is "pass" only if,
# in addition, every gate variant ran, the sweep ran in (a) and (c), and HEAD was the same clean
# commit at the start and at the end of the run; otherwise it is "incomplete" (or "fail").
#
# bash with pipefail (ADR 0004 §9): a command that fails inside a pipeline aborts the run instead
# of feeding empty input to the next stage (an empty disassembly would count 0 FMA and 0 EVEX
# instructions and satisfy the "none" checks vacuously).
#
# Usage, from the repository root (Linux x86-64 with AVX-512 for c and d; bash, objdump, jq, awk):
#   tools/m0/gate2-goldens.sh > summary.json      # JSON summary on stdout, progress on stderr
# Environment:
#   GATE2_OUT        output directory (default target/gate2): <v>/ cargo target dirs, run/ logs
#   GATE2_EXHAUSTIVE variants that also run the exhaustive sweep (default "a c"; "" for none)
#   GATE2_VARIANTS   variants to run (default "a b c d e x"); a subset gives verdict "incomplete"
# Exit status: 0 verdict "pass", 1 "fail", 3 "incomplete" (the summary is on stdout); 2 usage or
# environment error, before anything is built; 4 the run stopped before its verdict (a command
# that failed under set -e, such as a build, objdump or jq, or a missing unit-test binary). An EXIT
# trap maps every early stop other than a usage error to 4, so 1 and 3 always mean a verdict,
# although they are also the statuses of failing commands (jq exits 3 on a filter error). Until
# 2026-12-16 the script exited 0 whatever the verdict (B-0003 review finding R9), and an early
# stop exited with the failing command's status; the summary itself did not change.
# tools/m0/gate2-goldens-selftest.sh checks the exit status on stubbed runs (no build, seconds).
set -euo pipefail

# finished: "verdict" once the exit status follows the verdict, "usage" for a usage or
# environment error (exit 2); otherwise any non-zero exit becomes 4.
finished=no
trap 'status=$?; if [ "$finished" = no ] && [ "$status" -ne 0 ]; then exit 4; fi' EXIT
usage_error() {
    echo "gate2: $*" >&2
    finished=usage
    exit 2
}

if [ ! -f Cargo.toml ] || [ ! -f crates/vx-core/examples/golden_dump.rs ]; then
    usage_error "run from the repository root"
fi
for tool in cargo rustc objdump jq awk sha256sum cmp git; do
    command -v "$tool" > /dev/null || usage_error "$tool not found"
done

OUT=${GATE2_OUT:-target/gate2}
EXHAUSTIVE=${GATE2_EXHAUSTIVE-a c}
VARIANTS=${GATE2_VARIANTS:-a b c d e x}
for v in $VARIANTS; do
    case $v in
        a | b | c | d | e | x) ;;
        *) usage_error "unknown variant $v in GATE2_VARIANTS (a b c d e x)" ;;
    esac
done
RUN=$OUT/run
rm -rf "$RUN" # outputs of an earlier run must not enter this summary
mkdir -p "$RUN"

# Flags from the environment would replace .cargo/config.toml (the baseline of a and b).
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS
unset CARGO_BUILD_TARGET # the binaries are looked up under <target-dir>/<profile>/
for name in $(compgen -e); do
    case $name in
        CARGO_PROFILE_*) usage_error "unset $name: it would change the profiles of the variants" ;;
    esac
done
LLD="-C link-arg=-fuse-ld=lld" # as in .cargo/config.toml, so only the target CPU differs
# Other crates' pinned values (CRC/Adler known answers, decode fixtures with CRCs, the DEFLATE
# empty-input bytes, the WAVE header bytes, SplitMix64/dither reference values) and in-run
# determinism tests (encoder output, vx-jobs reductions across worker counts and schedules).
SUPP_FILTERS="known_vectors empty_input_matches_zlib_encoding compression_is_deterministic \
manifest_fixtures_decode_as_expected malformed_fixtures_fail_for_the_intended_reason encoding_is_deterministic \
splitmix_reference_values dither_sequence_matches_documentation tpdf_dither_is_deterministic \
canonical_16_bit_stereo_header writer_is_deterministic determinism::"

log() { echo "gate2: $*" >&2; }

# grep that succeeds when nothing matches (exit 1) but still fails on errors (exit 2), for
# pipelines under pipefail.
grep0() { grep "$@" || [ $? -eq 1 ]; }

variant_flags() {
    case $1 in
        a | b) echo "" ;;
        c) echo "-C target-cpu=x86-64-v4 $LLD" ;;
        d) echo "-C target-cpu=native $LLD" ;;
        e) echo "-C target-cpu=x86-64 $LLD" ;;
        x) echo "-C target-cpu=x86-64-v3 $LLD -C llvm-args=-fp-contract=fast" ;;
        *) echo "gate2: unknown variant $1" >&2; exit 2 ;;
    esac
}

variant_desc() {
    case $1 in
        a) echo "x86-64-v3 release (.cargo/config.toml baseline)" ;;
        b) echo "x86-64-v3 debug (dev profile, opt-level 1, debug assertions)" ;;
        c) echo "x86-64-v4 release (AVX-512)" ;;
        d) echo "native release (this host's CPU)" ;;
        e) echo "x86-64 release (baseline ISA: SSE2, no SSE4.1/POPCNT/AVX)" ;;
        x) echo "negative control: x86-64-v3 release with forced FMA contraction (must be detected)" ;;
    esac
}

# cargo with the variant's flags: config.toml for an empty flag string, RUSTFLAGS otherwise.
vcargo() {
    flags=$1
    shift
    if [ -z "$flags" ]; then
        cargo "$@"
    else
        RUSTFLAGS="$flags" cargo "$@"
    fi
}

# JSON counts from libtest's "test result:" lines (one per test binary).
test_counts() {
    awk '/^test result:/ {
        n++
        for (i = 1; i < NF; i++) {
            k = $(i + 1); sub(/;$/, "", k)
            if (k == "passed") p += $i
            if (k == "failed") f += $i
            if (k == "ignored") ig += $i
            if (k == "filtered") fo += $i
        }
    }
    END { printf "{\"binaries\":%d,\"passed\":%d,\"failed\":%d,\"ignored\":%d,\"filtered_out\":%d}\n", n, p, f, ig, fo }' "$1"
}

# Instruction counts of `objdump -d -C` output per function group (JSON).
insn_counts() {
    objdump -d -C --insn-width=15 "$1" | awk '
    function esc(s) { gsub(/\\/, "\\\\", s); gsub(/"/, "\\\"", s); return s }
    /^[0-9a-f]+ <.*>:$/ {
        fn = $0; sub(/^[0-9a-f]+ </, "", fn); sub(/>:$/, "", fn)
        grp = (fn ~ /vx_core/) ? "vx_core" : ((fn ~ /golden_dump/) ? "example" : "other")
        next
    }
    /^ *[0-9a-f]+:\t/ {
        n = split($0, f, "\t")
        if (n < 3 || f[3] == "") next
        split(f[2], b, " ")
        i = 1
        while (b[i] ~ /^(26|2e|36|3e|64|65|67)$/) i++
        ins = f[3]; mn = ins; sub(/^[ \t]+/, "", mn); split(mn, m, /[ \t]/); mn = m[1]
        insns[grp]++
        if (b[i] == "c4" || b[i] == "c5") vex[grp]++
        if (b[i] == "62") { evex[grp]++; if (grp != "other") evmn[mn]++ }
        if (ins ~ /%zmm/) zmm[grp]++
        if (ins ~ /%k[0-7]/) kmask[grp]++
        if (ins ~ /%[xyz]mm(1[6-9]|2[0-9]|3[01])/) hireg[grp]++
        if (mn ~ /^vfn?m(add|sub|addsub|subadd)/) { fma[grp]++; fmafn[fn]++ }
    }
    END {
        printf "{"
        ng = split("vx_core example other", g, " ")
        for (j = 1; j <= ng; j++) {
            k = g[j]
            printf "\"%s\":{\"insns\":%d,\"vex\":%d,\"evex\":%d,\"zmm\":%d,\"kmask\":%d,\"reg16_31\":%d,\"fma\":%d},", \
                k, insns[k], vex[k], evex[k], zmm[k], kmask[k], hireg[k], fma[k]
        }
        printf "\"evex_mnemonics_vx_core_and_example\":{"
        sep = ""
        for (k in evmn) { printf "%s\"%s\":%d", sep, esc(k), evmn[k]; sep = "," }
        printf "},\"fma_functions\":{"
        sep = ""
        for (k in fmafn) { printf "%s\"%s\":%d", sep, esc(k), fmafn[k]; sep = "," }
        printf "}}\n"
    }' | jq -c '.evex_mnemonics_vx_core_and_example |= (to_entries | sort_by(-.value, .key) | from_entries)
               | .fma_functions |= (to_entries | sort_by(-.value, .key) | .[:20] | from_entries)'
}

json_lines() { jq -R -s -c 'split("\n") | map(select(length > 0))'; }

START_LOAD=$(cut -d' ' -f1-3 /proc/loadavg)
# Provenance at the start and at the end: the builds read the tree during the whole run.
START_COMMIT=$(git rev-parse HEAD)
START_DIRTY=false
[ -z "$(git status --porcelain)" ] || START_DIRTY=true
START_DATE=$(date -u +%Y-%m-%dT%H:%M:%SZ)

for v in $VARIANTS; do
    flags=$(variant_flags "$v")
    td=$OUT/$v
    case $v in
        b) prof=""; profdir=debug ;;
        *) prof="--release"; profdir=release ;;
    esac
    vload=$(cut -d' ' -f1 /proc/loadavg)
    log "variant $v: $(variant_desc "$v"); RUSTFLAGS=${flags:-(unset: .cargo/config.toml)}; load $vload"

    # 1. Full vx-core test suite (+ ignored tests except timing helpers and the exhaustive sweep).
    log "variant $v: cargo test -p vx-core"
    if vcargo "$flags" test --locked --no-fail-fast -p vx-core $prof --target-dir "$td" \
        -- --include-ignored --skip timing_ --skip exhaustive_f32_unary > "$RUN/$v.test.log" 2>&1; then
        test_exit=0
    else
        test_exit=$?
    fi
    counts=$(test_counts "$RUN/$v.test.log")
    failed_tests=$(grep0 -E '^test .* \.\.\. FAILED$' "$RUN/$v.test.log" | sed 's/^test //; s/ \.\.\. FAILED$//' | sort | json_lines)

    # 2. Exhaustive f32 sweep (release variants listed in GATE2_EXHAUSTIVE).
    ex_json=null
    for e in $EXHAUSTIVE; do
        if [ "$e" = "$v" ] && [ "$profdir" = release ]; then
            log "variant $v: exhaustive f32 sweep (all 2^32 inputs x 11 functions)"
            if vcargo "$flags" test --locked -p vx-core --release --lib --target-dir "$td" \
                -- --ignored --exact dmath::tests::exhaustive_f32_unary --nocapture > "$RUN/$v.exhaustive.log" 2>&1; then
                ex_exit=0
            else
                ex_exit=$?
            fi
            # Drop the trailing wall time of each line (not a result; ADR 0004 §5).
            ex_lines=$(grep0 '^exhaustive f32' "$RUN/$v.exhaustive.log" | sed 's/; [0-9.]*s$//' | json_lines)
            ex_json=$(jq -n -c --argjson exit "$ex_exit" --argjson lines "$ex_lines" '{exit: $exit, lines: $lines}')
        fi
    done

    # 3. Golden-table printer output (its exit status is a gate criterion too).
    if vcargo "$flags" test --locked -p vx-core $prof --lib --target-dir "$td" \
        -- --ignored --exact dmath::tests::print_golden_vectors --nocapture > "$RUN/$v.golden-tables.log" 2>&1; then
        tables_exit=0
    else
        tables_exit=$?
    fi
    grep0 -E '^(\("|(pow|atan2)(64|32): |digest(64|32|2) )' "$RUN/$v.golden-tables.log" > "$RUN/$v.golden-tables.txt"

    # 6 (run here, while the variant's dependencies are fresh). Supplementary crates.
    log "variant $v: supplementary vx-image, vx-wav, vx-jobs determinism tests"
    # shellcheck disable=SC2086 # SUPP_FILTERS is a list of test-name filters
    if vcargo "$flags" test --locked --no-fail-fast -p vx-image -p vx-wav -p vx-jobs $prof --target-dir "$td" \
        -- $SUPP_FILTERS > "$RUN/$v.supplementary.log" 2>&1; then
        supp_exit=0
    else
        supp_exit=$?
    fi
    supp_counts=$(test_counts "$RUN/$v.supplementary.log")
    supp_failed=$(grep0 -E '^test .* \.\.\. FAILED$' "$RUN/$v.supplementary.log" | sed 's/^test //; s/ \.\.\. FAILED$//' | sort | json_lines)
    supp_names=$(grep0 -E '^test .* \.\.\. ok$' "$RUN/$v.supplementary.log" | sed 's/^test //; s/ \.\.\. ok$//' | sort | json_lines)

    # 4. Golden dump.
    log "variant $v: golden dump"
    vcargo "$flags" build --locked -p vx-core --example golden_dump $prof --target-dir "$td" 2> "$RUN/$v.build.log"
    bin=$td/$profdir/examples/golden_dump
    "$bin" --out "$RUN/$v.dump" > "$RUN/$v.digests" 2> "$RUN/$v.buildinfo"
    dump_sha=$(sha256sum "$RUN/$v.dump" | cut -d' ' -f1)
    dump_total=$(tail -n 1 "$RUN/$v.dump")
    dump_lines=$(wc -l < "$RUN/$v.dump" | tr -d ' ')
    dump_bytes=$(wc -c < "$RUN/$v.dump" | tr -d ' ')
    buildinfo=$(cat "$RUN/$v.buildinfo")

    # 5. Instruction counts (dump binary and vx-core unit-test binary), linked libraries.
    log "variant $v: objdump"
    testbin=$(vcargo "$flags" test --locked -p vx-core $prof --lib --no-run --target-dir "$td" --message-format=json 2> /dev/null \
        | jq -r 'select(.reason == "compiler-artifact" and .profile.test and (.target.kind | index("lib"))) | .executable' | tail -n 1)
    [ -n "$testbin" ] && [ -x "$testbin" ] || { echo "gate2: vx-core unit-test binary not found ($testbin)" >&2; exit 4; }
    dump_insns=$(insn_counts "$bin")
    test_insns=$(insn_counts "$testbin")
    needed=$(objdump -p "$bin" | awk '$1 == "NEEDED" { print $2 }' | json_lines)
    LIBM_RE='^(sin|cos|tan|sincos|exp|exp2|expm1|log|log2|log10|log1p|pow|atan|atan2|asin|acos|sinh|cosh|tanh|cbrt|hypot|fma|fmod)f?$'
    libm_syms=$(objdump -T "$bin" | awk -v re="$LIBM_RE" '$NF ~ re { print $NF }' | sort -u | json_lines)
    # Defined (static) functions with libm names: compiler-builtins supplies e.g. fma this way when
    # the target has no FMA instruction, which the import list does not show.
    libm_defined=$(objdump -t "$bin" | awk -v re="$LIBM_RE" '$NF ~ re && $0 !~ /\*UND\*/ { print $NF }' | sort -u | json_lines)

    jq -n -c \
        --arg id "$v" --arg desc "$(variant_desc "$v")" --arg profile "$profdir" \
        --arg rustflags "${flags:-(.cargo/config.toml: -C link-arg=-fuse-ld=lld -C target-cpu=x86-64-v3)}" \
        --arg buildinfo "$buildinfo" --arg vload "$vload" \
        --argjson test_exit "$test_exit" --argjson counts "$counts" --argjson failed_tests "$failed_tests" \
        --argjson exhaustive "$ex_json" \
        --argjson tables_exit "$tables_exit" --arg tables_sha "$(sha256sum "$RUN/$v.golden-tables.txt" | cut -d' ' -f1)" \
        --argjson tables_lines "$(wc -l < "$RUN/$v.golden-tables.txt" | tr -d ' ')" \
        --arg dump_sha "$dump_sha" --arg dump_total "$dump_total" \
        --argjson dump_lines "$dump_lines" --argjson dump_bytes "$dump_bytes" \
        --argjson dump_insns "$dump_insns" --argjson test_insns "$test_insns" \
        --argjson needed "$needed" --argjson libm_syms "$libm_syms" --argjson libm_defined "$libm_defined" \
        --argjson supp_exit "$supp_exit" --argjson supp_counts "$supp_counts" \
        --argjson supp_failed "$supp_failed" --argjson supp_names "$supp_names" --arg supp_filters "$SUPP_FILTERS" \
        '{id: $id, description: $desc, profile: $profile, rustflags: $rustflags, build_info: $buildinfo,
          load_1min_at_start: ($vload | tonumber),
          tests: ({exit: $test_exit} + $counts + {failed_tests: $failed_tests,
                   command: ("cargo test --locked --no-fail-fast -p vx-core " + (if $profile == "release" then "--release " else "" end)
                             + "-- --include-ignored --skip timing_ --skip exhaustive_f32_unary")}),
          supplementary_other_crates: ({exit: $supp_exit} + $supp_counts + {failed_tests: $supp_failed, passed_tests: $supp_names,
                   command: ("cargo test --locked --no-fail-fast -p vx-image -p vx-wav -p vx-jobs "
                             + (if $profile == "release" then "--release " else "" end) + "-- " + $supp_filters)}),
          exhaustive_f32: $exhaustive,
          golden_tables: {exit: $tables_exit, lines: $tables_lines, sha256: $tables_sha},
          dump: {lines: $dump_lines, bytes: $dump_bytes, sha256: $dump_sha, total_line: $dump_total},
          objdump: {dump_binary: $dump_insns, vx_core_test_binary: $test_insns},
          dump_binary_needed_libraries: $needed, dump_binary_libm_imports: $libm_syms,
          dump_binary_libm_named_functions_defined: $libm_defined}' > "$RUN/$v.json"
done

END_LOAD=$(cut -d' ' -f1-3 /proc/loadavg)

# Pairwise comparisons with (a).
cmp_json=$(
    for v in $VARIANTS; do
        [ "$v" = a ] && continue
        if [ -f "$RUN/a.dump" ] && cmp -s "$RUN/a.dump" "$RUN/$v.dump"; then same=true; else same=false; fi
        if [ -f "$RUN/a.golden-tables.txt" ] && cmp -s "$RUN/a.golden-tables.txt" "$RUN/$v.golden-tables.txt"; then tables=true; else tables=false; fi
        first=$( (cmp "$RUN/a.dump" "$RUN/$v.dump" 2> /dev/null || true) | head -n 1)
        diff_lines=0
        if [ "$same" = false ] && [ -f "$RUN/a.dump" ]; then
            diff_lines=$( { diff "$RUN/a.dump" "$RUN/$v.dump" || [ $? -eq 1 ]; } | awk '/^>/ { n++ } END { print n + 0 }')
            { diff "$RUN/a.digests" "$RUN/$v.digests" || [ $? -eq 1 ]; } | grep0 '^>' | sed 's/^> //' > "$RUN/$v.digest-diff.txt"
        fi
        jq -n -c --arg v "$v" --argjson same "$same" --argjson tables "$tables" --arg first "$first" \
            --argjson diff_lines "$diff_lines" \
            --argjson sections "$( (cat "$RUN/$v.digest-diff.txt" 2> /dev/null || true) | awk '$1 == "end" { print $2 }' | json_lines)" \
            '{variant: $v, dump_identical_to_a: $same, golden_tables_identical_to_a: $tables,
              first_difference: (if $first == "" then null else $first end), differing_lines_vs_a: $diff_lines,
              differing_sections: $sections}'
    done | jq -s -c '.'
)

machine=$(jq -n -c \
    --arg cpu "$(awk -F': ' '/^model name/ { print $2; exit }' /proc/cpuinfo)" \
    --arg fms "$(awk -F': ' '/^cpu family/ { f = $2 } /^model\t/ { m = $2 } /^stepping/ { s = $2; print f "/" m "/" s; exit }' /proc/cpuinfo)" \
    --arg flags "$(awk -F': ' '/^flags/ { print $2; exit }' /proc/cpuinfo | tr ' ' '\n' | grep0 -E '^(sse4_1|popcnt|avx|avx2|fma|bmi2|avx512f|avx512dq|avx512bw|avx512vl|avx512_fp16)$' | tr '\n' ' ' | sed 's/ $//')" \
    --arg cpus "$(nproc)" --arg mem "$(awk '/^MemTotal/ { print $2 " kB" }' /proc/meminfo)" \
    --arg kernel "$(uname -sr)" --arg libc "$(ldd --version 2>&1 | head -n 1)" \
    --arg virt "$( (systemd-detect-virt 2> /dev/null || true) | head -n 1)" \
    '{cpu: $cpu, family_model_stepping: $fms, relevant_flags: $flags, cpus: ($cpus | tonumber), memory: $mem,
      kernel: $kernel, libc: $libc, virtualization: $virt}')
toolchain=$(jq -n -c --arg rustc "$(rustc -V)" --arg llvm "$(rustc -Vv | awk '/^LLVM/ { print $3 }')" \
    --arg cargo "$(cargo -V)" --arg objdump "$(objdump --version | head -n 1)" --arg jq "$(jq --version)" \
    '{rustc: $rustc, llvm: $llvm, cargo: $cargo, objdump: $objdump, jq: $jq}')
END_COMMIT=$(git rev-parse HEAD)
END_DIRTY=false
[ -z "$(git status --porcelain)" ] || END_DIRTY=true

jq -s \
    --arg date "$START_DATE" --arg end_date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --arg commit "$START_COMMIT" --arg end_commit "$END_COMMIT" \
    --argjson dirty_start "$START_DIRTY" --argjson dirty_end "$END_DIRTY" \
    --arg load_start "$START_LOAD" --arg load_end "$END_LOAD" \
    --arg exhaustive "$EXHAUSTIVE" --arg variants "$VARIANTS" \
    --argjson machine "$machine" --argjson toolchain "$toolchain" --argjson comparisons "$cmp_json" '
    . as $vs
    | def v($id): ($vs | map(select(.id == $id)) | .[0]);
      def cmpv($id): ($comparisons | map(select(.variant == $id)) | .[0]);
      def code($x): ($x.objdump.dump_binary.vx_core) as $c | ($x.objdump.dump_binary.example) as $e
        | {vex: ($c.vex + $e.vex), evex: ($c.evex + $e.evex), fma: ($c.fma + $e.fma)};
      def tcode($x): $x.objdump.vx_core_test_binary.vx_core;
      def allfma($x): [$x.objdump.dump_binary, $x.objdump.vx_core_test_binary
        | .vx_core.fma, .example.fma, .other.fma] | add;
      ["a", "b", "c", "d", "e"] as $gate
    | ($gate | map(v(.)) | map(select(. != null))) as $g
    | {
        tests_pass: ($g | all(.tests.exit == 0 and .tests.failed == 0 and .tests.passed > 0)),
        exhaustive_pass: ($g | map(select(.exhaustive_f32 != null)) | all(.exhaustive_f32.exit == 0
            and (.exhaustive_f32.lines | length) == 11
            and (.exhaustive_f32.lines | all(test("results != \\(f64 std as f32\\): 0;"))))),
        dumps_identical: ($gate[1:] | map(cmpv(.)) | map(select(. != null)) | all(.dump_identical_to_a)),
        golden_tables_identical: (($gate[1:] | map(cmpv(.)) | map(select(. != null)) | all(.golden_tables_identical_to_a))
            and ($g | all(.golden_tables.exit == 0 and .golden_tables.lines > 0))),
        disassembly_nonempty: ($g | all(.objdump.dump_binary.vx_core.insns > 0 and .objdump.dump_binary.example.insns > 0
            and .objdump.vx_core_test_binary.vx_core.insns > 0)),
        avx512_code_in_c_and_d: (["c", "d"] | map(v(.)) | map(select(. != null))
            | all((.build_info | test("\\+avx512f")) and code(.).evex > 0 and tcode(.).evex > 0)),
        no_avx512_in_a_and_b: (["a", "b"] | map(v(.)) | map(select(. != null))
            | all((.build_info | test("-avx512f")) and code(.).evex == 0 and tcode(.).evex == 0)),
        no_vex_or_evex_in_e: ([v("e")] | map(select(. != null))
            | all((.build_info | test("-avx,")) and code(.).vex == 0 and code(.).evex == 0
                  and tcode(.).vex == 0 and tcode(.).evex == 0)),
        no_fma_instructions: ($g | all(allfma(.) == 0)),
        dump_binary_without_libm: ($g | all((.dump_binary_libm_imports | length) == 0
            and (.dump_binary_libm_named_functions_defined | length) == 0
            and (.dump_binary_needed_libraries | all(test("^libm\\.") | not))))
      } as $checks
    | (v("x")) as $x
    | {
        control_ran: ($x != null),
        control_detected: ($x != null and (cmpv("x").dump_identical_to_a | not)
            and ($x.objdump.dump_binary.vx_core.fma + $x.objdump.dump_binary.example.fma) > 0)
      } as $control
    | {
        pass: ($g | all(.supplementary_other_crates.exit == 0 and .supplementary_other_crates.failed == 0
            and .supplementary_other_crates.passed > 0)),
        note: "not part of the gate-2 verdict"
      } as $supp
    | ($gate | all(. as $id | $vs | any(.id == $id))) as $all_ran
    | (["a", "c"] | all(v(.) != null and v(.).exhaustive_f32 != null)) as $sweep_ran
    | ($commit == $end_commit and ($dirty_start | not) and ($dirty_end | not)) as $clean
    | ($all_ran and $sweep_ran and $clean) as $complete
    | {
        gate: "M0 exit gate 2: dmath, RNG and hash goldens exact across the x86-64-v3 and AVX-512 builds",
        verdict: (if ($checks | all(.)) | not then "fail"
                  elif $control.control_ran and ($control.control_detected | not) then "fail"
                  elif $control.control_ran and $complete then "pass"
                  else "incomplete" end),
        checks: ($checks + $control + {all_gate_variants_ran: $all_ran, exhaustive_ran_in_a_and_c: $sweep_ran,
                 same_clean_commit_at_start_and_end: $clean}),
        supplementary_other_crates: $supp,
        date_utc: $date, end_date_utc: $end_date,
        git: {commit: $commit, dirty: ($clean | not), commit_at_end: $end_commit,
              dirty_at_start: $dirty_start, dirty_at_end: $dirty_end},
        machine: $machine, toolchain: $toolchain,
        load_1_5_15min: {start: $load_start, end: $load_end},
        command: "tools/m0/gate2-goldens.sh",
        settings: {variants: $variants, exhaustive_in: $exhaustive},
        comparisons_with_a: $comparisons,
        variants: $vs
      }' "$RUN"/[a-z].json | tee "$RUN/summary.json"

# The exit status follows the verdict (review finding R9: it used to be 0 whatever the verdict).
verdict=$(jq -r '.verdict' "$RUN/summary.json")
log "verdict: $verdict"
case $verdict in
    pass) status=0 ;;
    fail) status=1 ;;
    incomplete) status=3 ;;
    *) log "unexpected verdict in the summary"; exit 4 ;;
esac
finished=verdict
exit "$status"
