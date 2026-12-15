#!/bin/bash
# clean debug build time per candidate, lld linker, -j4; 1 sample each
cd "$(dirname "$0")"
out=results.txt
echo "machine: $(nproc) cores $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2); $(rustc --version); date $(date -u +%FT%TZ)" > $out
echo "loadavg at start: $(cat /proc/loadavg)" >> $out
export RUSTFLAGS="-C link-arg=-fuse-ld=lld"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang
while IFS='|' read -r name deps; do
  [ -z "$name" ] && continue
  cd "c_$name"
  rm -rf target
  n=$(cargo tree -e normal --prefix none 2>/dev/null | sort -u | wc -l)
  nb=$(cargo tree -e normal,build --prefix none 2>/dev/null | sort -u | wc -l)
  vers=$(cargo tree -e normal --depth 1 --prefix none 2>/dev/null | tail -n +2 | tr '\n' ' ')
  s=$(date +%s.%N); cargo build -q -j4 >/dev/null 2>build.err; rc=$?; e=$(date +%s.%N)
  d=$(echo "$e - $s" | bc)
  la=$(cut -d' ' -f1 /proc/loadavg)
  echo "$name: rc=$rc crates_normal=$n crates_with_build=$nb clean_debug_s=$d load1=$la deps=[$vers]" >> ../$out
  rm -rf target
  cd ..
done < deps.txt
echo done >> $out
