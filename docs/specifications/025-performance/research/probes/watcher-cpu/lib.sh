# Throwaway: one measured window per change. Sourced after env.sh.
# ROOTS: the worktrees whose daemons are measured (the first one is changed).
# window <tag> <action...>: snapshot every daemon's main/process ticks and counts, run the action,
# wait until the changed daemon's main thread is quiet (no tick for QUIET s, at most MAXW s), snapshot again.
QUIET=${QUIET:-5}; MAXW=${MAXW:-420}
snap() { # <file> : one JSON line per daemon
  local f=$1 r; : > $f
  for r in $ROOTS; do local d=$(daemon_pid $r)
    echo "{\"root\":\"$r\",\"pid\":$d,\"t\":$(date +%s%3N),\"m\":$(mticks $d),\"p\":$(pticks $d),\"c\":$(cat $P/counts/counts-$d.json 2>/dev/null || echo null)}" >> $f
  done
}
wait_quiet() { # <pid> <started-ms>
  local d=$1 s=$2 last=$(mticks $1) still=0
  while :; do sleep 1; local now=$(mticks $d) el=$(( $(date +%s%3N) - s ))
    if [ $((now - last)) -le ${QTICKS:-4} ]; then still=$((still + 1)); else still=0; fi
    last=$now
    if [ $still -ge $QUIET ] && [ $el -ge 4000 ]; then
      # Tests run in child processes while the main thread idles: quiet also needs no run in flight.
      [ "$(node $PR/running.mjs ${STORE:-$R/.git/squeal/store.sqlite} $s)" = 0 ] && return 0
      still=0
    fi
    [ $el -ge $((MAXW * 1000)) ] && return 1
  done
}
window() {
  local tag=$1; shift; local first=${ROOTS%% *}
  sleep 1.5; snap $O/$tag.before
  local s=$(date +%s%3N)
  ( cd $first && eval "$@" ) > $O/$tag.action.log 2>&1
  local a=$(date +%s%3N)
  # WAITRUN: kinds that queue tests wait for the first run to start (catch-up waits 120 s of quiet).
  if [ -n "${WAITRUN:-}" ] && [[ $tag =~ $WAITRUN ]]; then
    while [ "$(node $PR/running.mjs ${STORE:-$first/.git/squeal/store.sqlite} $s started)" = 0 ] && [ $(( $(date +%s%3N) - s )) -lt $((${RUNMAX:-200} * 1000)) ]; do sleep 2; done
  fi
  wait_quiet $(daemon_pid $first) $s; local ok=$?
  sleep 1.2; snap $O/$tag.after
  echo "{\"tag\":\"$tag\",\"start\":$s,\"actionEnd\":$a,\"end\":$(date +%s%3N),\"quiet\":$ok}" >> $O/windows.jsonl
}
# settle: wait for quiet, then past the next idle pass, so a window does not hold one.
settle() { wait_quiet $(daemon_pid ${ROOTS%% *}) $(date +%s%3N); sleep ${1:-35}; }
