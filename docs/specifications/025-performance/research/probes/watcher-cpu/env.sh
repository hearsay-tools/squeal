# Throwaway probe environment: Node 26.13.0, XDG dirs of the probe's own, no harness variables.
export NVM_DIR=$HOME/.nvm; . $NVM_DIR/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
P=/home/user/p; PR=/home/user/probe
export XDG_CONFIG_HOME=$P/xdg/config XDG_STATE_HOME=$P/xdg/state XDG_CACHE_HOME=$P/xdg/cache XDG_RUNTIME_DIR=$P/xdg/run
mkdir -p $XDG_CONFIG_HOME/squeal $XDG_STATE_HOME $XDG_CACHE_HOME $XDG_RUNTIME_DIR $P/counts && chmod 700 $XDG_RUNTIME_DIR
unset CLAUDECODE CODEX_SESSION_ID PI_SESSION_ID OPENCODE_SESSION_ID ANTIGRAVITY_CONVERSATION_ID
CLI=/home/user/plugin/dist/cli
S="node $CLI/squeal.mjs"
R=/home/user/repo
# start_daemon <root> <variant>: the daemon as `ensure` spawns it, with the counter preloaded.
start_daemon() {
  local root=$1 v=${2:-instr} cd_=$(git -C $1 rev-parse --git-common-dir)
  case $cd_ in /*) ;; *) cd_=$1/$cd_ ;; esac
  mkdir -p $cd_/squeal
  (cd $cd_/squeal && COUNT_DIR=$P/counts setsid nohup node --import $PR/count.mjs $CLI/squeal-$v.mjs daemon $root >> $P/daemon-$(basename $root).out 2>&1 < /dev/null &)
}
daemon_pid() { pgrep -f "squeal-[a-z0-9]*\.mjs daemon $1\$" | head -1; }
# Main-thread CPU ticks (utime+stime, 1/100 s) of pid.
mticks() { awk '{print $14+$15}' /proc/$1/task/$1/stat; }
pticks() { awk '{print $14+$15}' /proc/$1/stat; }
