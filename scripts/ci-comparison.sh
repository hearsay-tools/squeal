#!/bin/bash
# 032-1170. From 0.2.0 on, the plugins hand over to the native program and hold
# no TypeScript engine. CI test steps still compare against that engine, so
# `start` gives them the plugins of the last TypeScript release's shape, and
# `restore` puts the stamped tree back. Without a stamp both do nothing. The
# release build never sees the comparison tree, and plugins/codex stays as it is.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} = true && -d ${RUNNER_TEMP:-} ]]
save=$RUNNER_TEMP/squeal-stamp
plugins=(claude-code codex-runtime antigravity pi opencode)
case $1 in
  start)
    [[ -f plugins/claude-code/dist/native.mjs ]] || exit 0
    test -z "$(git status --porcelain -- plugins install.sh package.json)"
    mkdir "$save"
    cp package.json install.sh "$save/"
    for plugin in "${plugins[@]}"; do
      mv "plugins/$plugin" "$save/$plugin"
      cp -a "$save/$plugin" "plugins/$plugin"
      mv "plugins/$plugin/dist" "$save/$plugin-dist"
    done
    node --input-type=module <<'JS'
import {readFileSync,writeFileSync} from 'node:fs';
const version = '0.1.812';
const pkg = JSON.parse(readFileSync('package.json'));
writeFileSync('package.json',JSON.stringify({...pkg, version},null,2)+'\n');
writeFileSync('install.sh',readFileSync('install.sh','utf8').replace(/^SQUEAL_VERSION=.*$/m,`SQUEAL_VERSION=${version}`));
JS
    pnpm run build:plugin
    # The e2e copyPlugin fixture installs exactly the files listed by
    # git ls-files. Stage only these five generated trees in this disposable
    # runner's index. Never commit or upload the comparison tree.
    for plugin in "${plugins[@]}"; do git add -f -A -- "plugins/$plugin/dist"; done ;;
  restore)
    [[ -d $save ]] || exit 0
    for plugin in "${plugins[@]}"; do
      git restore --staged -- "plugins/$plugin/dist"
      mv "plugins/$plugin" "$save/$plugin-comparison"
      mv "$save/$plugin" "plugins/$plugin"
    done
    cp "$save/package.json" "$save/install.sh" .
    test -z "$(git status --porcelain -- plugins install.sh package.json)" ;;
  *) exit 2 ;;
esac
