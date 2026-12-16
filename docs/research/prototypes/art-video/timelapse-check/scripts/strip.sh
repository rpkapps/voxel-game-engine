#!/bin/bash
# usage: strip.sh OUTDIR frameN [frameN ...] ; writes OUTDIR/strip_N.png with frames N-3..N+2 at 400x225
V="/mnt/user-data/uploads/30afae53-7df0-4b81-91f9-2c5c5c8bcd36/Tiny Glade Timelapse： French Village 10H [JYEiXxkCae0].mp4"
out=$1; shift
for N in "$@"; do
  t=$(python3 -I -c "print('%.4f' % (($N-3)/30.0 - 0.001))")
  ffmpeg -nostdin -v error -y -ss "$t" -i "$V" -an -frames:v 1 -vf "scale=400:225,tile=3x2:padding=2" "$out/strip_$N.png"
done
