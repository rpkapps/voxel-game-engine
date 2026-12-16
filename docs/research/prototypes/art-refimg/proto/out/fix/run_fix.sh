#!/bin/bash
# Independent-check corrections (CF-2, CF-9), 2026-12-16: silhouette views at 540 (control),
# 1080 and 1440 rows from the same camera; lobe centres for the apparent-size check.
set -e
cd /tmp/claude-0/s/285910156668/scratchpad/refimg/proto
B=./target/release/vxproto-fidelity
nice -n 10 $B out/fix/r540 --only sil --lobes-json > out/fix/r540.log 2>&1; echo "r540 exit $?" >> out/fix/r540.log
nice -n 10 $B out/fix/r1080 --only sil --sil-rows 1080 > out/fix/r1080.log 2>&1; echo "r1080 exit $?" >> out/fix/r1080.log
nice -n 10 $B out/fix/r1440 --only sil --sil-rows 1440 > out/fix/r1440.log 2>&1; echo "r1440 exit $?" >> out/fix/r1440.log
echo ALLDONE > out/fix/done.flag
