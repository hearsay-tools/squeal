# Throwaway, sourced after ../watcher-cpu/env.sh and ../watch-count/lib-wc.sh: start_wc for this
# probe's tags. bef = squeal--v0.1.735, aft = the candidate (0.1.736); a tag ending in 22 runs on
# Node 22.19.0, else 26.13.0. The daemon starts as `ensure` spawns it, with count.mjs preloaded,
# from its own plugin copy; stderr (the WCPU lines) to ${WCLOG:-$P/wc/<tag>/daemon.out}.
start_wc() {
  local tag=$1 root=${2:-$R} v=${1%22} nodev=26.13.0
  [ "$tag" != "$v" ] && nodev=22.19.0
  local bin=$NVM_DIR/versions/node/v$nodev/bin/node cli=/home/user/plugin-$v/dist/cli cd_=$(git -C $root rev-parse --git-common-dir)
  case $cd_ in /*) ;; *) cd_=$root/$cd_ ;; esac
  mkdir -p $cd_/squeal $P/wc/$tag
  (cd $cd_/squeal && COUNT_DIR=$P/counts setsid nohup $bin --import $PR/count.mjs $cli/squeal-wc$v.mjs daemon $root >> ${WCLOG:-$P/wc/$tag/daemon.out} 2>&1 < /dev/null &)
}
