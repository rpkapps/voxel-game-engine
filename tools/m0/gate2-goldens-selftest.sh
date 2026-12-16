#!/usr/bin/env bash
# Self-test of the exit status of tools/m0/gate2-goldens.sh (B-0003 review finding R9: the script
# used to exit 0 whatever the verdict). Runs the real script with stub cargo, rustc, objdump and
# git commands on PATH, in a temporary directory: nothing is built or measured, and each case
# takes a few seconds. The stubs print only the output formats that the script parses.
#
#   case  planted fault                                          expected verdict  exit status
#   1     none                                                   pass              0
#   2     an FMA instruction in variant a's vx-core code         fail              1
#   3     a failing vx-core test in variant b                    fail              1
#   4     the control x is not detected (its dump equals a's)    fail              1
#   5     none, but GATE2_VARIANTS="a x" (a subset)              incomplete        3
#   6     objdump -d fails in variant c (the run stops early)    (no summary)      4
#   7     GATE2_VARIANTS="a q" (an unknown variant)              (no summary)      2
#
# Case 1 shows that the stubs reach a pass, so each of cases 2-4 and 6 differs from a passing run
# by one planted fault. With the script before the R9 fix, cases 2-5 exit 0 and this test fails;
# with the script before the EXIT trap (review finding F7), case 6 exits 1, like a verdict "fail".
#
# Usage, from the repository root (Linux: the script reads /proc; needs bash, jq, awk, sha256sum,
# cmp, diff):
#   tools/m0/gate2-goldens-selftest.sh [SCRIPT]   # SCRIPT defaults to tools/m0/gate2-goldens.sh
# Exit status: 0 if every case gives the expected verdict and exit status, 1 otherwise, 2 for a
# usage or environment error.
set -euo pipefail

SCRIPT=${1:-tools/m0/gate2-goldens.sh}
[ -f "$SCRIPT" ] || { echo "gate2-selftest: $SCRIPT not found (run from the repository root)" >&2; exit 2; }
SCRIPT=$(realpath "$SCRIPT")
for tool in bash jq awk sha256sum cmp diff realpath; do
    command -v "$tool" > /dev/null || { echo "gate2-selftest: $tool not found" >&2; exit 2; }
done
[ -r /proc/loadavg ] || { echo "gate2-selftest: needs /proc (Linux)" >&2; exit 2; }

T=$(mktemp -d "${TMPDIR:-/tmp}/vx-gate2-selftest.XXXXXX")
trap 'rm -rf "$T"' EXIT
mkdir -p "$T/bin" "$T/root/crates/vx-core/examples"
# The script only checks that these two files exist (it must be started at a repository root).
touch "$T/root/Cargo.toml" "$T/root/crates/vx-core/examples/golden_dump.rs"

cat > "$T/bin/git" << 'EOF'
#!/usr/bin/env bash
# Stub: a clean tree at a fixed commit.
case "$*" in
    "rev-parse HEAD") echo 0123456789abcdef0123456789abcdef01234567 ;;
    "status --porcelain") ;;
    *) echo "git stub: unexpected arguments: $*" >&2; exit 1 ;;
esac
EOF

cat > "$T/bin/rustc" << 'EOF'
#!/usr/bin/env bash
case "$*" in
    -V) echo "rustc 0.0.0 (gate2 selftest stub)" ;;
    -Vv) printf 'rustc 0.0.0 (gate2 selftest stub)\nLLVM version: 0.0.0\n' ;;
    *) echo "rustc stub: unexpected arguments: $*" >&2; exit 1 ;;
esac
EOF

cat > "$T/bin/objdump" << 'EOF'
#!/usr/bin/env bash
# Stub: the disassembly comes from the file <binary>.disasm that the cargo stub wrote; no
# library is needed and no libm symbol is imported or defined.
f=${!#}
case $1 in
    --version) echo "GNU objdump (gate2 selftest stub) 0.0" ;;
    -d)
        # G2ST_FAULT=objdump: a failure in variant c (binaries under $GATE2_OUT/c/).
        if [ "${G2ST_FAULT:-}" = objdump ] && [[ $f == "$GATE2_OUT/c/"* ]]; then
            echo "objdump stub: planted failure" >&2
            exit 1
        fi
        cat "$f.disasm"
        ;;
    -p) printf '  NEEDED               libc.so.6\n' ;;
    -T | -t) ;;
    *) echo "objdump stub: unexpected arguments: $*" >&2; exit 1 ;;
esac
EOF

cat > "$T/bin/cargo" << 'EOF'
#!/usr/bin/env bash
# Stub cargo. The variant is the name of the --target-dir directory (the script uses
# $GATE2_OUT/<variant>); G2ST_FAULT plants one fault (fma, test or control).
set -euo pipefail
if [ "${1:-}" = -V ]; then
    echo "cargo 0.0.0 (gate2 selftest stub)"
    exit 0
fi
sub=$1
shift
td="" profdir=debug example="" norun=no supp=no filter=""
while [ $# -gt 0 ]; do
    case $1 in
        --target-dir) td=$2; shift 2 ;;
        --release) profdir=release; shift ;;
        --example) example=$2; shift 2 ;;
        -p) [ "$2" != vx-image ] || supp=yes; shift 2 ;;
        --no-run) norun=yes; shift ;;
        --) shift; filter="$*"; break ;;
        *) shift ;;
    esac
done
v=$(basename "$td")
fault=${G2ST_FAULT:-}

# objdump -d -C --insn-width=15 shape: one function per group (vx_core, the example, other).
write_disasm() {
    local fn
    for fn in "vx_core::dmath::f64::sin" "golden_dump::main" "std::rt::lang_start"; do
        printf '0000000000001000 <%s>:\n' "$fn"
        if [ "$v" = e ]; then
            printf '    1000:\t48 89 c8 \tmov    %%rcx,%%rax\n'
        else
            printf '    1000:\tc5 f9 28 c1 \tvmovapd %%xmm1,%%xmm0\n'
        fi
        case $v in
            c | d) printf '    1004:\t62 f1 fd 48 28 c1 \tvmovapd %%zmm1,%%zmm0\n' ;;
        esac
        if { [ "$v" = x ] && [ "$fault" != control ]; } || { [ "$v" = a ] && [ "$fault" = fma ]; }; then
            printf '    1010:\tc4 e2 f1 b9 c2 \tvfmadd231sd %%xmm2,%%xmm1,%%xmm0\n'
        fi
        printf '\n'
    done > "$1.disasm"
}

if [ "$sub" = build ] && [ "$example" = golden_dump ]; then
    bin=$td/$profdir/examples/golden_dump
    mkdir -p "$(dirname "$bin")"
    digest=0123456789ABCDEF
    if [ "$v" = x ] && [ "$fault" != control ]; then digest=FEDCBA9876543210; fi
    case $v in
        c | d) features="+avx,+avx2,+fma,+avx512f," ;;
        e) features="-avx,-avx2,-fma,-avx512f," ;;
        *) features="+avx,+avx2,+fma,-avx512f," ;;
    esac
    {
        echo '#!/usr/bin/env bash'
        echo 'out=""'
        echo 'while [ $# -gt 0 ]; do case $1 in --out) out=$2; shift 2 ;; *) shift ;; esac; done'
        echo "printf 'vx-core golden dump format=1\\nsection s stub\\n%s\\nend s lines=1 xxh64=%s\\ntotal %s\\n' $digest $digest $digest > \"\$out\""
        echo "echo 'end s lines=1 xxh64=$digest'"
        echo "echo 'target features: $features' >&2"
    } > "$bin"
    chmod +x "$bin"
    write_disasm "$bin"
elif [ "$sub" = test ] && [ "$norun" = yes ]; then
    bin=$td/$profdir/deps/vx_core-0000000000000000
    mkdir -p "$(dirname "$bin")"
    printf '#!/usr/bin/env bash\n' > "$bin"
    chmod +x "$bin"
    write_disasm "$bin"
    printf '{"reason":"compiler-artifact","profile":{"test":true},"target":{"kind":["lib"]},"executable":"%s"}\n' "$bin"
elif [ "$sub" = test ] && [ "$supp" = yes ]; then
    echo "test known_vectors ... ok"
    echo "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.00s"
elif [ "$sub" = test ] && [[ $filter == *"--exact dmath::tests::exhaustive_f32_unary"* ]]; then
    for fn in sin cos tan atan asin acos exp exp2 ln log2 sqrt; do
        printf 'exhaustive f32 %-5s: max_err=0.500000000 ulp at x=1e0 (0x3F800000); ' "$fn"
        printf 'results != (f64 std as f32): 0; err > 0.5 ulp: 0; 1.0s\n'
    done
elif [ "$sub" = test ] && [[ $filter == *print_golden_vectors* ]]; then
    echo "digest64 0123456789ABCDEF"
elif [ "$sub" = test ]; then
    if [ "$v" = b ] && [ "$fault" = test ]; then
        echo "test dmath::tests::golden_bits ... FAILED"
        echo "test result: FAILED. 88 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s"
        exit 101
    fi
    echo "test result: ok. 89 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s"
else
    echo "cargo stub: unexpected command: $sub" >&2
    exit 1
fi
EOF
chmod +x "$T/bin/git" "$T/bin/rustc" "$T/bin/objdump" "$T/bin/cargo"

# The script refuses to run with CARGO_PROFILE_* set (they would change the variants' profiles).
for name in $(compgen -e); do
    case $name in CARGO_PROFILE_*) unset "$name" ;; esac
done

failed=0
run_case() {
    local n=$1 desc=$2 fault=$3 variants=$4 want_verdict=$5 want_exit=$6 status verdict
    set +e
    (cd "$T/root" && PATH="$T/bin:$PATH" G2ST_FAULT=$fault GATE2_OUT="$T/out$n" GATE2_VARIANTS=$variants \
        bash "$SCRIPT" > "$T/summary$n.json" 2> "$T/progress$n.log")
    status=$?
    set -e
    verdict="(no summary)"
    if [ -s "$T/summary$n.json" ]; then
        verdict=$(jq -r '.verdict' "$T/summary$n.json" 2> /dev/null || echo "(unreadable summary)")
    fi
    if [ "$verdict" = "$want_verdict" ] && [ "$status" -eq "$want_exit" ]; then
        echo "case $n ok: $desc: verdict $verdict, exit $status"
    else
        echo "case $n FAILED: $desc: verdict $verdict (expected $want_verdict), exit $status (expected $want_exit)"
        if [ "$verdict" = "(no summary)" ]; then tail -n 5 "$T/progress$n.log" | sed 's/^/    /'; fi
        jq -c '.checks' "$T/summary$n.json" 2> /dev/null | sed 's/^/    checks: /' || true
        failed=1
    fi
}

echo "gate2-selftest: script $SCRIPT"
run_case 1 "no planted fault" "" "a b c d e x" pass 0
run_case 2 "FMA instruction in variant a" fma "a b c d e x" fail 1
run_case 3 "failing vx-core test in variant b" test "a b c d e x" fail 1
run_case 4 "control x not detected" control "a b c d e x" fail 1
run_case 5 "variants a and x only" "" "a x" incomplete 3
run_case 6 "objdump fails in variant c" objdump "a b c d e x" "(no summary)" 4
run_case 7 "unknown variant q" "" "a q" "(no summary)" 2
if [ "$failed" -ne 0 ]; then
    echo "gate2-selftest: FAILED"
    exit 1
fi
echo "gate2-selftest: all 7 cases passed"
