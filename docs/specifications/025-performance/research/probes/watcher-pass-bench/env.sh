# Throwaway probe environment: Node 26.13.0, XDG dirs of the probe's own, no harness variables.
export NVM_DIR=$HOME/.nvm
. "$NVM_DIR/nvm.sh" >/dev/null
nvm use 26.13.0 >/dev/null
P=/home/user/p
PR=/home/user/probe
export XDG_CONFIG_HOME=$P/xdg/config XDG_STATE_HOME=$P/xdg/state XDG_CACHE_HOME=$P/xdg/cache XDG_RUNTIME_DIR=$P/xdg/run
mkdir -p "$XDG_CONFIG_HOME/squeal" "$XDG_STATE_HOME" "$XDG_CACHE_HOME" "$XDG_RUNTIME_DIR" "$P/counts"
chmod 700 "$XDG_RUNTIME_DIR"
unset CLAUDECODE CODEX_SESSION_ID PI_SESSION_ID OPENCODE_SESSION_ID ANTIGRAVITY_CONVERSATION_ID
R=/home/user/repo

cli_for() { echo "/home/user/plugin-$1/dist/cli/squeal.mjs"; }

daemon_pid() { pgrep -f "dist/cli/squeal\.mjs daemon $1\$" | head -1; }

# start_daemon <root> <ver>: the daemon as `ensure` spawns it, with count.mjs preloaded.
start_daemon() {
  local root=$1 v=$2 cli cd_
  cli=$(cli_for "$v")
  cd_=$(git -C "$root" rev-parse --git-common-dir)
  case $cd_ in /*) ;; *) cd_=$root/$cd_ ;; esac
  mkdir -p "$cd_/squeal"
  (cd "$cd_/squeal" && COUNT_DIR=$P/counts setsid nohup node --import "$PR/count.mjs" "$cli" daemon "$root" >> "$P/daemon-$v.out" 2>&1 < /dev/null &)
  local i=0 pid=""
  while [ $i -lt 30 ]; do
    pid=$(daemon_pid "$root" || true)
    if [ -n "$pid" ] && [ -s "$P/counts/counts-$pid.json" ]; then
      echo "started v$v daemon pid=$pid" >&2
      return 0
    fi
    sleep 1
    i=$((i + 1))
  done
  echo "WARN: daemon v$v pid=$pid counts not ready after 30s" >&2
}

stop_daemon() {
  local root=$1 v=$2 cli pid
  cli=$(cli_for "$v")
  (cd "$root" && node "$cli" stop >/dev/null 2>&1) || true
  local i=0
  while [ $i -lt 30 ]; do
    pid=$(daemon_pid "$root" || true)
    [ -z "$pid" ] && return 0
    sleep 1
    i=$((i + 1))
  done
  pid=$(daemon_pid "$root" || true)
  if [ -n "$pid" ]; then
    echo "WARN: force killing stuck v$v daemon pid=$pid" >&2
    kill -TERM "$pid" 2>/dev/null || true
    sleep 2
  fi
}

# Main-thread and process CPU ticks (utime+stime, 1/100 s) of pid.
mticks() { awk '{print $14+$15}' "/proc/$1/task/$1/stat"; }
pticks() { awk '{print $14+$15}' "/proc/$1/stat"; }
