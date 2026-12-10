#!/usr/bin/env bash
# Throwaway probe (ci-select-command): a cold "plan" job. Empty directory, no node_modules,
# no store: fetch two commits' trees (no blobs) and one export ref from GitHub, then select.
# Usage: cold.sh <repo url> <export commit> <target commit> <globs.json> <workdir>
set -euo pipefail
url=$1 from=$2 to=$3 globs=$4 work=$5
HERE=$(cd "$(dirname "$0")" && pwd)
rm -rf "$work" && mkdir -p "$work" && cd "$work"
t() { local s=$(date +%s.%N); "$@"; echo "$(echo "$(date +%s.%N) - $s" | bc) s: $*" >&2; }
git init -q repo && git -C repo remote add origin "$url"
t git -C repo fetch -q --depth=1 --filter=blob:none origin "$to" "$from"
t git -C repo fetch -q --depth=1 origin "refs/squeal/$from:refs/squeal/$from"
t sh -c "git -C repo cat-file blob refs/squeal/$from:squeal-results.json.gz | gunzip > export.json"
/usr/bin/time -f "select: wall %e s, user %U s, sys %S s, max RSS %M KB" \
  node "$HERE/select.mjs" --repo repo --export export.json --from "$from" --to "$to" --project-globs "$globs" --json > out.json
du -sh repo/.git export.json >&2
