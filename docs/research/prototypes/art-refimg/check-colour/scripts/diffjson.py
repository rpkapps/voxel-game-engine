"""Compare two JSON files field by field, ignoring keys that name file paths/hashes of scripts/outputs."""
import json, sys
IGN = {'script', 'script_sha256', 'patches', 'masks', 'source', 'file'}
def walk(a, b, p, out):
    if isinstance(a, dict) and isinstance(b, dict):
        for k in set(a) | set(b):
            if k in IGN: continue
            if k not in a or k not in b: out.append((p + '/' + k, 'missing')); continue
            walk(a[k], b[k], p + '/' + k, out)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b): out.append((p, f'len {len(a)} vs {len(b)}')); return
        for i, (x, y) in enumerate(zip(a, b)): walk(x, y, f'{p}[{i}]', out)
    else:
        if a != b and not (isinstance(a, float) and isinstance(b, float) and a != a and b != b):
            out.append((p, f'{a!r} vs {b!r}'))
for fa, fb in zip(sys.argv[1::2], sys.argv[2::2]):
    out = []
    walk(json.load(open(fa)), json.load(open(fb)), '', out)
    print(fb.split('/')[-1], 'differences:', len(out), out[:6])
