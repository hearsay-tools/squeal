#!/bin/sh
# Throwaway: one proof cycle on a fresh store of the proof clone.
# W=<scratch> sh cycle.sh <version> <writer worktree b|c> <label>
# 1. The writer starts eager (walks every test file, stores its lists), never
#    fetches, and is stopped. 2. A starts dormant and imports the export of its
#    start point. 3. A is stopped and started again, so its dormant keys are
#    read from a store that now holds CI's observed entries. Status and counts
#    are saved after steps 2 and 3. The caller moves the store aside afterwards.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/env.sh"
v=$1 writer=$2 label=$3
store=$W/clone/.git/squeal/store.sqlite
[ ! -e "$W/clone/.git/squeal" ] || { echo "store exists: move it aside first" >&2; exit 2; }
poll() { # <worktree> <out>: status until the current count holds for 3 reads
  last= same=0
  for _ in $(seq 1 30); do
    sleep 10
    sq "$v" "$1" status --full --json > "$2"
    now=$(node -e 'const j=JSON.parse(require("fs").readFileSync(process.argv[1]));console.log(j.testFileCounts.current+"/"+j.remoteState+"/"+(j.testsByPhase?.running)+"/"+((j.imports??[]).length))' "$2")
    echo "  $(date -u +%T) current/remote/running/imports $now"
    if [ "$now" = "$last" ] && [ "${now##*/}" != 0 ]; then same=$((same + 1)); else same=0; fi
    last=$now
    [ "$same" -lt 2 ] || return 0
  done
}
load_ok
sq "$v" "$writer" start > /dev/null
for _ in $(seq 1 60); do
  sleep 5
  grep -qs "CI results" "$W"/clone/.git/squeal/logs/daemon-*.log && break
done
node "$here/store.mjs" "$store" > "$W/$label-writer-store.json"
sq "$v" "$writer" stop > /dev/null
sleep 2
load_ok
sq "$v" a start > /dev/null
poll a "$W/$label-start1.json"
node "$here/count.mjs" "$store" a "$W/$label-start1.json" > "$W/$label-count1.json"
sq "$v" a stop > /dev/null
sleep 2
load_ok
sq "$v" a start > /dev/null
poll a "$W/$label-start2.json"
sq "$v" a status --full > "$W/$label-start2.txt"
node "$here/count.mjs" "$store" a "$W/$label-start2.json" > "$W/$label-count2.json"
node "$here/store.mjs" "$store" a > "$W/$label-store2.json"
sq "$v" a stop > /dev/null
grep -h "CI results\|dormant listing" "$W"/clone/.git/squeal/logs/daemon-*.log | cut -c1-200
