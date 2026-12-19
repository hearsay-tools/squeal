#!/usr/bin/env bash
set -euo pipefail

bundle=$(cd -P -- "${1:?usage: smoke-rust-bundle.sh <unpacked-bundle-dir>}" && pwd)
cli=$bundle/bin/squeal
for path in bundle.json bin/squeal dist/cli/runner-host.mjs shims/{client,pi,opencode}/index.mjs; do
  if [[ ! -f $bundle/$path || -L $bundle/$path ]]; then
    echo "smoke-rust-bundle: expected regular file: $path" >&2
    exit 1
  fi
done
[[ -x $cli ]] || { echo 'smoke-rust-bundle: bin/squeal not executable' >&2; exit 1; }
for path in bin/squeal-dev dist/cli/squeal.mjs; do
  if [[ -e $bundle/$path || -L $bundle/$path ]]; then
    echo "smoke-rust-bundle: unexpected $path" >&2
    exit 1
  fi
done

# Keep the Unix socket short, even on macOS where /tmp is a symlink.
umask 077
work=$(mktemp -d "$(cd -P /tmp && pwd)/sq.XXXXXXXX")
started=false
cleanup() {
  if $started; then
    isolated "$cli" stop || echo 'smoke-rust-bundle: cleanup stop failed' >&2
  fi
  rm -rf "$work"
}
trap cleanup EXIT

# Do not inherit a Git worktree, launcher, Node options, or runner-host override.
isolated() {
  env -i PATH="$PATH" HOME="$work/home" TMPDIR="$work/tmp" XDG_RUNTIME_DIR="$work/run" \
    XDG_STATE_HOME="$work/state" XDG_CACHE_HOME="$work/cache" GIT_NO_REPLACE_OBJECTS=1 \
    GIT_CONFIG_NOSYSTEM=1 "$@"
}
mkdir -m 0700 "$work"/{home,tmp,run,state,cache,repo}
cd "$work/repo"
isolated git init -q
mkdir node_modules
cat > package.json <<'JSON'
{"name":"smoke-fixture","private":true,"type":"module"}
JSON
cat > squeal.config.json <<'JSON'
{
  "nodeTest": [{"name":"app","include":["**/*.test.mjs"]}],
  "baseline": {"onStart":"lookup-then-run-missing"},
  "coverage": {"enabled":false}
}
JSON
cat > a.test.mjs <<'JS'
import test from 'node:test';
test('bundle smoke', () => {});
JS
isolated git add package.json squeal.config.json a.test.mjs
isolated git -c user.name=Smoke -c user.email=smoke@example.org commit -qm fixture

expected_version=$(isolated node -e 'console.log(JSON.parse(require("node:fs").readFileSync(process.argv[1],"utf8")).version)' "$bundle/bundle.json")
actual_version=$(isolated "$cli" --version)
printf '%s\n' "$actual_version"
if [[ $actual_version != "$expected_version" ]]; then
  echo "smoke-rust-bundle: bin/squeal --version ($actual_version) != bundle.json version ($expected_version)" >&2
  exit 1
fi
started=true
isolated "$cli" start
isolated "$cli" status --wait 20000 a.test.mjs
# A successful status alone could mean no checks. Require the actual test result.
isolated node --disable-warning=ExperimentalWarning --input-type=module <<'JS'
import { DatabaseSync } from 'node:sqlite';
const db = new DatabaseSync('.git/squeal/store.sqlite', { readOnly: true });
const pass = db.prepare(`SELECT 1 FROM results r JOIN checks c ON c.id = r.check_id
  WHERE c.test_path = 'a.test.mjs' AND c.kind = 'test' AND c.full_name = 'bundle smoke'
    AND r.outcome = 'pass'`).get();
db.close();
if (!pass) throw new Error('smoke-rust-bundle: no recorded pass for a.test.mjs');
console.log('smoke-rust-bundle: recorded pass: a.test.mjs');
JS

isolated "$cli" hook claude-code session-start <<'JSON'
{
  "cwd": ".",
  "session_id": "bundle-smoke",
  "hook_event_name": "SessionStart",
  "source": "startup"
}
JSON
isolated "$cli" stop
started=false

isolated env CI=true SQUEAL_TEST_SETTLED_MS=-Infinity \
  "$cli" ci record --shard=1/1 --out "$work/parts" -- \
  sh -c 'exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr a.test.mjs'
isolated env CI=true SQUEAL_TEST_SETTLED_MS=-Infinity \
  "$cli" ci export --parts "$work/parts" --out "$work/results.gz"
if [[ ! -s $work/results.gz ]]; then
  echo 'smoke-rust-bundle: ci export wrote no results archive' >&2
  exit 1
fi
echo 'smoke-rust-bundle: ci record + export ok'

# Detached daemons carry the absolute common dir, runner hosts the repo root.
# Allow a final exit after the daemon drops its lock. Never signal unrelated PIDs.
for attempt in {1..50}; do
  left=$(ps -axww -o pid=,command= | awk 'index($0, ENVIRON["PWD"]) {print $1}')
  if [[ -z $left ]]; then
    echo 'smoke-rust-bundle: stopped; no fixture processes left'
    exit 0
  fi
  sleep 0.1
done
echo "smoke-rust-bundle: fixture processes still running: $left" >&2
exit 1
