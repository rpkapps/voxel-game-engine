#!/bin/bash
# Usage: strip.sh OUT.png t1 t2 ... (each frame 384x216, labelled with its time; hstack)
V="/mnt/user-data/uploads/30afae53-7df0-4b81-91f9-2c5c5c8bcd36/Tiny Glade Timelapse： French Village 10H [JYEiXxkCae0].mp4"
F=/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf
out=$1; shift
args=(); fc=""; i=0
for t in "$@"; do
  args+=(-ss "$t" -i "$V")
  fc+="[$i:v]trim=end_frame=1,scale=384:216,drawtext=fontfile=$F:text='$t':x=3:y=3:fontsize=16:fontcolor=yellow:box=1:boxcolor=black@0.7[v$i];"
  i=$((i+1))
done
ins=""; for ((k=0;k<i;k++)); do ins+="[v$k]"; done
ffmpeg -v error -nostdin -y "${args[@]}" -filter_complex "${fc}${ins}hstack=inputs=$i" -frames:v 1 "$out"
