#!/usr/bin/env bash
# Throwaway probe; run only inside a dedicated boat.dev sandbox.
set -euo pipefail
runtime=${1:?runtime directory}
fixture=$(mktemp -d /tmp/issue-348.XXXXXX)
cd "$fixture"
sq() { node --disable-warning=ExperimentalWarning "$runtime/dist/cli/squeal.mjs" "$@"; }
trap 'sq stop || true' EXIT
node --version
pnpm --version
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
cat > package.json <<'JSON'
{"name":"issue-348-probe","private":true,"type":"module","devDependencies":{"vitest":"4.1.10"}}
JSON
cat > vitest.config.ts <<'JS'
import { defineConfig } from 'vitest/config';
export default defineConfig({test:{name:'server',include:['src/**/*.test.ts'],maxWorkers:1}});
JS
cat > squeal.config.json <<'JSON'
{"baseline":{"onStart":"lookup-only"},"runner":{"tierSize":4},"coverage":{"enabled":false}}
JSON
printf 'node_modules\n' > .gitignore
mkdir -p src/runs src/webhooks
for path in src/runs/webhook.test.ts src/webhooks/cli.test.ts src/webhooks/prompt.test.ts; do
  printf "import { expect, test } from 'vitest';\ntest('works', () => expect(1).toBe(1));\n" > "$path"
done
pnpm install --ignore-scripts
pnpm exec vitest --version
git init -b main
git config user.name Probe
git config user.email probe@example.invalid
git add .
git commit -m baseline
base=$(git rev-parse HEAD)
git switch -c moved
mkdir -p src/new-runs src/new-webhooks
git mv src/runs/webhook.test.ts src/new-runs/webhook.test.ts
git mv src/webhooks/cli.test.ts src/new-webhooks/cli.test.ts
git mv src/webhooks/prompt.test.ts src/new-webhooks/prompt.test.ts
git commit -m move-tests
git update-ref refs/remotes/origin/main HEAD
git switch main
if [[ ${2:-ordinary} == linked ]]; then
  main_root=$PWD
  git worktree add "${fixture}-linked" -b observed "$base"
  cd "${fixture}-linked"
  ln -s "$main_root/node_modules" node_modules
fi
sq --version
sq checks
sq start
sq run tests src/runs/webhook.test.ts src/webhooks/cli.test.ts src/webhooks/prompt.test.ts --wait 60000
sq status --json > /tmp/issue-348-before.json
git merge --ff-only origin/main
git status --porcelain
git ls-files 'src/**/*.test.ts'
sq status --wait 60000 src/new-runs/webhook.test.ts src/new-webhooks/cli.test.ts src/new-webhooks/prompt.test.ts
sq status --json > /tmp/issue-348-after.json
sq status src/runs/webhook.test.ts src/webhooks/cli.test.ts src/webhooks/prompt.test.ts --json > /tmp/issue-348-old.json || true
sq why src/runs/webhook.test.ts --json > /tmp/issue-348-why.json || true
printf 'FIXTURE=%s\nBASE=%s\n' "$fixture" "$base"
