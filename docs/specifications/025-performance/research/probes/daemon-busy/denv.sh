# Throwaway probe environment for daemon-busy (sandbox only): Node 26.13.0, the probe's own XDG dirs,
# no harness variables. Sourced by the scenario scripts.
export NVM_DIR=$HOME/.nvm; . $NVM_DIR/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
P=/home/user/p; PR=/home/user/probe
export XDG_CONFIG_HOME=$P/xdg/config XDG_STATE_HOME=$P/xdg/state XDG_CACHE_HOME=$P/xdg/cache XDG_RUNTIME_DIR=$P/xdg/run
mkdir -p $XDG_CONFIG_HOME/squeal $XDG_STATE_HOME $XDG_CACHE_HOME $XDG_RUNTIME_DIR $P/out && chmod 700 $XDG_RUNTIME_DIR
unset CLAUDECODE CODEX_SESSION_ID PI_SESSION_ID OPENCODE_SESSION_ID ANTIGRAVITY_CONVERSATION_ID
CLI=/home/user/plugin/dist/cli
S="node $CLI/squeal.mjs"
R=/home/user/repo
STORE=$R/.git/squeal/store.sqlite
# start_daemon <root> <variant> <log> [port]: the daemon as `ensure` spawns it (cwd the common dir's
# squeal folder); with a port, the inspector SIGUSR1 opens listens there (prof.mjs needs it per daemon).
# NODEFLAGS: extra node options for the daemon only (the garbage-collector option of question 5).
start_daemon() {
  local root=$1 v=${2:-instr} log=$3 port=${4:-9229} cd_=$(git -C $1 rev-parse --git-common-dir)
  case $cd_ in /*) ;; *) cd_=$1/$cd_ ;; esac
  mkdir -p $cd_/squeal
  (cd $cd_/squeal && setsid nohup node ${NODEFLAGS:-} --inspect-port=$port $CLI/squeal-$v.mjs daemon $root >> $log 2>&1 < /dev/null &)
}
daemon_pid() { pgrep -f "squeal-[a-z0-9+]*\.mjs daemon $1\$" | head -1; }
# install <worktree> <log>: dependencies offline from the store setup.sh filled (outside the probe's XDG dirs).
install() { ( cd $1 && env -u XDG_CACHE_HOME -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_RUNTIME_DIR COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile --offline > $2 2>&1 ) || { echo "install failed: $2"; exit 1; }; }
mticks() { awk '{print $14+$15}' /proc/$1/task/$1/stat 2>/dev/null || echo 0; }
pticks() { awk '{print $14+$15}' /proc/$1/stat 2>/dev/null || echo 0; }
# mark <file> <pid> <name>: one phase boundary: wall ms, main-thread and process ticks.
mark() { echo "{\"phase\":\"$3\",\"t\":$(date +%s%3N),\"m\":$(mticks $2),\"p\":$(pticks $2)}" >> $1; }
# quiet <pid> <secs> <max>: until the main thread used at most 4 ticks a second for <secs> s and no run is in flight.
quiet() {
  local d=$1 need=${2:-5} max=${3:-900} last=$(mticks $1) still=0 s=$(date +%s)
  while :; do sleep 1; local now=$(mticks $d)
    if [ $((now - last)) -le 4 ]; then still=$((still + 1)); else still=0; fi; last=$now
    if [ $still -ge $need ] && [ "$(node $PR/running.mjs $STORE $(( ($(date +%s) - 600) * 1000 )))" = 0 ]; then return 0; fi
    [ $(( $(date +%s) - s )) -ge $max ] && return 1
  done
}
