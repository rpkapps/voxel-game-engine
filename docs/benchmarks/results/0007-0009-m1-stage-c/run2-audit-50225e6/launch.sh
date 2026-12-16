#!/usr/bin/env bash
# Auditor re-run of M1 stage C at the recorded commit 50225e6 (clean detached worktree).
set -u
A=/tmp/claude-0/s/285910156668/scratchpad/audit-357-4
cd $A/wt
echo "start $(date -u +%FT%TZ) head $(git rev-parse HEAD) status: $(git status --porcelain | wc -l) changes; load $(cut -d' ' -f1-3 /proc/loadavg)"
STAGE_C_LOCK=/tmp/claude-0/s/285910156668/scratchpad/locks/big-fixture.lock CARGO_BUILD_JOBS=2 \
  tools/m1/stage-c.sh $A/out --fixtures "W-TG W-RUB-M1 W-CITY"
echo "driver exit $?"
echo "end $(date -u +%FT%TZ) load $(cut -d' ' -f1-3 /proc/loadavg)"
