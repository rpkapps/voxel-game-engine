#!/bin/bash
# incremental rebuild timings for mono vs split synthetic workspaces (dev profile, lld)
cd "$1"
export RUSTFLAGS="-C link-arg=-fuse-ld=lld" CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang
out=results.txt; echo "date $(date -u +%FT%TZ) $(rustc --version) load $(cut -d' ' -f1-3 /proc/loadavg)" > $out
t() { local s=$(date +%s.%N); cargo build -q 2>/dev/null; local e=$(date +%s.%N); echo "$e - $s" | bc; }
for L in mono split; do
  cd $L; rm -rf target
  echo "$L clean: $(t)" >> ../$out
  if [ $L = mono ]; then SUB=src/m5.rs; CORE=src/m0.rs; else SUB=sub5/src/lib.rs; CORE=core0/src/lib.rs; fi
  for rep in 1 2 3; do
    for sc in sub_body core_body core_addfn; do
      case $sc in
        sub_body) F=$SUB; cp $F /tmp/claude-0/s/285910156668/scratchpad/proto-arch/bak.rs; sed -i "0,/0.99/s//0.9$rep/" $F;;
        core_body) F=$CORE; cp $F /tmp/claude-0/s/285910156668/scratchpad/proto-arch/bak.rs; sed -i "0,/0.99/s//0.9$rep/" $F;;
        core_addfn) F=$CORE; cp $F /tmp/claude-0/s/285910156668/scratchpad/proto-arch/bak.rs; echo "pub fn added_$rep() -> u32 { $rep }" >> $F;;
      esac
      echo "$L $sc rep$rep: $(t)" >> ../$out
      cp /tmp/claude-0/s/285910156668/scratchpad/proto-arch/bak.rs $F; cargo build -q 2>/dev/null
    done
  done
  cd ..
done
echo "load end $(cut -d' ' -f1-3 /proc/loadavg)" >> $out
