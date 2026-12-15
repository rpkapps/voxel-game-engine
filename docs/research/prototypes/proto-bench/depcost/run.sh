#!/bin/bash
# For each candidate: scratch crate with one dependency, cargo fetch (untimed), clean debug + release builds (timed).
set -u
out=$PWD/results.txt
echo "machine: $(nproc) cores $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2); $(rustc -V); date $(date -u +%FT%TZ); load $(cat /proc/loadavg)" > $out
for spec in "criterion@0.8.2" "divan@0.1.21" "tango-bench@0.9.0" "gungraun@0.20.1" "brunch@0.12.1" "hdrhistogram@7.6.0"; do
  name=${spec%@*}; ver=${spec#*@}
  d=$PWD/c_$name; rm -rf $d; mkdir -p $d/src
  printf '[package]\nname = "probe_%s"\nversion = "0.1.0"\nedition = "2024"\n[dependencies]\n%s = "=%s"\n' "${name//-/_}" "$name" "$ver" > $d/Cargo.toml
  echo 'fn main() {}' > $d/src/main.rs
  (cd $d && cargo fetch -q 2>/dev/null)
  n=$(cd $d && cargo tree -e normal --prefix none 2>/dev/null | sed 's/ (\*)//' | sort -u | wc -l)
  for prof in debug release; do
    (cd $d && rm -rf target)
    flag=""; [ $prof = release ] && flag="--release"
    s=$(date +%s.%N); (cd $d && cargo build -q $flag 2>/dev/null); e=$(date +%s.%N)
    echo "$name $ver unique_crates=$n clean_${prof}_s=$(echo "$e - $s" | bc)" >> $out
  done
done
echo "end load $(cat /proc/loadavg)" >> $out
cat $out
