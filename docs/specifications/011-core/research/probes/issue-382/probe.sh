#!/bin/bash
# Throwaway probe. Run in a disposable boat.dev sandbox with runtime at $HOME/runtime.
set -u
mkdir -p "$HOME/probe-run/src" "$HOME/probe-run/test"
cd "$HOME/probe-run"
git init -q
git config user.name probe
git config user.email probe@example.invalid
printf '{"type":"module"}\n' > package.json
printf '{"nodeTest":[{"name":"unit","include":["test/*.test.mjs"]}],"baseline":{"onStart":"lookup-only"}}\n' > squeal.config.json
printf 'export const original = true;\n' > src/main.mjs
cat > test/temp.test.mjs <<'TEST'
import { test } from 'node:test';
import { mkdtemp, writeFile, readFile, rm } from 'node:fs/promises';
import { setTimeout } from 'node:timers/promises';
import { strict as assert } from 'node:assert';
test('temporary module beside source', async () => {
  const dir = await mkdtemp(new URL('../src/.tmp-', import.meta.url));
  const file = `${dir}/part.mjs`;
  try {
    await writeFile(file, 'export const value = 42;\n');
    assert.match(await readFile(file, 'utf8'), /42/);
    await setTimeout(1000);
  } finally { await rm(dir, {recursive:true, force:true}); }
  await setTimeout(1000);
});
TEST
cat > test/slow.test.mjs <<'TEST'
import { test } from 'node:test';
import { setTimeout } from 'node:timers/promises';
test('keep checkpoint open', async () => { await setTimeout(5000); });
TEST
git add package.json squeal.config.json src test
git commit -qm fixture
node "$HOME/runtime/dist/cli/squeal.mjs" --version
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
node "$HOME/runtime/dist/cli/squeal.mjs" checks
node "$HOME/runtime/dist/cli/squeal.mjs" warmup
warmup_code=$?
printf 'WARMUP_EXIT=%s\n' "$warmup_code"
node "$HOME/runtime/dist/cli/squeal.mjs" status --json
git status --short
node "$HOME/runtime/dist/cli/squeal.mjs" stop
