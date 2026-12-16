import json, sys
d = json.load(open(sys.argv[1]))
print(' t_att   z    lev  cent   bw   f05-f95     pk    flat  dur  cap  edt   t60   corr  s/m  bal  dH   phr phrb')
for o in d['onsets']:
    dc = o['decay'] or {}
    f = lambda v: '  -  ' if v is None else '%5.2f' % v
    print('%6.2f %5.1f %5.1f %5.0f %5.0f %5.0f-%5.0f %5.0f %4.2f %4.2f %s %s %s %5.2f %5.1f %4.1f %5.1f %5.1f %5.1f' % (o['t_attack_s'], o['flux_z'], o['level_dbfs_60ms'], o['centroid_hz'], o['bandwidth_hz'], o['band90_hz'][0], o['band90_hz'][1], o['peak_hz'], o['flatness'], o['dur_minus20db_s'], 'c' if o['dur_capped_by_next_onset'] else ' ', f(dc.get('edt_s')), f(dc.get('t20_based_t60_s')), o['stereo_corr_100ms'] or 0, o['side_to_mid_db_100ms'], o['lr_balance_db'], o['harm_change_db'], o['phr_db_full'], o['phr_db_in_band']))
