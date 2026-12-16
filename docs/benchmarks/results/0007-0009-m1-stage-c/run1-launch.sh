#!/usr/bin/env bash
cd /home/user/voxel-game-engine/.claude/worktrees/wf_39789a75-357-3 || exit 9
S=/tmp/claude-0/s/285910156668/scratchpad
date -u +%Y-%m-%dT%H:%M:%SZ > $S/stagec-357-3-start.txt
uptime >> $S/stagec-357-3-start.txt
STAGE_C_LOCK=$S/locks/big-fixture.lock CARGO_BUILD_JOBS=2 tools/m1/stage-c.sh docs/benchmarks/results/0007-0009-m1-stage-c --icount > $S/stagec-357-3-run.log 2>&1
echo "driver exit $?" >> $S/stagec-357-3-run.log
date -u +%Y-%m-%dT%H:%M:%SZ >> $S/stagec-357-3-start.txt
uptime >> $S/stagec-357-3-start.txt
echo done > $S/stagec-357-3-done.txt
