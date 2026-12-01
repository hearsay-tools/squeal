# Throwaway, sourced after ../watcher-cpu/env.sh: starts and stops one variant's daemon on $R.
# start_wc <tag>: squeal-wc<variant>.mjs daemon, as `ensure` spawns it, with count.mjs preloaded,
# on Node 22.19.0 for the "...22" tags, else 26.13.0. stderr (the WCPU lines) to $P/wc/<tag>/daemon.out.
start_wc() {
  local tag=$1 root=${2:-$R} v=${1%22} nodev=26.13.0
  [ "$tag" != "$v" ] && nodev=22.19.0
  local bin=$NVM_DIR/versions/node/v$nodev/bin/node cd_=$(git -C $root rev-parse --git-common-dir)
  case $cd_ in /*) ;; *) cd_=$root/$cd_ ;; esac
  mkdir -p $cd_/squeal $P/wc/$tag
  (cd $cd_/squeal && COUNT_DIR=$P/counts setsid nohup $bin --import $PR/count.mjs $CLI/squeal-wc$v.mjs daemon $root >> ${WCLOG:-$P/wc/$tag/daemon.out} 2>&1 < /dev/null &)
}
stop_wc() { # [root]
  local root=${1:-$R} d; d=$(daemon_pid $root)
  [ -n "$d" ] && kill $d; for _ in $(seq 1 60); do [ -e /proc/$d ] || break; sleep 0.5; done
}
# wait_watch <log>: until the log holds one more WCPU "watch" line than when called (at most 300 s), then 15 s.
wait_watch() {
  local log=$1 n0; n0=$(grep -c '"k":"watch"' $log 2>/dev/null); n0=${n0:-0}
  for _ in $(seq 1 300); do [ "$(grep -c '"k":"watch"' $log 2>/dev/null)" -gt "$n0" ] && break; sleep 1; done
  sleep 15
}
