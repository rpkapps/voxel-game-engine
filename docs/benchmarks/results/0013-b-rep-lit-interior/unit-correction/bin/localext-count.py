# Counts identical lines of localext.py's output (material, local extent, scale, world height),
# sorted, as unit-correction/localext.txt holds them. Written at B-0013's integration: the fix
# stage did not record this step (finding C5). Std-only; python3 -I localext-count.py < JSON lines.
import collections
import json
import sys

counts = collections.Counter()
for line in sys.stdin:
    o = json.loads(line)
    counts[(o["material"], tuple(o["local_extent"]), tuple(o["scale"]), o["world_dy"])] += 1
for key in sorted(counts):
    print(counts[key], *key)
