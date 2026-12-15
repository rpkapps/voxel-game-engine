#!/bin/bash
# Compare CPU time of clean builds of the wgpu closure: release vs workspace dev profile (deps opt3, line tables) vs dev with deps debug=0.
cd /tmp/claude-0/s/285910156668/scratchpad/proto-engcritic/gpudet
run() { local name=$1; shift; local td=/tmp/claude-0/s/285910156668/scratchpad/proto-engcritic/tgt-$name; rm -rf $td; echo "== $name load_before=$(cut -d' ' -f1-3 /proc/loadavg)"; ( TIMEFORMAT="$name real %R user %U sys %S"; time CARGO_TARGET_DIR=$td "$@" -q >/dev/null 2>&1; echo "exit=$?" ); echo "load_after=$(cut -d' ' -f1-3 /proc/loadavg)"; }
run release cargo build --release
run dev_ws cargo build
run dev_nodepdebug env CARGO_PROFILE_DEV_PACKAGE__DEBUG=0 cargo build --config 'profile.dev.package."*".debug=false'
