"""Check that every section of the colour study's results.json (not committed, 333,407 B) is
equal to a committed file, and that every SHA-256 it records for a committed script or output
matches. Usage: python3 -I results_contained.py RESULTS_JSON COMMITTED_COLOUR_DIR"""
import hashlib, json, os, sys
res = json.load(open(sys.argv[1]))
C = sys.argv[2]
O = os.path.join(C, 'out')
sha = lambda p: hashlib.sha256(open(p, 'rb').read()).hexdigest()
J = lambda n: json.load(open(os.path.join(O, n)))
ok = bad = 0
def chk(name, a, b):
    global ok, bad
    if a == b: ok += 1
    else: bad += 1; print('DIFF', name)
for k, f in [('statistics', 'refstats.json'), ('shading', 'shading.json'), ('petals_ref1', 'petals.json'),
             ('penumbra_ref1', 'penumbra.json'), ('snowflakes_ref4', 'flakes.json'),
             ('lp4_mean_luma', 'lp4_luma.json'), ('frame_edge_bands', 'topband.json')]:
    chk(k, res[k], J(f))
d = res['dof']
for k, f in [('validation_hand', 'dof_validation.json'), ('validation_auto', 'dof_validation_auto.json'),
             ('hand_edges', 'edges_floor0.json'), ('auto_pipeline_floor', 'dof_agg_f065.json'),
             ('auto_pipeline_floor_silhouette', 'dof_agg_f065_step015.json'),
             ('auto_infocus_floor', 'dof_agg_finfocus.json'),
             ('auto_infocus_floor_silhouette', 'dof_agg_finfocus_step015.json'), ('subtle_cap', 'dof_cap.json')]:
    chk('dof.' + k, d[k], J(f))
chk('dof.e2_blur_map_row_bands', d['e2_blur_map_row_bands'],
    {r: [b['sigma_median'] for b in v['row_bands']] for r, v in J('blurmap.json').items()})
chk('masks.shapes', res['masks']['shapes'], json.load(open(os.path.join(C, 'masks.json'))))
chk('masks.sha256', res['masks']['sha256'], sha(os.path.join(C, 'masks.json')))
chk('patches.sha256', res['patches']['sha256'], sha(os.path.join(C, 'patches.json')))
chk('edges.sha256', res['edges']['sha256'], sha(os.path.join(C, 'edges.json')))
chk('dropped_patches', res['dropped_patches'], json.load(open(os.path.join(C, 'patches.json'))).get('dropped', []))
for n, h in sorted(res['scripts'].items()):
    p = os.path.join(C, 'scripts', n)
    chk('scripts/' + n, h, sha(p)) if os.path.exists(p) else print('NOT COMMITTED scripts/' + n)
for n, h in sorted(res['outputs'].items()):
    p = os.path.join(O, n)
    chk('out/' + n, h, sha(p)) if os.path.exists(p) else print('NOT COMMITTED out/' + n, h)
known = {'study', 'date', 'machine', 'python', 'tags', 'originality', 'inputs', 'stats_py', 'masks', 'patches',
         'edges', 'scripts', 'outputs', 'revision', 'independent_check', 'statistics', 'shading', 'petals_ref1',
         'penumbra_ref1', 'snowflakes_ref4', 'lp4_mean_luma', 'frame_edge_bands', 'dropped_patches', 'dof'}
print('other top-level keys:', sorted(set(res) - known))
print('dof keys not checked:', sorted(set(d) - {'validation_hand', 'validation_auto', 'hand_edges',
      'auto_pipeline_floor', 'auto_pipeline_floor_silhouette', 'auto_infocus_floor',
      'auto_infocus_floor_silhouette', 'subtle_cap', 'e2_blur_map_row_bands'}))
print('inputs:', res['inputs'])
print('stats_py:', res['stats_py']['sha256'])
print(f'equal {ok}, different {bad}')
