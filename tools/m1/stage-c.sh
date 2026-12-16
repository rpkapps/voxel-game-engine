#!/usr/bin/env bash
# M1 stage C driver: builds the harness once in release, then runs it on the four fixtures in
# sequence (W-TG, W-RUB-M1, W-CITY, W-TG-L), one process per fixture, and prints a verdict per
# gate. Resumable: a fixture whose OUT/<fixture>/summary.json says "complete": true is skipped
# (its stored verdicts are printed again).
#
# Usage: tools/m1/stage-c.sh OUT_DIR [--fixtures "W-TG W-CITY"] [--icount] [-- extra harness args]
#
# * The W-LIT scenes (W-LIT-FORT, W-LIT-CLIFF, W-LIT-FACADE; B-REP-LIT, record 0011; and
#   W-LIT-BATH, W-LIT-BISTRO, record 0013) are run only when named in --fixtures; they need
#   VX_W_LIT_DIR (tools/m1/fetch-w-lit.sh DIR, tools/m1/fetch-w-lit-pbrt.sh DIR), else the
#   script exits 2. Peak RSS below 2 GB (records 0011 and 0013) except W-LIT-BISTRO's.
# * W-CITY, W-TG-L and W-LIT-BISTRO (peak RSS 1.7, 8.0 and above 2 GB) run under
#   `flock "$STAGE_C_LOCK"` so that only one big fixture is built at a time on a shared machine:
#   set STAGE_C_LOCK to the lock every other job on the machine uses (default
#   ${TMPDIR:-/tmp}/vx-big-fixture.lock; its directory is created). Without `flock` the script
#   refuses to run them (exit 2).
# * --icount: Valgrind instruction counts per mode (context only; B-ISA instructions per step are
#   M3) on synthetic:hills, written to OUT_DIR/icount.json.
# * Results are written under OUT_DIR only; nothing goes to docs/benchmarks (the Run stage files
#   records after review). Metric definitions: tools/m1/README.md.
# * Exit status: 0 if every gate passed or is context, 1 if a gate failed, 2 on usage errors or
#   a missing `flock`. A pass under reduced harness parameters prints "pass (reduced parameters:
#   not a gate result)" and its world is not marked complete.
set -euo pipefail

if [[ $# -lt 1 || "$1" == -* ]]; then
  sed -n '2,24p' "$0" >&2
  exit 2
fi
OUT=$1
shift
FIXTURES="W-TG W-RUB-M1 W-CITY W-TG-L"
ICOUNT=0
EXTRA=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --fixtures) FIXTURES=$2; shift 2 ;;
    --icount) ICOUNT=1; shift ;;
    --) shift; EXTRA=("$@"); break ;;
    *) echo "stage-c.sh: unknown argument $1" >&2; exit 2 ;;
  esac
done

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
LOCK=${STAGE_C_LOCK:-${TMPDIR:-/tmp}/vx-big-fixture.lock}
mkdir -p "$(dirname "$LOCK")"
for f in $FIXTURES; do
  case "$f" in
    W-CITY|W-TG-L|W-LIT-BISTRO)
      if ! command -v flock >/dev/null; then
        echo "stage-c.sh: flock not found: $f must run under the big-fixture lock ($LOCK)" >&2
        exit 2
      fi
      ;;
  esac
  case "$f" in
    W-LIT-*)
      if [[ -z "${VX_W_LIT_DIR:-}" ]]; then
        echo "stage-c.sh: $f needs VX_W_LIT_DIR (tools/m1/fetch-w-lit.sh DIR, fetch-w-lit-pbrt.sh DIR)" >&2
        exit 2
      fi
      ;;
  esac
done

echo "stage-c: building the harness (release)" >&2
CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2} cargo build --release -p vx-raycast --example m1_stage_c >&2
BIN="$ROOT/target/release/examples/m1_stage_c"
[[ -x "$BIN" ]] || BIN="$BIN.exe"

VERDICTS="$OUT/verdicts.tsv"
: >"$VERDICTS"
complete() {
  grep -q '"complete": true' "$OUT/$1/summary.json" 2>/dev/null
}
for f in $FIXTURES; do
  if complete "$f"; then
    echo "stage-c: $f: complete result exists, skipped" >&2
  fi
  case "$f" in
    W-CITY|W-TG-L|W-LIT-BISTRO)
      echo "stage-c: $f: waiting for $LOCK" >&2
      flock "$LOCK" "$BIN" --world "$f" --out "$OUT" "${EXTRA[@]}" | tee -a "$VERDICTS"
      ;;
    *)
      "$BIN" --world "$f" --out "$OUT" "${EXTRA[@]}" | tee -a "$VERDICTS"
      ;;
  esac
done

if [[ $ICOUNT -eq 1 ]]; then
  if command -v valgrind >/dev/null; then
    echo "stage-c: Valgrind instruction counts per mode (synthetic:hills, 20,000 rays)" >&2
    ir() {
      valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null \
        "$BIN" --world synthetic:hills --icount-mode "$1" --icount-rays "$2" 2>&1 >/dev/null |
        sed -n 's/.*I *refs: *\([0-9,]*\).*/\1/p' | tr -d ','
    }
    probe() {
      "$BIN" --world synthetic:hills --icount-mode "$1" --icount-rays "$2"
    }
    {
      echo "["
      sep=""
      for m in V T1 B C A; do
        base=$(ir "$m" 0)
        full=$(ir "$m" 20000)
        line=$(probe "$m" 20000)
        steps=$(sed -n 's/.*"steps":\([0-9]*\).*/\1/p' <<<"$line")
        printf '%s  {"mode": "%s", "world": "synthetic:hills", "rays": 20000, "steps": %s, "ir_traversal": %s, "ir_per_ray": %s, "ir_per_step": %s, "note": "context only; B-ISA instructions per step are M3"}\n' \
          "$sep" "$m" "$steps" "$((full - base))" \
          "$(awk -v a="$full" -v b="$base" 'BEGIN{printf "%.2f", (a-b)/20000}')" \
          "$(awk -v a="$full" -v b="$base" -v s="$steps" 'BEGIN{printf "%.3f", (a-b)/s}')"
        sep=","
      done
      echo "]"
    } >"$OUT/icount.json"
    cat "$OUT/icount.json" >&2
  else
    echo "stage-c: valgrind not found; instruction counts not measured" >&2
  fi
fi

echo "stage-c: verdicts (world, gate, verdict):"
cat "$VERDICTS"
if grep -q $'\tFAIL' "$VERDICTS"; then
  exit 1
fi
