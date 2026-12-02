# Throwaway (sandbox only): ../daemon-busy/denv.sh, plus: start_daemon passes DALLOC_WASTE (the
# waste layer's output file) and NODEFLAGS; mark also records the daemon's RSS and peak RSS
# (/proc/<pid>/status VmRSS, VmHWM, kB) and writes the phase name to $CUT for hprof.mjs.
. /home/user/probe/denv.sh
start_daemon() {
  local root=$1 v=${2:-gc} log=$3 port=${4:-9229} cd_=$(git -C $1 rev-parse --git-common-dir)
  case $cd_ in /*) ;; *) cd_=$1/$cd_ ;; esac
  mkdir -p $cd_/squeal
  (cd $cd_/squeal && DALLOC_WASTE=${DALLOC_WASTE:-} DALLOC_LOW=${DALLOC_LOW:-} setsid nohup node ${NODEFLAGS:-} --inspect-port=$port $CLI/squeal-$v.mjs daemon $root >> $log 2>&1 < /dev/null &)
}
kb() { awk -v k="$2:" '$1==k {print $2}' /proc/$1/status 2>/dev/null || echo 0; }
mark() {
  echo "{\"phase\":\"$3\",\"t\":$(date +%s%3N),\"m\":$(mticks $2),\"p\":$(pticks $2),\"rss\":$(kb $2 VmRSS),\"hwm\":$(kb $2 VmHWM)}" >> $1
  [ -n "${CUT:-}" ] && echo "$3" > $CUT
  return 0
}
# install: --prefer-offline (the forks' pnpm metadata cache did not hold every package's metadata,
# so --offline failed with ERR_PNPM_NO_OFFLINE_META); the store setup.sh filled still serves the files.
install() { ( cd $1 && env -u XDG_CACHE_HOME -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_RUNTIME_DIR COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile --prefer-offline > $2 2>&1 ) || { echo "install failed: $2"; exit 1; }; }
