#!/bin/bash
# Re-run of the R-OI colour study's commands (report section 12) with outputs redirected to check-colour/rerun.
set -u
S=/tmp/claude-0/s/285910156668/scratchpad/refimg/colour
R=/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/rerun
PY=/tmp/claude-0/s/285910156668/scratchpad/art/venv/bin/python
# Ruling R-F12 (2026-12-16): the probe boxes (reference-frame coordinates) were removed from the repository
# copy; they load from the JSON file outside the repository named by $R_OI_COORDS.
PROBE_BOXES=$($PY -I -c 'import json, os; print(json.load(open(os.environ["R_OI_COORDS"]))["check-colour/scripts/rerun.sh:PROBE_BOXES"])') \
  || { echo 'R-F12: set R_OI_COORDS to the JSON file outside the repository' >&2; exit 1; }
cd /tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour
(cd /tmp/claude-0/s/285910156668/scratchpad/refimg/src && sha256sum -c SHA256SUMS) > $R/sha.log 2>&1
sha256sum /tmp/claude-0/s/285910156668/scratchpad/art/stats.py /tmp/claude-0/s/285910156668/scratchpad/art/stats.json $S/masks.json $S/patches.json $S/edges.json >> $R/sha.log
nice -n 10 $PY -I $S/scripts/refstats.py $S/masks.json /tmp/claude-0/s/285910156668/scratchpad/refimg/src $R/refstats.json --validate /tmp/claude-0/s/285910156668/scratchpad/dl-steam/shots > $R/refstats.log 2>&1; echo refstats $? >> $R/status
nice -n 10 $PY -I $S/scripts/shading.py $S/patches.json $S/masks.json $R/shading.json > $R/shading.log 2>&1; echo shading $? >> $R/status
nice -n 10 $PY -I $S/scripts/petals.py $R/petals.json > $R/petals.log 2>&1; echo petals $? >> $R/status
nice -n 10 $PY -I $S/scripts/penumbra.py $R/penumbra.json > $R/penumbra.log 2>&1; echo penumbra $? >> $R/status
nice -n 10 $PY -I $S/scripts/flakes.py $S/masks.json $R/flakes.json > $R/flakes.log 2>&1; echo flakes $? >> $R/status
nice -n 10 $PY -I $S/scripts/probe.py ref4 "$PROBE_BOXES" 0.0 > $R/probe.log 2>&1; echo probe $? >> $R/status
nice -n 10 $PY -I $S/scripts/dof.py edges $S/edges.json $R/edges_floor0.json > $R/edges.log 2>&1; echo dof_edges $? >> $R/status
nice -n 10 $PY -I $S/scripts/dof_fast.py check $S/edges.json > $R/check.log 2>&1; echo dof_fast_check $? >> $R/status
nice -n 10 $PY -I $S/scripts/dof_fast.py auto $R/autoedges_finfocus.json $R/view/finfocus $S/floors_infocus.json > $R/auto_finfocus.log 2>&1; echo auto_finfocus $? >> $R/status
nice -n 10 $PY -I $S/scripts/dof_fast.py auto $R/autoedges_f065.json $R/view $S/floors065.json > $R/auto_f065.log 2>&1; echo auto_f065 $? >> $R/status
nice -n 10 $PY -I $S/scripts/dof_agg.py $R/autoedges_f065.json $R/dof_agg_f065.json > /dev/null 2>&1
nice -n 10 $PY -I $S/scripts/dof_agg.py $R/autoedges_f065.json $R/dof_agg_f065_step015.json 0.15 > /dev/null 2>&1
nice -n 10 $PY -I $S/scripts/dof_agg.py $R/autoedges_finfocus.json $R/dof_agg_finfocus.json > /dev/null 2>&1
nice -n 10 $PY -I $S/scripts/dof_agg.py $R/autoedges_finfocus.json $R/dof_agg_finfocus_step015.json 0.15 > /dev/null 2>&1; echo dof_agg $? >> $R/status
nice -n 10 $PY -I $S/scripts/dof_cap.py $R $R/dof_cap.json > $R/dof_cap.log 2>&1; echo dof_cap $? >> $R/status
nice -n 10 $PY -I $S/scripts/dof_fast.py validate_auto $R/dof_validation_auto.json > $R/validate_auto.log 2>&1; echo validate_auto $? >> $R/status
echo ALLDONE >> $R/status
