#!/bin/bash
# Throwaway probe (row 025-47): one named wait in the scratch clone, with the
# heartbeat kept fresh, its CPU, RSS and file writes from /usr/bin/time, and
# (with a timed bundle) its SQL per statement in <outdir>/sql.json.
# Usage: SCRATCH=<dir with repo/> WT_ID=<scratch worktree id> run-wait.sh <bundle> <outdir> <wait ms> <paths...>
# NODE_EXTRA="--cpu-prof --cpu-prof-dir=<dir>" adds a CPU profile.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
B=$1; O=$2; MS=$3; shift 3
mkdir -p "$O"
node "$HERE/heartbeat.mjs" "$SCRATCH/repo/.git/squeal/store.sqlite" "$WT_ID" "$SCRATCH/no-daemon.sock" 2000 2>/dev/null &
HB=$!
cd "$SCRATCH/repo"
SQL_TIMING_OUT=$O/sql.json /usr/bin/time -v node ${NODE_EXTRA:-} "$B" status --wait "$MS" "$@" > "$O/out.txt" 2> "$O/time.txt"
kill $HB
grep -E "User time|System time|Percent|Elapsed|Maximum res|File system outputs" "$O/time.txt"
