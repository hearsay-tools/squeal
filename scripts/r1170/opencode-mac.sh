# Which part of the test helper's setup makes `opencode plugin file:<dir> -g` fail on macOS?
set -u
oc=$PWD/$(ls node_modules/.pnpm/opencode-ai@*/node_modules/opencode-*/bin/opencode | grep -v 'opencode-ai/bin\|musl\|baseline' | head -1)
root=$PWD; pkg=$PWD/node_modules/@opencode-ai/plugin
seed() {
  mkdir -p "$1/node_modules/@opencode-ai"; ln -s "$pkg" "$1/node_modules/@opencode-ai/plugin"
  echo '{"dependencies":{"@opencode-ai/plugin":"1.18.35"}}' > "$1/package.json"
  echo '{"lockfileVersion":3,"packages":{"":{"dependencies":{"@opencode-ai/plugin":"1.18.35"}}}}' > "$1/package-lock.json"
}
try() { # name, then factors
  name=$1; shift; f=" $* "; d=$(mktemp -d "$RUNNER_TEMP/oc.XXXX")
  mkdir -p "$d/proj" "$d/home" "$d/tmp" "$d/xdg/config/opencode" "$d/xdg/data" "$d/xdg/cache" "$d/xdg/state" "$d/share" "$d/opencode-config/plugins"
  cp -R plugins/opencode "$d/share/0.2.0"; ln -s 0.2.0 "$d/share/current"; git -C "$d/proj" init -q
  set -- PATH="$PATH" HOME="$d/home" TMPDIR="$d/tmp" XDG_CONFIG_HOME="$d/xdg/config" XDG_DATA_HOME="$d/xdg/data" XDG_CACHE_HOME="$d/xdg/cache" XDG_STATE_HOME="$d/xdg/state" OPENCODE_DISABLE_MODELS_FETCH=1 OPENCODE_DISABLE_AUTOUPDATE=1
  case $f in *" seed "*) seed "$d/xdg/config/opencode" ;; esac
  case $f in *" configdir "*) set -- "$@" OPENCODE_CONFIG_DIR="$d/opencode-config" ;; esac
  case $f in *" configseed "*) seed "$d/opencode-config" ;; esac
  case $f in *" ci "*) set -- "$@" CI=true ;; esac
  case $f in *" fullenv "*) i="" ;; *) i=-i ;; esac
  case $f in *" vitestenv "*) set -- "$@" VITEST=true NODE_ENV=test ;; esac
  (cd "$d/proj" && env $i "$@" "$oc" plugin "file:$d/share/current" -g --print-logs --log-level DEBUG </dev/null >"$d/out" 2>&1); code=$?
  echo "== $name: exit $code"
  [ $code = 0 ] || { grep -aiE "error|fail|npm" "$d/out" | tail -15 | cut -c1-1200; find "$d/xdg" "$d/home" -name '*.log' | while read -r l; do echo "-- $l"; grep -aiE "error|fail|npm" "$l" | tail -15 | cut -c1-1500; done; }
}
try plain
try seed seed
try configdir configdir
try configdir+configseed configdir configseed
try all seed configdir configseed
try all+ci seed configdir configseed ci
try all+vitestenv seed configdir configseed vitestenv
try all+fullenv seed configdir configseed fullenv
