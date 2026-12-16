Commands (run from /tmp/claude-0/s/285910156668/scratchpad/timelapse/build), VIDEO = the uploaded mp4:
1. ffmpeg -v error -nostdin -i VIDEO -an -vf "scale=96:54:flags=area,format=rgb24" -f rawvideo data/small_96x54_all.rgb
2. ffmpeg -v error -nostdin -i VIDEO -an -filter_complex "[0:v]split=2[a][b];[a]fps=0.2[a1];[b]fps=1,scale=640:360:flags=area[b1]" \
     -map "[a1]" -q:v 2 -start_number 0 frames/full5s/f_%04d.jpg -map "[b1]" -q:v 3 -start_number 0 frames/s1/s_%04d.jpg
   NOTE: fps filter keeps the LAST input frame of each output interval: f_k is at t = 5k + 2.467 s (verified by
   scripts/matchtime.py: k=10,39,70,100,130 matched frames 150k+74 with min error).
3. contact sheets: for k in 0..7: ffmpeg -start_number 20k -i frames/full5s/f_%04d.jpg -frames:v 1
     -vf "scale=384:216,drawtext=...(20k+n)*5+2.47 s...,tile=5x4:padding=4" sheets/sheet5s_0k.jpg
4. python3 -I scripts/cuts.py data/small_96x54_all.rgb data ; python3 -I scripts/cuts2.py data/small_96x54_all.rgb data/signals.npz data/cuts2.json
