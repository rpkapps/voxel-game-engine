#!/bin/bash
set -e
cd /tmp/claude-0/s/285910156668/scratchpad/proto-rendering
for c in ct_ash ct_wgpu; do
  (cd $c && cargo clean -q 2>/dev/null; 
   s=$(date +%s.%N); cargo build -q 2>&1 | tail -3; e=$(date +%s.%N); echo "$c debug_clean_s $(echo "$e - $s" | bc)";
   s=$(date +%s.%N); cargo build -q --release 2>&1 | tail -3; e=$(date +%s.%N); echo "$c release_clean_s $(echo "$e - $s" | bc)";
   touch src/main.rs; s=$(date +%s.%N); cargo build -q 2>&1 | tail -3; e=$(date +%s.%N); echo "$c debug_incr_touch_main_s $(echo "$e - $s" | bc)";
   echo "$c deps $(cargo tree --prefix none -e normal 2>/dev/null | sort -u | wc -l)";
   ls -la target/release/$c | awk '{print "'$c' release_bin_bytes", $5}';
   ./target/release/$c 2>&1 | head -40 )
done
