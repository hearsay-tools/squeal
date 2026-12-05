# Throwaway probe environment, copied from ../import-shared-closure-proof (row 018-79), for import-first-start-proof.md (row 018-80).
# Source it, then: sq <version> <a|b> <squeal args...>
# W is the scratch folder that holds the clone, its worktrees a and b, the
# two extracted plugins (sq-<version>) and isolated XDG folders.
: "${W:?set W to the scratch folder}"
export W

# The worktree A: dormant on a `local`-only stack, as Squawk's worktrees are
# dormant on their remote stack, but no remote machine can be leased.
# The worktrees B and C (writers): no pool at all, so their daemons start eager and walk, and
# GitHub is rewritten to a missing path, so they never fetch or import.
sq() {
  v=$1 w=$2; shift 2
  case $w in
    a) cfg=$W/xdg/cfg-dormant; block= ;;
    b|c) cfg=$W/xdg/cfg-eager; block=1 ;;
    *) echo "worktree a, b or c" >&2; return 2 ;;
  esac
  (
    cd "$W/$w" || exit 2
    export XDG_CONFIG_HOME=$cfg XDG_STATE_HOME=$W/xdg/state XDG_CACHE_HOME=$W/xdg/cache
    if [ -n "$block" ]; then
      export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=url.file:///nonexistent-proof/.insteadOf GIT_CONFIG_VALUE_0=https://github.com/
    fi
    exec "$W/sq-$v/plugins/claude-code/bin/squeal" "$@"
  )
}

# Stop above a one-minute load of the CPU count (the brief).
load_ok() {
  l=$(cut -d' ' -f1 /proc/loadavg); n=$(nproc)
  echo "load $l on $n CPUs at $(date -u +%H:%M:%SZ)"
  awk -v l="$l" -v n="$n" 'BEGIN { exit !(l <= n) }'
}
