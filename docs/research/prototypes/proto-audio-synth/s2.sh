#!/bin/bash
# usage: s2.sh outname "query"
out=$1; q=$(python3 -c "import urllib.parse,sys;print(urllib.parse.quote(sys.argv[1]))" "$2")
for i in 1 2 3 4 5 6; do
  curl -s "https://api.semanticscholar.org/graph/v1/paper/search?query=$q&fields=title,year,venue,abstract,externalIds,url,authors&limit=3" > "$out.json"
  if ! grep -q '"code": "429"' "$out.json"; then break; fi
  sleep $((i*4))
done
python3 - "$out.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1]))
for p in d.get('data',[]):
    print('##',p.get('year'),p.get('title'),'|',p.get('venue'),'|',p.get('externalIds'),'|',p.get('url'))
    print('  authors:',', '.join(a['name'] for a in p.get('authors',[])[:6]))
    print('  ABSTRACT:',(p.get('abstract') or '')[:1500])
PY
