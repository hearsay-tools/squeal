#!/usr/bin/env bash
# Throwaway probe (research ci-export-uncertified.md). Not part of the product.
# Usage: SQUEAL_SRC=<a Squeal checkout with pnpm install done> ./run.sh
# Records the fixture twice under `squeal ci record` (from SQUEAL_SRC's
# sources, under tsx) and exports each part: once as it is, once with
# b.test.ts, a test that starts a child whose env names another recording.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
: "${SQUEAL_SRC:?set SQUEAL_SRC to a Squeal checkout with its dependencies installed}"
squeal() { timeout 300 "$SQUEAL_SRC/node_modules/.bin/tsx" "$SQUEAL_SRC/src/cli/index.ts" "$@"; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for case in control foreign; do
  dir="$work/$case"
  cp -r "$here/fixture" "$dir"
  ln -s "$SQUEAL_SRC/node_modules" "$dir/node_modules"
  printf 'node_modules\nparts\nout\n' > "$dir/.gitignore"
  [ "$case" = foreign ] && mv "$dir/b.test.ts.off" "$dir/b.test.ts"
  git -C "$dir" init -q && git -C "$dir" add -A && git -C "$dir" -c user.name=p -c user.email=p@p commit -qm fixture
  # D30's settled rule: a read sooner than 2 s after a file's last change is not certified.
  sleep 3
  (cd "$dir" && CI=true squeal ci record --out parts -- node_modules/.bin/vitest run) > "$work/$case.record.txt" 2>&1 || true
  grep "^squeal ci record:" "$work/$case.record.txt" | sed "s/^/$case /" || true
  node -e '
    const fs = require("fs"); const dir = process.argv[1];
    for (const f of fs.readdirSync(dir)) {
      const p = JSON.parse(fs.readFileSync(dir + "/" + f));
      console.log(process.argv[2], "files:", p.testFiles.map((t) => t.path).join(","),
        "| touched:", JSON.stringify(p.touched), "| evidence:", Object.keys(p.evidence).filter((k) => !k.startsWith(".")).join(","));
    }' "$dir/parts" "$case"
  (cd "$dir" && squeal ci export --parts parts --out out/results.json.gz 2>&1 | grep -v -E "ExperimentalWarning|trace-warnings" | sed "s/^/$case /") || true
done
