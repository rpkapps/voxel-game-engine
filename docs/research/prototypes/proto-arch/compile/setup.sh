#!/bin/bash
# creates one crate per candidate; fetch only
set -u
cd "$(dirname "$0")"
while IFS='|' read -r name deps; do
  [ -z "$name" ] && continue
  mkdir -p "c_$name/src"
  printf '[package]\nname = "c_%s"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\n' "$name" > "c_$name/Cargo.toml"
  echo "$deps" | tr ';' '\n' | sed 's/^ *//' >> "c_$name/Cargo.toml"
  echo 'fn main() {}' > "c_$name/src/main.rs"
  (cd "c_$name" && cargo fetch -q 2>&1 | tail -3 && echo "fetched $name")
done < deps.txt
