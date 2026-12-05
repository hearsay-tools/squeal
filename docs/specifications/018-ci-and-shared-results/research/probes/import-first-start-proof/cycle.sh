#!/bin/sh
# Throwaway: one fresh-store cycle of the first-start proof (row 018-80).
# W=<scratch> sh cycle.sh <version> <label>
# The caller sets the setup first (A's .ai/qa/test-env.json present or not)
# and moves any earlier store aside. Steps: 1. the writer B starts eager,
# walks every test file and stores its lists, never fetches, and is stopped.
# 2. A starts dormant and imports the export of its start point; status is
# read every 10 s until 3 equal reads (first start). 3. A is stopped and
# started again; status until 3 equal reads (after restart).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/env.sh"
v=$1 label=$2
store=$W/clone/.git/squeal/store.sqlite
out=$W/out/$label; mkdir -p "$out"
[ ! -e "$W/clone/.git/squeal" ] || { echo "store exists: move it aside first" >&2; exit 2; }
echo "setup: test-env.json in A: $([ -e "$W/a/.ai/qa/test-env.json" ] && echo yes || echo no)"
poll() { # <tag>: status until current count, imports and reasons hold for 3 reads
  last= same=0 t0=$(date +%s)
  for _ in $(seq 1 40); do
    sleep 10
    sq "$v" a status --full --json > "$out/$1.json"
    now=$(node -e 'const j=JSON.parse(require("fs").readFileSync(process.argv[1]));const i=j.imports??[];console.log(j.testFileCounts.current+"/"+j.remoteState+"/"+(j.testsByPhase?.running)+"/"+i.map(x=>x.currentFiles+JSON.stringify(x.notCurrent)).join(";")+"/"+i.length)' "$out/$1.json")
    echo "  $(date -u +%T) +$(( $(date +%s) - t0 ))s current/remote/running/import/n $now"
    if [ "$now" = "$last" ] && [ "${now##*/}" != 0 ]; then same=$((same + 1)); else same=0; fi
    last=$now
    [ "$same" -lt 2 ] || return 0
  done
  echo "  not stable after 40 reads" >&2
}
load_ok
sq "$v" b start > /dev/null
prev=0
for _ in $(seq 1 60); do
  sleep 5
  n=$(node -e 'const {DatabaseSync}=require("node:sqlite");try{console.log(new DatabaseSync(process.argv[1],{readOnly:true}).prepare("select count(*) n from test_files").get().n)}catch{console.log(0)}' "$store" 2>/dev/null)
  if [ "$n" -gt 2000 ] && [ "$n" = "$prev" ] && grep -qs "CI results" "$W"/clone/.git/squeal/logs/daemon-*.log; then break; fi
  prev=$n
done
echo "writer test_files rows: $n"
node "$here/store.mjs" "$store" > "$out/writer-store.json"
sq "$v" b stop > /dev/null
sleep 2
load_ok
echo "A first start $(date -u +%T)"
sq "$v" a start > /dev/null
poll first
sq "$v" a status --full > "$out/first.txt"
sq "$v" a status > "$out/first-plain.txt"
node "$here/count.mjs" "$store" a "$out/first.json" > "$out/count-first.json"
sq "$v" a stop > /dev/null
sleep 2
load_ok
echo "A restart $(date -u +%T)"
sq "$v" a start > /dev/null
poll restart
sq "$v" a status --full > "$out/restart.txt"
node "$here/count.mjs" "$store" a "$out/restart.json" > "$out/count-restart.json"
node "$here/store.mjs" "$store" a > "$out/store-restart.json"
sq "$v" a stop > /dev/null
grep -h "CI results\|dormant listing\|import" "$W"/clone/.git/squeal/logs/daemon-*.log | cut -c1-220 > "$out/log-lines.txt" || true
wc -l < "$out/log-lines.txt"
