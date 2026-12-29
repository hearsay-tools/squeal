#!/usr/bin/env bash
# Keep the clone, tool and home locations baked into run 52161023016's keys.
set -euo pipefail
export GIT_NO_REPLACE_OBJECTS=1
store=$1; group=$2; round=$3
root=$(dirname "$HOME")/user
in=$PWD/bench/own-repo; out=$PWD/rows
mkdir "$out"
sudo mkdir "$root" && sudo chown "$USER" "$root"
mkdir "$root/n"
trap 'echo "setup stopped on line $LINENO"' ERR
curl --retry 5 --retry-all-errors -fsSL https://nodejs.org/dist/v26.13.0/node-v26.13.0-linux-x64.tar.xz | tar xJ --strip-components=1 -C "$root/n"
export PATH="$root/n/bin:$PATH"
npm install --global --no-audit --no-fund pnpm@12.15.0 @anthropic-ai/claude-code@2.1.355 >/dev/null 2>&1
curl --retry 5 --retry-all-errors -LsSf https://astral.sh/uv/0.12.2/install.sh | env UV_INSTALL_DIR="$root/n/bin" UV_NO_MODIFY_PATH=1 sh >/dev/null 2>&1
UV_PYTHON_INSTALL_DIR="$root/python" uv python install 3.10 3.13 >/dev/null 2>&1
sha256sum bundles/bundle-*/*.tar.gz
clean() {
  env -i USER=user LOGNAME=user LANG=C.UTF-8 SHELL=/bin/bash TERM=dumb HOME="$d/home" XDG_RUNTIME_DIR="$d/run" \
    XDG_CONFIG_HOME="$d/home/.config" XDG_DATA_HOME="$d/home/.local/share" XDG_CACHE_HOME="$d/home/.cache" XDG_STATE_HOME="$d/home/.local/state" \
    PATH="$d/home/.local/bin:$root/n/bin:/usr/bin:/bin" UV_PYTHON_INSTALL_DIR="$root/python" npm_config_store_dir="$root/pstore" \
    GIT_NO_REPLACE_OBJECTS=1 "$@"
}
case $(( (round - 1) % 3 )) in
  0) order='stable line247 new';;
  1) order='line247 new stable';;
  2) order='new stable line247';;
esac
rc=0
for side in $order; do
  s=B; [[ $side != stable ]] || s=S
  d=$root/$s
  mkdir -p "$d"/{home,run,tmp,bundle} "$out/$side"; chmod 700 "$d/run"; chmod 1777 "$d/tmp"
  clean git config --global user.name t; clean git config --global user.email t@example.com
  clean git clone -q https://github.com/hearsay-tools/squeal.git "$d/w" 2>/dev/null
  (
    cd "$d/w"; clean git checkout -q c829e59066f3d5030699c9296b9ddd3a09ccf025
    clean pnpm install --frozen-lockfile >/dev/null 2>&1
    clean python3 -I "$in/config.py"
    clean git commit -qam 'bench(032-1076): measured settings' -m 'Co-Authored-By: Codex <noreply@openai.com>'
    if [[ $store == warm ]]; then
      mkdir -m700 .git/squeal; gzip -dc "$out/../pair/$s/out/full.sqlite.gz" > .git/squeal/store.sqlite
      chmod 600 .git/squeal/store.sqlite
    fi
  )
  tar xzf bundles/bundle-"$side"/*.tar.gz -C "$d/bundle"
  js=$d/bundle/dist/cli/runner-host.mjs
  if [[ $side == stable ]]; then js=$d/bundle/plugins/claude-code/dist/cli/squeal.mjs; fi
  python3 -I "$in/clock-js.py" "$js" "$side" 2>/dev/null
  touch "$d/tmp/own-clocks"
  sudo mount --bind "$d/tmp" /tmp; sync; echo 3 | sudo tee /proc/sys/vm/drop_caches >/dev/null
  echo "starting $side"
  (cd "$d/w" && clean python3 -I "$in/measure.py" "$side" "$store" "$group" "$round" "$out/$side") 2>/dev/null || rc=1
  # No process or cache from one run may join the next.
  sudo umount -l /tmp
  mv "$d" "$root/finished-$side"
done
exit "$rc"
