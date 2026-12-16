#!/bin/bash
# usage: sheet.sh trailer n0 n1 step cols tilew out.jpg [crop w:h:x:y]
# Tiles every step-th frame from n0..n1 (exact frame numbers), labelled with source frame n and time.
T=$1; N0=$2; N1=$3; ST=$4; C=$5; TW=$6; OUT=$7; CROP=$8
SV=/tmp/claude-0/s/285910156668/scratchpad/steamvid
if [ $T = featured ]; then IN=$SV/trailer_featured/trailer_featured.mp4; else IN=$SV/trailer_gamescom2023/trailer_gamescom2023.mp4; fi
CNT=$(( (N1-N0)/ST + 1 )); R=$(( (CNT + C - 1)/C ))
FONT=/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf
CF=""; if [ -n "$CROP" ]; then CF="crop=$CROP,"; fi
ffmpeg -hide_banner -loglevel error -y -i $IN -an -vf "select='between(n\,$N0\,$N1)*not(mod(n-$N0\,$ST))',${CF}scale=$TW:-2,drawtext=fontfile=$FONT:text='n%{eif\:$N0+n*$ST\:d} %{eif\:($N0+n*$ST)*1000/60\:d}ms':x=3:y=3:fontsize=16:fontcolor=yellow:box=1:boxcolor=black@0.6,tile=${C}x${R}:padding=2" -fps_mode passthrough -frames:v 1 -q:v 3 $OUT
