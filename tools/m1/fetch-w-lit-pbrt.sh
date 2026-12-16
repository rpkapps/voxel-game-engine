#!/usr/bin/env bash
# Populates DIR/pbrt-v4-scenes/ with the files of the pbrt-v4-scenes repository that the
# W-LIT-BATH and W-LIT-BISTRO fixtures read (crates/vx-fixtures/src/lit_pbrt.rs), checking each
# file's pinned size and SHA-256 (tools/m1/w-lit-pbrt.pins: commit 30cf4a0, 1,731 files, scene
# and geometry files plus three licence and readme documents; no texture). Nothing is committed.
#
# Usage: tools/m1/fetch-w-lit-pbrt.sh DIR [--from CLONE]
#   --from CLONE  copy from an existing checkout of https://github.com/mmp/pbrt-v4-scenes
#                 (no network; git is not run in CLONE, its .git/HEAD is only read as text)
#   otherwise     a partial (blob:none), sparse clone of that repository into a temporary
#                 directory under DIR, checked out at the pinned commit with only the pinned
#                 paths, then copied as with --from and deleted
# Then: VX_W_LIT_DIR=DIR (the same variable as tools/m1/fetch-w-lit.sh; both can share DIR).
#
# * Fail closed: each file is copied to a temporary name, checked, and only then renamed into
#   DIR/pbrt-v4-scenes/<path>; on a size or SHA-256 mismatch, a missing file or a symbolic link
#   the copy is deleted and the script exits 1. A file already present is checked and kept if it
#   matches; if not, the script exits 1 without touching it (delete it to fetch it again).
# * The files are data: nothing in them is executed (the fixture's readers parse them).
# * Licences, as the repository states them (record 0013 quotes them in full):
#   - contemporary-bathroom: README.md: "A model of a contemporary bathroom, courtesy of Mareck
#     via Blend Swap (blendswap.com/blend/13303). CC Zero (Public Domain) license." Its link is
#     the Public Domain Mark 1.0 page; the folder has no licence file. Stated, not independently
#     verified.
#   - bistro: CC BY 4.0 (bistro/LICENSE.txt, full text). Attribution (bistro/README.txt):
#     "Amazon Lumberyard Bistro, Open Research Content Archive (ORCA)", Amazon Lumberyard, 2017,
#     http://developer.nvidia.com/orca/amazon-lumberyard-bistro; converted to pbrt-v4 in
#     mmp/pbrt-v4-scenes. The pbrt copy is the Bistro EXTERIOR (2,832,120 triangles, README.txt's
#     "Exterior" count).
# * Needs sha256sum (or shasum); the clone mode also needs git. Exit status: 0 if every pinned
#   file matches, 1 on a mismatch or failure, 2 on usage errors.
set -euo pipefail

usage() {
  sed -n '2,31p' "$0" >&2
  exit 2
}
[[ $# -eq 1 || ($# -eq 3 && "$2" == "--from") ]] || usage
[[ "$1" != -* ]] || usage
DIR=$1
FROM=${3:-}
HERE=$(cd "$(dirname "$0")" && pwd)
PINS="$HERE/w-lit-pbrt.pins"
REPO=https://github.com/mmp/pbrt-v4-scenes

if command -v sha256sum >/dev/null; then
  sha() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null; then
  sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
  echo "fetch-w-lit-pbrt.sh: sha256sum or shasum is needed" >&2
  exit 2
fi

COMMIT=$(sed -n 's/^commit \([0-9a-f]\{40\}\)$/\1/p' "$PINS")
[[ ${#COMMIT} -eq 40 ]] || { echo "fetch-w-lit-pbrt.sh: no commit line in $PINS" >&2; exit 2; }

# check FILE BYTES SHA256: prints nothing and succeeds iff both match.
check() {
  local got_bytes got_sha
  got_bytes=$(wc -c <"$1" | tr -d ' ')
  if [[ "$got_bytes" != "$2" ]]; then
    echo "size $got_bytes, pinned $2"
    return 1
  fi
  got_sha=$(sha "$1")
  if [[ "$got_sha" != "$3" ]]; then
    echo "SHA-256 $got_sha, pinned $3"
    return 1
  fi
}

mkdir -p "$DIR"
CLONE_TMP=""
cleanup() { [[ -z "$CLONE_TMP" ]] || rm -rf "$CLONE_TMP"; }
trap cleanup EXIT

if [[ -n "$FROM" ]]; then
  SRC=$FROM
  # The checkout's commit, read as text (informational: the content check below decides).
  head=""
  if [[ -f "$SRC/.git/HEAD" ]]; then
    head=$(head -c 200 "$SRC/.git/HEAD" | head -n 1)
    if [[ "$head" == "ref: "* ]]; then
      ref=${head#ref: }
      if [[ -f "$SRC/.git/$ref" ]]; then
        head=$(head -c 41 "$SRC/.git/$ref" | head -n 1)
      else
        head=$(grep -m1 " $ref\$" "$SRC/.git/packed-refs" 2>/dev/null | cut -c1-40 || true)
      fi
    fi
  fi
  if [[ "$head" == "$COMMIT" ]]; then
    echo "fetch-w-lit-pbrt: $SRC is at the pinned commit $COMMIT"
  else
    echo "fetch-w-lit-pbrt: $SRC is at '${head:-unknown}', not $COMMIT; checking contents anyway"
  fi
else
  command -v git >/dev/null || { echo "fetch-w-lit-pbrt.sh: git is needed (or use --from)" >&2; exit 2; }
  CLONE_TMP=$(mktemp -d "$DIR/.pbrt-v4-scenes-clone.XXXXXX")
  SRC="$CLONE_TMP/repo"
  echo "fetch-w-lit-pbrt: partial sparse clone of $REPO into $SRC"
  git -c advice.detachedHead=false clone --quiet --filter=blob:none --no-checkout --sparse "$REPO" "$SRC"
  sed -n 's|^file \([^ ]*\) .*$|/\1|p' "$PINS" | git -C "$SRC" sparse-checkout set --no-cone --stdin
  git -C "$SRC" -c advice.detachedHead=false -c core.symlinks=false checkout --quiet --detach "$COMMIT"
fi

OUT="$DIR/pbrt-v4-scenes"
status=0
n=0
while read -r kind path bytes sum; do
  [[ "$kind" == "file" ]] || continue
  n=$((n + 1))
  case "/$path/" in
    */../* | */./* | *//*) echo "fetch-w-lit-pbrt: bad pinned path $path" >&2; exit 2 ;;
  esac
  dest="$OUT/$path"
  if [[ -e "$dest" ]]; then
    if why=$(check "$dest" "$bytes" "$sum"); then
      continue
    fi
    echo "fetch-w-lit-pbrt: $path present but $why (not replaced; delete it to fetch again)" >&2
    status=1
    continue
  fi
  src="$SRC/$path"
  if [[ -L "$src" || ! -f "$src" ]]; then
    echo "fetch-w-lit-pbrt: $path missing or not a regular file in $SRC" >&2
    status=1
    continue
  fi
  mkdir -p "$(dirname "$dest")"
  tmp="$dest.part.$$"
  rm -f "$tmp"
  cp "$src" "$tmp"
  if why=$(check "$tmp" "$bytes" "$sum"); then
    mv "$tmp" "$dest"
  else
    rm -f "$tmp"
    echo "fetch-w-lit-pbrt: $path: $why (not kept)" >&2
    status=1
  fi
done <"$PINS"

if [[ $status -eq 0 ]]; then
  echo "fetch-w-lit-pbrt: all $n pinned files present in $OUT, sizes and SHA-256 match"
else
  echo "fetch-w-lit-pbrt: FAILED: some of the $n pinned files are missing or do not match" >&2
fi
exit $status
