#!/usr/bin/env bash
# Downloads the W-LIT assets (geometry only: three Poly Haven glTF 1k files and their .bin
# buffers, no textures) into DIR/<asset>/ and checks each file's pinned size and SHA-256.
# The pins are the same as in crates/vx-fixtures/src/lit.rs (a unit test there checks that
# this file lists them). The assets are not committed to the repository.
#
# Usage: tools/m1/fetch-w-lit.sh DIR
#
# Then: VX_W_LIT_DIR=DIR (vx-fixtures' W-LIT fixtures, fixture_stats, the Stage C harness).
#
# * Fail closed: every file is downloaded to a temporary name in its asset directory, checked
#   and only then renamed; on a size or SHA-256 mismatch the download is deleted and the script
#   exits 1. A file already present is checked and kept if it matches; if it does not match the
#   script exits 1 without touching it (delete it by hand to fetch it again).
# * The downloads are data: nothing in them is executed. Licence: Poly Haven publishes its
#   assets under CC0 1.0 (as stated to the project; polyhaven.com/license was not reachable from
#   the build VM, record 0011). URLs: the Poly Haven API's gltf.1k listing (api.polyhaven.com).
# * Needs curl and sha256sum (or shasum). Exit status: 0 if all six files match, 1 on a
#   mismatch or a failed download, 2 on usage errors.
set -euo pipefail

if [[ $# -ne 1 || "$1" == -* ]]; then
  sed -n '2,19p' "$0" >&2
  exit 2
fi
DIR=$1
PH=https://dl.polyhaven.org/file/ph-assets/Models/gltf

# asset  file  url-path  bytes  sha256
PINS="
modular_fort_01 modular_fort_01_1k.gltf 1k/modular_fort_01/modular_fort_01_1k.gltf 71433 829ac97d4c5c5672d3055d772e0ef4b545ad93cb4b639296f34e3ddf04cf9faf
modular_fort_01 modular_fort_01.bin 8k/modular_fort_01/modular_fort_01.bin 1288144 de86e71af4cd5b37006914a8e7ae7de59b245b73364317f1886285a6aa797f57
coastal_cliff_04 coastal_cliff_04_1k.gltf 1k/coastal_cliff_04/coastal_cliff_04_1k.gltf 2828 645cadf494f60e247434451af6a88291d3be3019aa0973d635596810b0fe2d11
coastal_cliff_04 coastal_cliff_04.bin 8k/coastal_cliff_04/coastal_cliff_04.bin 43704136 f7c3a18acc848552b91b0de931ba8439d5f2a8849bd0d4ac718878aa4a90abcf
modular_urban_apartments_facade modular_urban_apartments_facade_1k.gltf 1k/modular_urban_apartments_facade/modular_urban_apartments_facade_1k.gltf 270799 1a5a17dffd27fb9e1236dea7e51c4e0393a9d88ed0885a0621e67a37f80b27eb
modular_urban_apartments_facade modular_urban_apartments_facade.bin 8k/modular_urban_apartments_facade/modular_urban_apartments_facade.bin 8168772 f041e71b6bd31864f20dd64d3a82519454a603c300686161e0349ff44f838bf2
"

if command -v sha256sum >/dev/null; then
  sha() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null; then
  sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
  echo "fetch-w-lit.sh: sha256sum or shasum is needed" >&2
  exit 2
fi
command -v curl >/dev/null || { echo "fetch-w-lit.sh: curl is needed" >&2; exit 2; }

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

status=0
while read -r asset file path bytes sum; do
  [[ -n "$asset" ]] || continue
  mkdir -p "$DIR/$asset"
  dest="$DIR/$asset/$file"
  if [[ -e "$dest" ]]; then
    if why=$(check "$dest" "$bytes" "$sum"); then
      echo "fetch-w-lit: $asset/$file present, SHA-256 matches"
    else
      echo "fetch-w-lit: $asset/$file present but $why (not replaced; delete it to fetch again)" >&2
      status=1
    fi
    continue
  fi
  tmp="$dest.part.$$"
  rm -f "$tmp"
  echo "fetch-w-lit: $asset/$file <- $PH/$path"
  if ! curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
      --retry 3 --max-filesize $((bytes + 1)) -A 'vx-research-client' -o "$tmp" "$PH/$path"; then
    rm -f "$tmp"
    echo "fetch-w-lit: $asset/$file: download failed" >&2
    status=1
    continue
  fi
  if why=$(check "$tmp" "$bytes" "$sum"); then
    mv -f "$tmp" "$dest"
    echo "fetch-w-lit: $asset/$file ok ($bytes bytes, SHA-256 $sum)"
  else
    rm -f "$tmp"
    echo "fetch-w-lit: $asset/$file: $why; download deleted" >&2
    status=1
  fi
done <<<"$PINS"
exit $status
