"""Overview contact sheets: every STEP frames. Usage: python3 -I sheets.py STEP"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import xlib
step = int(sys.argv[1])
for c in range(1, 6):
    n = len(xlib.frame_paths(c))
    idx = list(range(0, n, step))
    if idx[-1] != n - 1:
        idx.append(n - 1)
    xlib.contact_sheet(c, idx, "%s/sheets/c%d_overview.png" % (xlib.ROOT, c), cols=3, scale=1.0)
    print(c, idx)
