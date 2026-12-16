### T1 statistics at 1920 wide (native in brackets where it differs in the shown precision)

| Statistic | ref1 | ref2 | ref3 | ref4 |
|---|---|---|---|---|
| Luma p1 | 26.99 (27.07) | 19.33 | 47.54 (47.40) | 46.95 |
| Luma p50 | 131.01 | 66.19 (66.17) | 142.42 (142.51) | 166.43 (167.10) |
| Luma p99 | 206.40 | 125.56 (125.43) | 199.05 | 239.91 |
| Chroma p50 | 0.0763 (0.0764) | 0.0529 | 0.0456 | 0.0232 |
| Chroma p99 | 0.1150 (0.1151) | 0.0777 | 0.0755 (0.0756) | 0.0856 |
| Lit - shadow tercile b | 0.0338 (0.0334) | -0.0129 | 0.0177 (0.0176) | 0.0333 |
| Fine / global | 0.1472 (0.1435) | 0.1689 (0.1678) | 0.1279 (0.1231) | 0.1414 (0.1372) |
| Mid / fine | 1.7913 (1.8202) | 2.2873 (2.2493) | 2.2868 (2.3367) | 1.9207 (1.9514) |
| Best 90 deg hue window | 0.7495 (0.7502) | 0.9988 (0.9989) | 0.7877 (0.7850) | 0.5991 (0.5975) |
| Hue window start (deg) | 30 | 150 | 150 | 0 |
| Edge sharpness top | 0.051 (0.052) | 0.098 (0.100) | 0.435 | 0.524 (0.521) |
| Edge sharpness bottom | 0.720 (0.718) | 0.186 (0.184) | 0.137 (0.138) | n/a |
| Focal band index | 8 | 6 | 5 | 1 |
| Clipped white share | 0.000000 | 0.000000 | 0.000000 | 0.000010 |
| Clipped black share | 0.000000 | 0.000000 | 0.000010 | 0.000000 |
| Chromatic share (C >= 0.03) | 0.8869 (0.8878) | 0.9755 | 0.9015 (0.9010) | 0.2991 (0.2983) |
| Sharpness by band (top to bottom) | [0.05, 0.23, 0.44, 0.54, 0.44, 0.52, 0.81, 0.93, 1.00, 0.72] | [0.10, 0.16, 0.22, 0.32, 0.48, 0.80, 1.00, 0.44, 0.25, 0.19] | [0.43, 0.62, 0.83, 0.75, 0.81, 1.00, 0.65, 0.46, 0.28, 0.14] | [0.52, 1.00, 0.84, 1.00, 0.83, 0.48, 0.39, 0.28, 0.30, -] |

### T2 band verdicts (1920 values; outside_by > 0 above the band, < 0 below)

| Image | Statistic | Value | Band | Inside | Outside by |
|---|---|---|---|---|---|
| ref1 | luma_p1 | 26.9896 | [26, 43] | True | 0.0 |
| ref1 | luma_p50 | 131.0078 | [73, 126] | False | 5.0078 |
| ref1 | luma_p99 | 206.4046 | [203, 232] | True | 0.0 |
| ref1 | chroma_p50 | 0.0763 | [0.022, 0.049] | False | 0.0273 |
| ref1 | chroma_p99 | 0.115 | [0.088, 0.129] | True | 0.0 |
| ref1 | lit_minus_shadow_b | 0.0338 | [0.034, 0.065] | False | -0.0002 |
| ref1 | fine_over_global | 0.1472 | [0.12, 0.25] | True | 0.0 |
| ref1 | mid_over_fine | 1.7913 | [1.67, 2.53] | True | 0.0 |
| ref1 | hue_window_90 (day, not winter) | 0.7495 | [0.79, 0.96] | False | -0.0405 |
| ref1 | edge_sharpness_top (builder, default) | 0.051 | [0.56, 0.74] | False | -0.509 |
| ref1 | edge_sharpness_bottom (builder, default) | 0.72 | [0.56, 0.74] | True | 0.0 |
| ref1 | phase builder, day: L_p50 | 0.62 | [0.65, 0.7] | False | -0.03 |
| ref1 | phase builder, day: C_p50 | 0.0758 | [0.06, 0.07] | False | 0.0058 |
| ref2 | fine_over_global | 0.1689 | [0.12, 0.25] | True | 0.0 |
| ref2 | mid_over_fine | 2.2873 | [1.67, 2.53] | True | 0.0 |
| ref2 | hue_window_90 (dusk, night) | 0.9988 | [0.93, 1.0] | True | 0.0 |
| ref2 | edge_sharpness_top (builder, diorama strength) | 0.098 | [0.15, 0.3] | False | -0.052 |
| ref2 | edge_sharpness_bottom (builder, diorama strength) | 0.186 | [0.15, 0.3] | True | 0.0 |
| ref2 | phase night: L_p50 | 0.3886 | [0.3, 0.35] | False | 0.0386 |
| ref2 | phase night: C_p50 | 0.0529 | [0.14, 0.15] | False | -0.0871 |
| ref2 | phase night: share_240_300 | 0.0 | [0.95, 1.0] | False | -0.95 |
| ref2 | phase night: warm_share | 0.0 | [0.0003, 0.0008] | False | -0.0003 |
| ref3 | luma_p1 | 47.5394 | [26, 43] | False | 4.5394 |
| ref3 | luma_p50 | 142.4198 | [73, 126] | False | 16.4198 |
| ref3 | luma_p99 | 199.0536 | [203, 232] | False | -3.9464 |
| ref3 | chroma_p50 | 0.0456 | [0.022, 0.049] | True | 0.0 |
| ref3 | chroma_p99 | 0.0755 | [0.088, 0.129] | False | -0.0125 |
| ref3 | lit_minus_shadow_b | 0.0177 | [0.034, 0.065] | False | -0.0163 |
| ref3 | fine_over_global | 0.1279 | [0.12, 0.25] | True | 0.0 |
| ref3 | mid_over_fine | 2.2868 | [1.67, 2.53] | True | 0.0 |
| ref3 | hue_window_90 (day, not winter) | 0.7877 | [0.79, 0.96] | False | -0.0023 |
| ref3 | phase eye level, day: L_p50 | 0.6454 | [0.5, 0.6] | False | 0.0454 |
| ref3 | phase eye level, day: C_p50 | 0.0454 | [0.05, 0.06] | False | -0.0046 |
| ref4 | luma_p1 (clear day: out of class) | 46.9521 | [26, 43] | False | 3.9521 |
| ref4 | luma_p50 (clear day: out of class) | 166.4292 | [73, 126] | False | 40.4292 |
| ref4 | luma_p99 (clear day: out of class) | 239.9146 | [203, 232] | False | 7.9146 |
| ref4 | chroma_p50 (clear day: out of class) | 0.0232 | [0.022, 0.049] | True | 0.0 |
| ref4 | chroma_p99 (clear day: out of class) | 0.0856 | [0.088, 0.129] | False | -0.0024 |
| ref4 | lit_minus_shadow_b (clear day: out of class) | 0.0333 | [0.034, 0.065] | False | -0.0007 |
| ref4 | fine_over_global | 0.1414 | [0.12, 0.25] | True | 0.0 |
| ref4 | mid_over_fine | 1.9207 | [1.67, 2.53] | True | 0.0 |
| ref4 | hue_window_90 (winter day) | 0.5991 | [0.6, None] | False | -0.0009 |
| ref4 | phase eye level, day: L_p50 | 0.7176 | [0.5, 0.6] | False | 0.1176 |
| ref4 | phase eye level, day: C_p50 | 0.0232 | [0.05, 0.06] | False | -0.0268 |

### T3 phase statistics (320 x 180) and warm points (full resolution)

| Image | phase class | L_p50 | C_p50 | chromatic_share | share_0_60 | share_60_120 | share_120_180 | share_180_240 | share_240_300 | share_300_360 | warm_share |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ref1 | builder, day | 0.6200 | 0.0758 | 0.8828 | 0.1832 | 0.5967 | 0.0168 | 0.0000 | 0.1834 | 0.0198 | 0.3915 |
| ref2 | night | 0.3886 | 0.0529 | 0.9755 | 0.0001 | 0.0000 | 0.0000 | 0.9993 | 0.0000 | 0.0006 | 0.0000 |
| ref3 | eye level, day | 0.6454 | 0.0454 | 0.9029 | 0.0000 | 0.0002 | 0.4556 | 0.4856 | 0.0586 | 0.0000 | 0.0000 |
| ref4 | eye level, day | 0.7176 | 0.0232 | 0.2983 | 0.2029 | 0.4053 | 0.0000 | 0.0001 | 0.3878 | 0.0038 | 0.0565 |

### T4 shading pairs

Boxes were in patches.json, left out of the repository (ruling R-F12; see the README). Where box
variants exist (added after the independent check), the last column gives the range over the main
pair and its variants: shade / lit Y; hue shift (deg). A hue shift is undefined (marked) when either
side has C < 0.01.

| Id | Image | Material | Lit L, C, hue | Shade L, C, hue | Shade / lit Y | da | db | C ratio | Hue shift | Range over box variants |
|---|---|---|---|---|---|---|---|---|---|---|
| P1 | ref1 | plaster, tower cylinder: sun-facing vs turned-away side (form shading, not a cast shadow) | 0.843, 0.0717, 72 | 0.499, 0.0220, 55 | 0.208 | -0.0097 | -0.0501 | 0.307 | -16.6 | 0.208-0.214; -21.2 to -0.7 (2 variants) |
| P2 | ref1 | roof tiles, outside vs inside the tower's cast shadow (mean of per-tile means; see tiles) | 0.668, 0.0627, 108 | 0.363, 0.0097, 207 | 0.164 | 0.0112 | -0.0639 | 0.155 | 99.0 (undefined: C < 0.01) | - |
| P3 | ref1 | meadow grass, right: sunlit band vs adjacent cast-shadow band (boxes from a 40-px grass-lightness grid) | 0.510, 0.0637, 76 | 0.326, 0.0259, 88 | 0.257 | -0.015 | -0.036 | 0.407 | 12.7 | - |
| P4 | ref1 | meadow grass, left: open sunlit grass vs shade beside the bush (boxes from a 40-px grass-lightness grid) | 0.598, 0.0853, 81 | 0.365, 0.0395, 78 | 0.244 | -0.0056 | -0.0456 | 0.463 | -2.7 | - |
| P5 | ref1 | green-yellow tree canopy (left): lit upper-left vs shaded lower-right | 0.628, 0.0677, 89 | 0.547, 0.0807, 84 | 0.658 | 0.0066 | 0.0126 | 1.192 | -4.5 | - |
| P6 | ref1 | peach-orange tree canopy: lit top vs shaded interior | 0.722, 0.0883, 62 | 0.507, 0.0742, 54 | 0.413 | 0.0028 | -0.0183 | 0.84 | -8.6 | - |
| P7 | ref3 | meadow grass behind the pond: sunlit vs shade under trees (similar distance) | 0.511, 0.0368, 201 | 0.409, 0.0325, 223 | 0.485 | 0.0106 | -0.009 | 0.883 | 22.0 | 0.439-0.485; 22.0 to 30.2 (2 variants) |
| P8 | ref3 | right tree canopy: lit leaf mass vs shaded interior leaf mass | 0.809, 0.0386, 178 | 0.592, 0.0547, 162 | 0.404 | -0.0135 | 0.015 | 1.417 | -15.3 | 0.39-0.454; -23.0 to -8.1 (3 variants) |
| P9 | ref4 | snow on the ground: sunlit band vs cast-shadow band (same slope) | 0.881, 0.0241, 75 | 0.622, 0.0074, 322 | 0.353 | -0.0003 | -0.0278 | 0.307 | -113.0 (undefined: C < 0.01) | 0.353-0.59; -113.0 to -20.6 (3 variants) |
| P10 | ref4 | orange foliage: lit side vs shaded side | 0.734, 0.0756, 47 | 0.451, 0.0382, 24 | 0.293 | -0.0166 | -0.0398 | 0.505 | -23.2 | - |
| P11 | ref4 | round bush: snow-capped lit top vs shaded underside (snow vs foliage, so not same albedo) | 0.906, 0.0218, 77 | 0.511, 0.0517, 62 | 0.192 | 0.0196 | 0.0242 | 2.372 | -15.2 | - |
| P12 | ref2 | tree clumps (left, near the focal band): lit clump top vs dark gap under clumps | 0.543, 0.0732, 208 | 0.222, 0.0360, 206 | 0.067 | 0.0323 | 0.0186 | 0.492 | -2.0 | 0.067-0.103; -2.5 to -1.9 (2 variants) |

### T5 DoF: accepted automatic E1 fits per named region (R = disc radius, px; R/H = R / native height)

#### dof_agg_f065.json (floors floors065.json; min step 0.06)

| Image | Region | Box | n | R p25 / median / p75 | R/H median | R/H p75 |
|---|---|---|---|---|---|---|
| ref1 | house_facade | [removed] | 19 | 0.1 / 0.77 / 1.23 | 0.00069 | 0.0011 |
| ref1 | background_trees_left | [removed] | 8 | 2.62 / 3.64 / 5.38 | 0.00326 | 0.00483 |
| ref1 | background_trees_right | [removed] | 6 | 3.66 / 4.27 / 4.37 | 0.00383 | 0.00392 |
| ref1 | foreground_meadow | [removed] | 2 | 1.23 / 1.55 / 1.87 | 0.00139 | 0.00168 |
| ref2 | castle | [removed] | 12 | 1.61 / 2.17 / 6.68 | 0.00194 | 0.00597 |
| ref2 | sky_top_band | [removed] | 6 | 10.53 / 13.99 / 15.84 | 0.0125 | 0.01416 |
| ref2 | trees_bottom | [removed] | 22 | 4.58 / 5.7 / 6.99 | 0.00509 | 0.00625 |
| ref2 | trees_mid_sides | [removed] | 10 | 1.52 / 2.57 / 3.23 | 0.0023 | 0.00289 |
| ref3 | canopy_top_left | [removed] | 6 | 8.44 / 8.68 / 8.92 | 0.00775 | 0.00797 |
| ref3 | arch_vista | [removed] | 7 | 0.86 / 1.6 / 2.64 | 0.00143 | 0.00236 |
| ref3 | pond_and_banks | [removed] | 23 | 1.98 / 2.68 / 4.45 | 0.00239 | 0.00398 |
| ref3 | foreground_bottom | [removed] | 10 | 3.8 / 4.4 / 7.64 | 0.00393 | 0.00683 |
| ref3 | foreground_left_reeds | [removed] | 9 | 2.93 / 3.88 / 8.25 | 0.00347 | 0.00737 |
| ref4 | castle | [removed] | 7 | 0.38 / 0.81 / 2.19 | 0.00074 | 0.002 |
| ref4 | bushes_left_upper | [removed] | 13 | 1.9 / 2.12 / 2.81 | 0.00194 | 0.00256 |
| ref4 | bushes_left_lower | [removed] | 5 | 2.0 / 11.27 / 14.78 | 0.01027 | 0.01347 |
| ref4 | midground_valley | [removed] | 12 | 1.67 / 2.39 / 3.14 | 0.00218 | 0.00287 |
| ref4 | foreground_right_bush | [removed] | 12 | 6.65 / 8.86 / 18.04 | 0.00808 | 0.01645 |

| Image | Row-band median R (px), top to bottom | n per band |
|---|---|---|
| ref1 | [None, 4.89, 1.81, 2.68, 0.2, 1.06, 1.18, 1.69, 0.9, 2.19] | [0, 9, 11, 7, 8, 1, 4, 1, 1, 1] |
| ref2 | [None, 13.99, None, 2.12, 1.97, 3.21, 1.94, 4.42, 6.48, 6.04] | [0, 6, 0, 1, 6, 10, 5, 9, 9, 5] |
| ref3 | [7.31, 9.31, 8.68, 1.54, 1.77, 3.69, 1.95, 3.12, 4.33, None] | [1, 1, 4, 7, 22, 7, 8, 18, 11, 0] |
| ref4 | [1.76, 3.34, 2.7, 2.35, 1.83, 6.93, 0.0, 1.77, 25.03, None] | [6, 5, 6, 6, 10, 12, 9, 7, 4, 0] |

#### dof_agg_f065_step015.json (floors floors065.json; min step 0.15)

| Image | Region | Box | n | R p25 / median / p75 | R/H median | R/H p75 |
|---|---|---|---|---|---|---|
| ref1 | house_facade | [removed] | 19 | 0.1 / 0.77 / 1.23 | 0.00069 | 0.0011 |
| ref1 | background_trees_left | [removed] | 6 | 2.5 / 3.11 / 3.68 | 0.00279 | 0.00331 |
| ref1 | background_trees_right | [removed] | 4 | 3.28 / 3.84 / 7.41 | 0.00345 | 0.00665 |
| ref1 | foreground_meadow | [removed] | 2 | 1.23 / 1.55 / 1.87 | 0.00139 | 0.00168 |
| ref2 | castle | [removed] | 9 | 1.6 / 1.72 / 5.74 | 0.00154 | 0.00513 |
| ref2 | sky_top_band | [removed] | 4 | 11.66 / 13.99 / 14.84 | 0.0125 | 0.01326 |
| ref2 | trees_bottom | [removed] | 21 | 4.65 / 6.04 / 7.17 | 0.0054 | 0.0064 |
| ref2 | trees_mid_sides | [removed] | 9 | 1.38 / 2.32 / 3.11 | 0.00208 | 0.00278 |
| ref3 | canopy_top_left | [removed] | 4 | 8.48 / 8.68 / 8.87 | 0.00775 | 0.00793 |
| ref3 | arch_vista | [removed] | 7 | 0.86 / 1.6 / 2.64 | 0.00143 | 0.00236 |
| ref3 | pond_and_banks | [removed] | 22 | 2.01 / 2.99 / 4.58 | 0.00267 | 0.00409 |
| ref3 | foreground_bottom | [removed] | 8 | 4.06 / 5.13 / 8.29 | 0.00459 | 0.00741 |
| ref3 | foreground_left_reeds | [removed] | 6 | 3.77 / 6.07 / 8.63 | 0.00542 | 0.00772 |
| ref4 | castle | [removed] | 7 | 0.38 / 0.81 / 2.19 | 0.00074 | 0.002 |
| ref4 | bushes_left_upper | [removed] | 13 | 1.9 / 2.12 / 2.81 | 0.00194 | 0.00256 |
| ref4 | bushes_left_lower | [removed] | 4 | 8.89 / 13.02 / 14.78 | 0.01187 | 0.01347 |
| ref4 | midground_valley | [removed] | 11 | 1.59 / 2.25 / 3.1 | 0.00206 | 0.00283 |
| ref4 | foreground_right_bush | [removed] | 8 | 6.48 / 7.46 / 8.64 | 0.0068 | 0.00788 |

| Image | Row-band median R (px), top to bottom | n per band |
|---|---|---|
| ref1 | [None, 5.69, 1.42, 2.56, 0.2, 1.06, 1.18, 1.69, 0.9, 2.19] | [0, 6, 9, 6, 8, 1, 4, 1, 1, 1] |
| ref2 | [None, 13.99, None, None, 1.67, 3.21, 1.94, 4.42, 6.48, 7.96] | [0, 4, 0, 0, 4, 10, 5, 9, 9, 4] |
| ref3 | [None, None, 8.68, 1.54, 1.99, 4.2, 2.84, 3.12, 4.47, None] | [0, 0, 4, 7, 18, 6, 6, 16, 9, 0] |
| ref4 | [1.76, 3.34, 2.7, 2.35, 1.83, 7.31, 0.0, 0.89, None, None] | [6, 5, 6, 6, 10, 11, 8, 6, 0, 0] |

#### dof_agg_finfocus.json (floors floors_infocus.json; min step 0.06)

| Image | Region | Box | n | R p25 / median / p75 | R/H median | R/H p75 |
|---|---|---|---|---|---|---|
| ref1 | house_facade | [removed] | 19 | 0.0 / 0.2 / 0.93 | 0.00018 | 0.00083 |
| ref1 | background_trees_left | [removed] | 8 | 2.51 / 3.56 / 5.35 | 0.0032 | 0.0048 |
| ref1 | background_trees_right | [removed] | 6 | 3.62 / 4.23 / 4.32 | 0.0038 | 0.00388 |
| ref1 | foreground_meadow | [removed] | 2 | 0.52 / 1.03 / 1.54 | 0.00092 | 0.00139 |
| ref2 | castle | [removed] | 12 | 0.2 / 0.4 / 6.32 | 0.00036 | 0.00565 |
| ref2 | sky_top_band | [removed] | 6 | 10.25 / 13.78 / 15.8 | 0.01232 | 0.01412 |
| ref2 | trees_bottom | [removed] | 22 | 4.06 / 5.26 / 6.69 | 0.0047 | 0.00598 |
| ref2 | trees_mid_sides | [removed] | 10 | 0.0 / 0.95 / 2.38 | 0.00085 | 0.00213 |
| ref3 | canopy_top_left | [removed] | 6 | 8.33 / 8.55 / 8.83 | 0.00764 | 0.00789 |
| ref3 | arch_vista | [removed] | 7 | 0.0 / 0.2 / 2.23 | 0.00018 | 0.00199 |
| ref3 | pond_and_banks | [removed] | 23 | 1.21 / 2.26 / 4.26 | 0.00202 | 0.0038 |
| ref3 | foreground_bottom | [removed] | 10 | 3.51 / 4.14 / 7.53 | 0.0037 | 0.00673 |
| ref3 | foreground_left_reeds | [removed] | 9 | 2.57 / 3.65 / 8.09 | 0.00327 | 0.00723 |
| ref4 | castle | [removed] | 7 | 0.0 / 0.19 / 2.04 | 0.00017 | 0.00186 |
| ref4 | bushes_left_upper | [removed] | 13 | 1.75 / 2.0 / 2.73 | 0.00182 | 0.00249 |
| ref4 | bushes_left_lower | [removed] | 5 | 1.86 / 11.27 / 14.78 | 0.01027 | 0.01347 |
| ref4 | midground_valley | [removed] | 12 | 1.48 / 2.27 / 3.08 | 0.00207 | 0.00281 |
| ref4 | foreground_right_bush | [removed] | 12 | 6.6 / 8.82 / 18.04 | 0.00804 | 0.01645 |

| Image | Row-band median R (px), top to bottom | n per band |
|---|---|---|
| ref1 | [None, 4.84, 1.67, 2.57, 0.2, 0.71, 0.87, 1.57, 0.0, 2.06] | [0, 9, 11, 7, 8, 1, 4, 1, 1, 1] |
| ref2 | [None, 13.78, None, 0.19, 0.4, 2.35, 0.2, 3.84, 6.1, 5.69] | [0, 6, 0, 1, 6, 10, 5, 9, 9, 5] |
| ref3 | [7.17, 9.21, 8.55, 0.0, 0.73, 3.44, 1.21, 2.79, 4.08, None] | [1, 1, 4, 7, 22, 7, 8, 18, 11, 0] |
| ref4 | [1.57, 3.31, 2.6, 2.23, 1.66, 6.89, 0.19, 1.6, 25.03, None] | [6, 5, 6, 6, 10, 12, 9, 7, 4, 0] |

#### dof_agg_finfocus_step015.json (floors floors_infocus.json; min step 0.15)

| Image | Region | Box | n | R p25 / median / p75 | R/H median | R/H p75 |
|---|---|---|---|---|---|---|
| ref1 | house_facade | [removed] | 19 | 0.0 / 0.2 / 0.93 | 0.00018 | 0.00083 |
| ref1 | background_trees_left | [removed] | 6 | 2.39 / 3.02 / 3.61 | 0.00271 | 0.00324 |
| ref1 | background_trees_right | [removed] | 4 | 3.24 / 3.8 / 7.38 | 0.00341 | 0.00662 |
| ref1 | foreground_meadow | [removed] | 2 | 0.52 / 1.03 / 1.54 | 0.00092 | 0.00139 |
| ref2 | castle | [removed] | 9 | 0.2 / 0.2 / 5.35 | 0.00018 | 0.00478 |
| ref2 | sky_top_band | [removed] | 4 | 11.36 / 13.78 / 14.73 | 0.01232 | 0.01317 |
| ref2 | trees_bottom | [removed] | 21 | 4.12 / 5.63 / 6.88 | 0.00503 | 0.00615 |
| ref2 | trees_mid_sides | [removed] | 9 | 0.0 / 0.19 / 2.19 | 0.00017 | 0.00196 |
| ref3 | canopy_top_left | [removed] | 4 | 8.33 / 8.55 / 8.78 | 0.00764 | 0.00785 |
| ref3 | arch_vista | [removed] | 7 | 0.0 / 0.2 / 2.23 | 0.00018 | 0.00199 |
| ref3 | pond_and_banks | [removed] | 22 | 1.31 / 2.64 / 4.38 | 0.00236 | 0.00392 |
| ref3 | foreground_bottom | [removed] | 8 | 3.84 / 4.92 / 8.21 | 0.00439 | 0.00733 |
| ref3 | foreground_left_reeds | [removed] | 6 | 3.55 / 5.87 / 8.46 | 0.00525 | 0.00756 |
| ref4 | castle | [removed] | 7 | 0.0 / 0.19 / 2.04 | 0.00017 | 0.00186 |
| ref4 | bushes_left_upper | [removed] | 13 | 1.75 / 2.0 / 2.73 | 0.00182 | 0.00249 |
| ref4 | bushes_left_lower | [removed] | 4 | 8.85 / 13.02 / 14.78 | 0.01187 | 0.01347 |
| ref4 | midground_valley | [removed] | 11 | 1.4 / 2.12 / 3.03 | 0.00194 | 0.00276 |
| ref4 | foreground_right_bush | [removed] | 8 | 6.47 / 7.39 / 8.58 | 0.00674 | 0.00782 |

| Image | Row-band median R (px), top to bottom | n per band |
|---|---|---|
| ref1 | [None, 5.63, 1.21, 2.45, 0.2, 0.71, 0.87, 1.57, 0.0, 2.06] | [0, 6, 9, 6, 8, 1, 4, 1, 1, 1] |
| ref2 | [None, 13.78, None, None, 0.1, 2.35, 0.2, 3.84, 6.1, 7.69] | [0, 4, 0, 0, 4, 10, 5, 9, 9, 4] |
| ref3 | [None, None, 8.55, 0.0, 1.31, 3.98, 2.4, 2.79, 4.21, None] | [0, 0, 4, 7, 18, 6, 6, 16, 9, 0] |
| ref4 | [1.57, 3.31, 2.6, 2.23, 1.66, 7.24, 0.09, 0.8, None, None] | [6, 5, 6, 6, 10, 11, 8, 6, 0, 0] |

### T6 hand-picked edges (E1, floor 0)

| Image | Edge | Kind | sigma_total | R disc | R/H | r2 | line rms | step | Accepted (r2 >= 0.97, line rms <= max(1, 0.35 sigma)) |
|---|---|---|---|---|---|---|---|---|---|
| ref1 | chimney left edge vs sky | infocus | 1.298 | 2.348 | 0.00211 | 0.9988 | 1.045 | -0.1297 | no |
| ref1 | tower right edge vs dark trees | infocus | 2.415 | 4.291 | 0.00385 | 0.9991 | 2.76 | 0.0631 | no |
| ref1 | eave line: roof above, plaster below | infocus | 0.887 | 1.651 | 0.00148 | 0.9778 | 0.717 | 0.2593 | yes |
| ref1 | toolbar camera button body left edge | ui_pipeline | 0.685 | 1.234 | 0.00111 | 0.9995 | 0.582 | 0.1403 | yes |
| ref2 | left tower body, left edge vs background | infocus | 1.111 | 1.901 | 0.0017 | 0.9911 | 0.689 | 0.1553 | yes |
| ref2 | left tower body, right edge vs background | infocus | 0.957 | 1.719 | 0.00154 | 0.9349 | 1.514 | -0.0771 | no |
| ref2 | far hill crest vs bokeh band (left) | defocus_far | 8.539 | 16.016 | 0.01431 | 0.9803 | 2.861 | 0.1039 | yes |
| ref2 | far hill crest vs bokeh band (right) | defocus_far | 4.429 | 8.852 | 0.00791 | 0.64 | 3.326 | 0.0266 | no |
| ref3 | toolbar camera body left edge | ui_pipeline | 0.571 | 1.061 | 0.00095 | 0.9944 | 0.319 | 0.1406 | yes |
| ref3 | toolbar camera body bottom edge | ui_pipeline | 0.622 | 1.15 | 0.00103 | 0.9993 | 0.301 | 0.1408 | yes |
| ref3 | lily pad lower edge vs dark water (focal region) | infocus | 1.006 | 2.211 | 0.00198 | 0.6769 | 3.274 | -0.0261 | no |
| ref3 | mid-ground trunk left edge vs hazy background | midground | 0.565 | 1.072 | 0.00096 | 0.9544 | 0.291 | 0.2672 | no |
| ref3 | near reed bundle left edge (foreground) | defocus_near | 1.946 | 3.581 | 0.0032 | 0.9977 | 0.808 | -0.3503 | yes |
| ref3 | near reed bundle right edge (foreground) | defocus_near | 5.024 | 9.121 | 0.00815 | 0.9956 | 3.188 | 0.3685 | no |
| ref4 | tower left edge vs bright background | infocus | 1.768 | 3.142 | 0.00286 | 0.9986 | 1.987 | 0.3869 | no |
| ref4 | cliff base vs snow ground | defocus_mid | 5.775 | 10.93 | 0.00996 | 0.9925 | 2.522 | 0.7685 | no |
| ref4 | toolbar camera button body left edge | ui_pipeline | 0.896 | 1.57 | 0.00143 | 0.9968 | 1.11 | 0.1168 | no |
| ref4 | foreground bush left boundary vs dark cliff | defocus_near | 5.605 | 9.985 | 0.0091 | 0.9981 | 1.761 | -0.5728 | yes |

### T7 DoF cap rule per edge-selection variant (dof_cap.json)

| Variant | Near-field region medians, min-max (R/H) | Frame cap by the rule | Far/mid max (R/H) | Far default by the rule | Far rule if ref1 background counted |
|---|---|---|---|---|---|
| in-focus floor, |step| >= 0.15 (main) | 0.00439-0.01187 | 0.004 | 0.00194 | 0.002 | 0.003 |
| pipeline floor 0.65 px, |step| >= 0.15 | 0.00459-0.01187 | 0.004 | 0.00206 | 0.002 | 0.003 |
| in-focus floor, |step| >= 0.06 | 0.00327-0.01027 | 0.003 | 0.00207 | 0.002 | 0.004 |
| pipeline floor 0.65 px, |step| >= 0.06 | 0.00347-0.01027 | 0.003 | 0.00218 | 0.002 | 0.004 |

Proposed frame cap (lowest over variants): 0.003 (range over variants [0.003, 0.004]); far-field default: 0.002 (range [0.002, 0.002]). Pooled near-field edges: n 30, median 0.00737; median of region medians 0.00674. Owner sweep points: [0.002, 0.003, 0.004, 0.007].

### T8 eye-level and builder regions, main variant (in-focus floor, |step| >= 0.15)

R sorted in px. Interval: distribution-free order-statistic interval for the median (order statistics k and n+1-k, coverage = 1 - 2 P(Bin(n, 1/2) <= k-1)). "Not resolved": median R < 2 px, below what E1 resolves. "Floor region": the image's in-focus floor was taken from this region, so its median is near 0 by construction.

| Group | Image | Region | Box | n | R sorted (px) | Median R/H | Interval R/H (order stats; coverage) | Flags | Median R/H in the other variants |
|---|---|---|---|---|---|---|---|---|---|
| eye_level_near_field | ref3 | canopy_top_left | [removed] | 4 | [8.33, 8.33, 8.76, 8.85] | 0.00764 | 0.00744-0.00791 (1st-4th; 0.875) | - | 0.00775 / 0.00764 / 0.00775 |
| eye_level_near_field | ref3 | foreground_left_reeds | [removed] | 6 | [2.57, 3.51, 3.65, 8.09, 8.59, 11.04] | 0.00525 | 0.0023-0.00987 (1st-6th; 0.9688) | - | 0.00542 / 0.00327 / 0.00347 |
| eye_level_near_field | ref3 | foreground_bottom | [removed] | 8 | [3.05, 3.24, 4.04, 4.21, 5.63, 8.17, 8.33, 20.8] | 0.00439 | 0.0029-0.00744 (2nd-7th; 0.9297) | - | 0.00459 / 0.0037 / 0.00393 |
| eye_level_near_field | ref4 | foreground_right_bush | [removed] | 8 | [0.0, 6.23, 6.54, 6.61, 8.17, 8.33, 9.31, 11.49] | 0.00674 | 0.00568-0.00849 (2nd-7th; 0.9297) | - | 0.0068 / 0.00804 / 0.00808 |
| eye_level_near_field | ref4 | bushes_left_lower | [removed] | 4 | [1.6, 11.27, 14.78, 14.78] | 0.01187 | 0.00146-0.01347 (1st-4th; 0.875) | - | 0.01187 / 0.01027 / 0.01027 |
| eye_level_far_mid_field | ref3 | arch_vista | [removed] | 7 | [0.0, 0.0, 0.0, 0.2, 2.08, 2.37, 3.84] | 0.00018 | - | not resolved, floor region | 0.00143 / 0.00018 / 0.00143 |
| eye_level_far_mid_field | ref4 | castle | [removed] | 7 | [0.0, 0.0, 0.0, 0.19, 1.21, 2.87, 3.31] | 0.00017 | - | not resolved, floor region | 0.00074 / 0.00017 / 0.00074 |
| eye_level_far_mid_field | ref4 | midground_valley | [removed] | 11 | [0.0, 0.2, 1.22, 1.57, 1.59, 2.12, 2.42, 2.79, 3.27, 5.92, 7.24] | 0.00194 | - | - | 0.00206 / 0.00207 / 0.00218 |
| eye_level_far_mid_field | ref4 | bushes_left_upper | [removed] | 13 | [0.0, 0.91, 1.55, 1.75, 1.84, 1.9, 2.0, 2.17, 2.47, 2.73, 3.08, 3.84, 5.46] | 0.00182 | - | - | 0.00194 / 0.00182 / 0.00194 |
| eye_level_focal_region | ref3 | pond_and_banks | [removed] | 22 | [0.0, 0.0, 1.06, 1.1, 1.13, 1.28, 1.38, 1.51, 1.54, 1.94, 2.26, 3.02, 3.21, 3.44, 3.65, 4.0, 4.51, 4.65, 4.89, 5.35, 7.17, 9.21] | 0.00236 | - | - | 0.00267 / 0.00202 / 0.00239 |
| ref1_low_builder_background | ref1 | background_trees_left | [removed] | 6 | [0.75, 2.32, 2.57, 3.48, 3.65, 9.88] | 0.00271 | - | - | 0.00279 / 0.0032 / 0.00326 |
| ref1_low_builder_background | ref1 | background_trees_right | [removed] | 4 | [2.62, 3.44, 4.16, 17.01] | 0.00341 | - | - | 0.00345 / 0.0038 / 0.00383 |
| ref1_low_builder_focal_region | ref1 | house_facade | [removed] | 19 | [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2, 0.2, 0.2, 0.2, 0.59, 0.69, 0.71, 1.15, 1.22, 1.57, 1.67, 2.35] | 0.00018 | - | not resolved, floor region | 0.00069 / 0.00018 / 0.00069 |
| ref2_tilt_shift | ref2 | sky_top_band | [removed] | 4 | [5.35, 13.37, 14.2, 16.34] | 0.01232 | - | - | 0.0125 / 0.01232 / 0.0125 |
| ref2_tilt_shift | ref2 | trees_bottom | [removed] | 21 | [3.65, 3.8, 3.84, 3.84, 3.96, 4.12, 4.47, 4.65, 4.75, 4.89, 5.63, 5.69, 5.86, 6.1, 6.1, 6.88, 7.54, 8.0, 8.09, 9.69, 10.19] | 0.00503 | - | - | 0.0054 / 0.0047 / 0.00509 |
| ref2_tilt_shift | ref2 | castle | [removed] | 9 | [0.0, 0.0, 0.2, 0.2, 0.2, 0.6, 5.35, 14.2, 16.34] | 0.00018 | - | not resolved, floor region | 0.00154 / 0.00036 / 0.00194 |

Other variants in order: pipeline floor with |step| >= 0.15; in-focus floor with |step| >= 0.06; pipeline floor with |step| >= 0.06.

### T9 thin-lens consequences (dof_cap.json "thin_lens"; r(d)/H = a |1 - s/d|)

| a (far asymptote, R/H) | Cap C (R/H) | Near depth d/s where r reaches C |
|---|---|---|
| 0.001 | 0.002 | 0.333 |
| 0.001 | 0.003 | 0.25 |
| 0.001 | 0.004 | 0.2 |
| 0.002 | 0.003 | 0.4 |
| 0.002 | 0.004 | 0.333 |

| a | Height (px) | 0.5 px as R/H | Focus s / character depth keeping the character <= 0.5 px |
|---|---|---|---|
| 0.001 | 1080 | 0.000463 | 0.537-1.463 |
| 0.001 | 2160 | 0.000231 | 0.769-1.231 |
| 0.002 | 1080 | 0.000463 | 0.769-1.231 |
| 0.002 | 2160 | 0.000231 | 0.884-1.116 |

| a | Height (px) | Far asymptote (px) | Asymptote <= 0.5 px (needed by rev 3 AD-1 (iii) first-person and vista rule, <= 0.5 px at all depths >= 2 m)? | 0.5 px exceeded beyond d / s = |
|---|---|---|---|---|
| 0.001 | 1080 | 1.08 | no | 1.862 |
| 0.001 | 2160 | 2.16 | no | 1.301 |
| 0.002 | 1080 | 2.16 | no | 1.301 |
| 0.002 | 2160 | 4.32 | no | 1.131 |

With the focus on the character (s = character depth), the far field reaches these fractions of a: d = 1.5 s: 0.333; d = 2 s: 0.5; d = 4 s: 0.75; d = 10 s: 0.9.

### T10 threshold and box sensitivity: emitters (ref2), petals (ref1), flakes (ref4)

| Emitters: C min | L min | n | Frame share (%) | Hue of mean (deg) | Warm points (45-100 deg) |
|---|---|---|---|---|---|
| 0.02 | 0.25 | 4996 | 0.2237 | 347.8 | 0 |
| 0.02 | 0.3 | 4354 | 0.195 | 348.2 | 0 |
| 0.02 | 0.35 | 3530 | 0.1581 | 348.4 | 0 |
| 0.03 | 0.25 | 2179 | 0.0976 | 353.3 | 0 |
| 0.03 | 0.3 | 1970 | 0.0882 | 353.1 | 0 |
| 0.03 | 0.35 | 1655 | 0.0741 | 353.0 | 0 |
| 0.04 | 0.25 | 471 | 0.0211 | 355.9 | 0 |
| 0.04 | 0.3 | 440 | 0.0197 | 356.0 | 0 |
| 0.04 | 0.35 | 353 | 0.0158 | 355.7 | 0 |

| Petals: box | Hue lower bound | Lit L min | Shade L max | n lit / n shade | Hue shift (deg) | Shade / lit Y | db |
|---|---|---|---|---|---|---|---|
| [removed] | 330 | 0.62 | 0.52 | 3719 / 5148 | -17.5 | 0.249 | -0.0257 |
| [removed] | 330 | 0.62 | 0.52 | 1321 / 2579 | -30.2 | 0.272 | -0.0403 |
| [removed] | 340 | 0.62 | 0.52 | 3719 / 5025 | -16.5 | 0.249 | -0.0249 |
| [removed] | 345 | 0.62 | 0.52 | 3704 / 4837 | -15.4 | 0.25 | -0.024 |
| [removed] | 345 | 0.62 | 0.52 | 1321 / 2422 | -28.3 | 0.28 | -0.0388 |
| [removed] | 330 | 0.65 | 0.5 | 3055 / 4614 | -18.3 | 0.221 | -0.0273 |

| Flakes: case | Box | n | Per megapixel | d_eq p10 / p50 / p90 (px) | C median | Hue median |
|---|---|---|---|---|---|---|
| main (box from x [removed]) | [removed] | 30 | 125.0 | [3.91, 7.14, 9.15] | 0.0214 | 290.5 |
| original_box | [removed] | 48 | 187.5 | [3.06, 5.41, 8.88] | 0.0217 | 281.0 |
| original_box_ring_filter | [removed] | 39 | 152.3 | [3.19, 5.64, 8.85] | 0.0212 | 287.6 |
| main_box_ring_filter | [removed] | 29 | 120.8 | [3.91, 7.05, 9.27] | 0.0212 | 291.3 |

First-version box: 18 of its detections lie at x < [removed].
