#!/usr/bin/env python3
"""Table of record 0011's placement-offset check (its review, finding F5): the W-LIT scenes
voxelised at placement offset 0 and at 1/2 voxel on every axis.

Usage: python3 -I tools/m1/w-lit-offset.py DIR

DIR holds fixture_stats-<scene>-offset0.json and fixture_stats-<scene>-offset0.5.json, the
outputs of `fixture_stats <scene> --offset O,O,O --surface` (crates/vx-fixtures). Prints a
Markdown table, one row per scene and offset. Accounting T and R as the Stage C harness computes
them (crates/vx-raycast/examples/m1_stage_c/rep.rs, `Counts::bytes_t` and `bytes_r`):
T = payload bytes + 4 B per chunk of the extent + 136 B per Node chunk + 4 B per Node brick;
R = 8 B per chunk of the extent + node blob bytes. Surface voxels are `VoxelWorld::stats()`'s
(an occupied voxel with an empty 6-neighbour; outside the extent counts as empty). Standard
library only.
"""

import json
import os
import sys

SCENES = ["W-LIT-FORT", "W-LIT-CLIFF", "W-LIT-FACADE"]
OFFSETS = ["0", "0.5"]


def row(d):
    b = d["bricks"]
    node_bricks = b["node_uniform"] + b["node_full_mixed"] + b["node_partial"]
    chunks = d["extent"]["chunks"]
    t = d["payload_bytes"] + 4 * chunks + 136 * d["chunks"]["node"] + 4 * node_bricks
    r = 8 * chunks + d["node_blob_bytes"]
    surf = d["surface_voxels"]
    w = d["w_lit"]
    return {
        "offset": w["placement_offset_voxels"],
        "hash": d["content_hash"],
        "domain": w["domain_voxels"],
        "shell": w["shell_voxels"],
        "interior": w["interior_voxels"],
        "surface": surf,
        "node_bricks": node_bricks,
        "payload": d["payload_bytes"],
        "t": t,
        "r": r,
        "t_per_surf": t / surf,
        "r_per_surf": r / surf,
        "commit": d["git_commit"],
    }


def main():
    if len(sys.argv) != 2:
        sys.stderr.write(__doc__)
        sys.exit(2)
    print("| scene | offset (voxels) | content hash | domain | shell / interior voxels | surface "
          "voxels | Node bricks | payload bytes | T bytes | T B / surface voxel | R B / surface "
          "voxel | T / surface voxel vs offset 0 |")
    print("|" + "---|" * 12)
    commits = set()
    for s in SCENES:
        base = None
        for o in OFFSETS:
            with open(os.path.join(sys.argv[1], "fixture_stats-%s-offset%s.json" % (s, o))) as f:
                r = row(json.load(f))
            commits.add(r["commit"])
            base = base or r
            print("| %s | %s | `%s` | %s | %s / %s | %s | %s | %s | %s | %.3f | %.3f | %.3f |" % (
                s, ", ".join("%g" % x for x in r["offset"]), r["hash"],
                " x ".join("{:,}".format(x) for x in r["domain"]), "{:,}".format(r["shell"]),
                "{:,}".format(r["interior"]), "{:,}".format(r["surface"]),
                "{:,}".format(r["node_bricks"]), "{:,}".format(r["payload"]),
                "{:,}".format(r["t"]), r["t_per_surf"], r["r_per_surf"],
                r["t_per_surf"] / base["t_per_surf"]))
    print()
    print("git_commit of the records: " + ", ".join(sorted(commits)))


if __name__ == "__main__":
    main()
