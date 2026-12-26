# Squeal

> That's what tests said.

Continuous validation layer for coding agents. Squeal watches the workspace, runs the smallest useful set of checks in the background, and tells the agent only when a check changes state. Push transitions, pull state.

Part of the Hearsay product family.

## What Squeal supports

- **Harnesses:** Claude Code, Codex, Pi, OpenCode, and Antigravity.
- **Test runners:** Vitest, `node:test`, pytest, and Jest.
- **Checks and gates:** fast and slow tiers, named check groups (`edit`, `pause`, `stop`, `commit`, `manual`), lint checks, `squeal impact` suite analysis, and `squeal code --base` complexity and CRAP gates.
- **Shared results and remote execution:** content-keyed result reuse across linked worktrees, GitHub Actions result sharing (`refs/squeal`), and remote lanes over SSH, Agent37, Proxmox VE, or host pools.

## How it works

While an agent edits files, Squeal runs affected checks in the background. Passing runs and unchanged failures stay silent. When a check changes state, Squeal delivers one concise event at the agent's next tool boundary:

```text
SQUEAL · 1 check changed at revision 184
Revision 184 (changed src/auth/session.ts): the 4 test files your edits affect have all run.

FAIL  test/auth/login.test.ts > session > rejects expired token
      PASS -> FAIL, seen by Squeal's run at revision 184
      expected 401, received 500
      at src/auth/session.ts:42:7
      its imports include files changed here since this session started: src/auth/session.ts

Full output: squeal why 'test/auth/login.test.ts > session > rejects expired token'
```

When the fix lands, a `FAIL -> PASS` event closes the loop. At any point, `squeal status` (or `squeal status --wait 60000 <path>...`) returns an honest snapshot distinguishing current, inherited, pending, stale, and unknown checks.

## Install

Once per machine, with Node 22.19 or later and any of Claude Code, Codex, Pi, OpenCode, and Antigravity on the `PATH`:

```sh
curl -fsSL https://github.com/hearsay-tools/squeal/releases/latest/download/install.sh | sh
```

Or download, read, then run it:

```sh
curl -fsSLO https://github.com/hearsay-tools/squeal/releases/latest/download/install.sh
less install.sh
sh install.sh
```

To install a specific release instead of `latest`, replace `latest/download` with `download/squeal--v<version>`. The script prints each command before running it, asks nothing, needs no `sudo`, and is idempotent.

### What `install.sh` installs

- **Claude Code and Codex:** adds the public `hearsay-tools/marketplace` hub and installs `squeal@hearsay` at user scope through each harness's own CLI (`claude plugin marketplace add hearsay-tools/marketplace`, `claude plugin install squeal@hearsay`; `codex plugin marketplace add hearsay-tools/marketplace`, `codex plugin add squeal@hearsay`). It writes nothing under `~/.claude` or `~/.codex` itself.
  - Squeal's Codex plugin is one fixed plugin (hooks plus an offline seed runtime), while each release ships the Codex runtime separately so upgrades require no new hook approval. `install.sh` runs `squeal codex-runtime ensure`, then `squeal codex-runtime update --tag squeal--v<version>`, storing runtimes under `~/.codex/plugins/data/squeal-hearsay/` (`CODEX_HOME` overrides).
- **Pi:** downloads the release tag's source archive (`squeal--v<version>.tar.gz`, about 10 MB), unpacks `plugins/pi/` into `~/.local/share/squeal/pi/<version>/` (`XDG_DATA_HOME` overrides), and runs `pi install` on that directory.
- **OpenCode:** unpacks `plugins/opencode/` into `~/.local/share/squeal/opencode/<version>/`, updates the `current` symlink beside it, and runs `opencode plugin file:<dir>/current -g`.
- **Antigravity:** unpacks `plugins/antigravity/` and runs `agy plugin install` (or `antigravity plugin install`, overridable via `SQUEAL_ANTIGRAVITY_BIN`).
- **Launcher:** copies the `squeal` launcher to `~/.local/bin/squeal` (`SQUEAL_BIN_DIR` overrides) and prints how to add that directory to `PATH` when missing.

Harness-specific details and manual installs: [Claude Code](plugins/claude-code/README.md), [Codex](plugins/codex/README.md), [Pi](plugins/pi/README.md), [OpenCode](plugins/opencode/README.md), and [Antigravity](plugins/antigravity/README.md).

### Setup, update, and uninstall

In each repository you want Squeal to validate:

```sh
squeal setup
```

To update Squeal across every installed harness on your machine:

```sh
squeal update
```

- **Claude Code:** updates via `squeal update` or `claude plugin update`.
- **Codex:** updates the Codex runtime (and the fixed plugin only when the plugin itself has a release). Codex session start also checks for a newer runtime in the background; open sessions keep the runtime they started with.
- **Pi and OpenCode:** downloads the latest release and keeps the previous version plus any version still used by a live daemon so open sessions stay working (`/reload` in Pi loads the new version).

To uninstall what `install.sh` created (tracked in `~/.local/state/squeal/installed`):

```sh
curl -fsSL https://github.com/hearsay-tools/squeal/releases/latest/download/install.sh | sh -s -- --uninstall
```

Any pre-existing launcher or plugin stays untouched and is printed with its removal command. The `hearsay` marketplace and Codex runtimes stay in place so open sessions keep working.

## Repository checks and tiers

### Listing checks (`squeal checks`)

`squeal checks` lists every check Squeal runs in the repository, from `squeal.config.json` or the defaults. For each check it prints its name, description, selected test files, trigger moment (after each edit, between turns, at Stop, at a commit, or manual), run command, and last stored result. Its final line states what Squeal does not run (typecheck, build, and other suites). It needs no daemon and writes nothing.

A check in `squeal.config.json` can carry a `"description"` (up to 200 characters) printed by `squeal checks`:

```json
{
  "checks": [
    {
      "name": "contract",
      "runner": "vitest",
      "tests": ["test/contract/**"],
      "at": "manual",
      "description": "The invoice JSON against the billing API's schema."
    }
  ]
}
```

### Slow tests

Slow test files (`slow.include` in `squeal.config.json`, or `"slow": true` on a `nodeTest` or `pytest` project) run in a tier of their own, after fast tests: once the latest edit's fast tests finish and no edit arrives for `slow.quietMs` (default `3000`), whether or not the agent is mid-turn, or on `squeal run --slow`. With `"slow": { "trigger": "idle" }` they run only when the agent pauses. Slow files are keyed, run, and inherited across worktrees like any other test file. The `Slow tier:` line in `squeal status` shows their counts and state.

### Tests Squeal does not cover

Squeal does not cover tests of a build output it does not produce, such as an end-to-end suite spawning a compiled bundle. Exclude them in `squeal.config.json` and run them yourself or in CI:

```json
{
  "vitest": { "exclude": ["test/e2e/**"] }
}
```

`vitest.exclude` lists worktree-relative globs of Vitest files Squeal never lists, runs, keys, or counts. `squeal status`, `squeal setup --check`, and `squeal checks` name them as not covered. For `nodeTest` or `pytest` entries, use each entry's own `exclude`.

## File watcher limits on Linux

Squeal takes one inotify instance for each worktree and one watch for each folder, and Linux limits both per user, together with your editor and other tools. At the limit Squeal still finds each edit, but one that no agent hook or `squeal` command reports can take up to 30 s; `squeal start` and `squeal status --full` then name the limit to raise:

```sh
sudo sysctl fs.inotify.max_user_instances=1024   # no worktree watcher left (EMFILE)
sudo sysctl fs.inotify.max_user_watches=524288   # no folder watch left (ENOSPC)
```

## Removing a worktree

Each worktree runs its own background daemon. Before deleting a worktree, stop its daemon so nothing holds open files in that directory:

```sh
squeal stop <worktree>
```

`squeal stop` cancels tests in flight, stops the daemon and every process it started, and exits `0` once none remain (or `1` if something still runs past its bound, naming it). A hook starts the daemon again at the next edit; `squeal stop --until-start` keeps it stopped across edits and Git operations until `squeal start`.

Daemon logs live in the repository's common Git directory at `.git/squeal/logs/daemon-<worktree id>.log` (rotated at 4 MiB to `.log.1`, keeping about 8 MiB). The 16-character hex `<worktree id>` also names the lock file `.git/squeal/locks/<worktree id>.sqlite`.

## The quality check in CI

`squeal code --base <ref>` checks every JS/TS function that changed since `git merge-base <ref> HEAD`, test callbacks included. It counts each changed function's complexity (CC), runs the test files that load the changed files with Squeal's coverage, and judges each function against `complexity.threshold` (default `20`) and `crap.threshold` (default `30`) as `squeal.config.json` sets them at the merge base, so a branch cannot loosen its own check. Equality passes. It needs no daemon, no harness, and no agent session, writes nothing into the project (a `nodeTest` entry's `prepare` command writes what it writes), and stops its tests after `--timeout` seconds in all (default `600`).

Exit codes:

- `0` pass: every changed function is within both limits, or is skipped because its file is in `coverage.exclude`.
- `1` violations: a changed function is over a limit, even when others are incomplete. Simplify it, or test more of it to lower its CRAP score.
- `3` incomplete: Squeal could not measure a changed function, or a selected test failed. Each such function names its gap (see below).
- `2` error: usage or setup error, such as an unresolvable `<ref>` or missing project Vitest.

Code reached only through a child process (such as a CLI script) is measured when `coverage.children` is `true` in `squeal.config.json` at the merge base (see the [policy reference](plugins/claude-code/skills/squeal/references/policy.md)). Squeal counts what those processes and worker threads run as a lower bound: a process that is killed, outlives its test file, or starts without `NODE_V8_COVERAGE` is not counted. The JSON report records this in `base.policy.coverageChildren` and `runs[].children`. The daemon measures child processes too while `observe.runtimeInputs` is on (the default).

Test files that need a build first can declare `prepare` on their `nodeTest` entry:

```json
{
  "nodeTest": [
    {
      "name": "package",
      "include": ["test/e2e/*.test.mjs"],
      "prepare": { "command": ["node", "scripts/build.mjs"], "timeoutSeconds": 600 }
    }
  ]
}
```

`squeal code --base` runs `prepare` once in the entry's `cwd` with its `env` before the entry's first selected test file, inside `--timeout`. `command` is an argument list, never a shell string. It is read at the merge base, so land a new `prepare` before a change that needs it. The daemon does not run an entry that has `prepare`.

Squeal needs Node 22.19 or later and the project's own dependencies installed.

### Pin one release

A CI job runs one Squeal release that it pins and verifies, with no harness. Each release `squeal--v<version>` publishes the runtime asset `squeal-codex-runtime.json.gz` and a descriptor `squeal-codex-runtime.json` with its SHA-256 and `releaseCommit`. Read the descriptor once when choosing a version, and pin both values in the workflow:

```sh
curl -fsSL https://github.com/hearsay-tools/squeal/releases/download/squeal--v0.1.423/squeal-codex-runtime.json
```

Do not fetch the descriptor at CI run time: verifying against a live descriptor proves only that the download completed, not that it is the release you pinned. The asset is gzip-compressed JSON. The job verifies the pinned SHA-256 before writing anything, unpacks it with Node into a new directory (`dist/cli/squeal.mjs`), caches by version and SHA-256, and re-verifies the SHA-256 on every run.

### A GitHub Actions job

```yaml
name: Quality check

on: pull_request

permissions:
  contents: read

jobs:
  squeal-code:
    runs-on: ubuntu-24.04
    env:
      SQUEAL_VERSION: 0.1.423
      SQUEAL_SHA256: 6592435a2d62a3e17f619723f5e1f6098a734320de4192b308a79bf9bd97d651
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0 # the merge base must be in the clone
      - uses: actions/setup-node@v4
        with:
          node-version: 24
      - run: npm ci
      - uses: actions/cache@v4
        with:
          path: ~/.cache/squeal
          key: squeal-runtime-${{ env.SQUEAL_VERSION }}-${{ env.SQUEAL_SHA256 }}
      - name: Install Squeal
        run: |
          file="$HOME/.cache/squeal/squeal-codex-runtime-$SQUEAL_VERSION.json.gz"
          if [ ! -f "$file" ]; then
            mkdir -p "$HOME/.cache/squeal"
            curl -fsSL -o "$file" "https://github.com/hearsay-tools/squeal/releases/download/squeal--v$SQUEAL_VERSION/squeal-codex-runtime.json.gz"
          fi
          node -e '
          const fs = require("node:fs"), path = require("node:path");
          const [file, sha256, out] = process.argv.slice(1);
          const bytes = fs.readFileSync(file);
          const actual = require("node:crypto").createHash("sha256").update(bytes).digest("hex");
          if (actual !== sha256) {
            console.error(`${file} has SHA-256 ${actual}, not ${sha256}: refused`);
            process.exit(1);
          }
          fs.mkdirSync(out);
          for (const f of JSON.parse(require("node:zlib").gunzipSync(bytes)).files) {
            fs.mkdirSync(path.dirname(path.join(out, f.path)), { recursive: true });
            fs.writeFileSync(path.join(out, f.path), Buffer.from(f.data, "base64"), { mode: f.mode });
          }
          ' "$file" "$SQUEAL_SHA256" "$RUNNER_TEMP/squeal"
          node "$RUNNER_TEMP/squeal/dist/cli/squeal.mjs" --version
      - name: Check the changed functions
        run: |
          status=0
          node "$RUNNER_TEMP/squeal/dist/cli/squeal.mjs" code --base "origin/$GITHUB_BASE_REF" --json > "$RUNNER_TEMP/squeal-code-gate.json" || status=$?
          jq -r '"Code gate: \(.verdict)", (.functions[] | select(.state != "pass") | "  \(.path):\(.line) \(.qualifiedName) CC \(.complexity) CRAP \(.crap // "none"): \(.state) \(.gap // "")")' "$RUNNER_TEMP/squeal-code-gate.json" || true
          exit "$status"
      - uses: actions/upload-artifact@v4
        if: always()
        with:
          name: squeal-code-gate
          path: ${{ runner.temp }}/squeal-code-gate.json
```

Use your project's own install command in place of `npm ci`. Outside GitHub Actions, the `Install Squeal` script runs in any shell with `SQUEAL_VERSION`, `SQUEAL_SHA256`, and `RUNNER_TEMP` set (`$RUNNER_TEMP/squeal` must not exist yet).

To pin a release's source checkout instead of the ~5 MB runtime asset (clone is about 300 MB), clone the tag and verify `releaseCommit`:

```sh
SQUEAL_VERSION=0.1.423
SQUEAL_COMMIT=2f5ce0879cc822615eef57de9cbc011ed95aaecd
git -c advice.detachedHead=false clone --quiet --depth 1 --branch "squeal--v$SQUEAL_VERSION" https://github.com/hearsay-tools/squeal.git "$RUNNER_TEMP/squeal-source"
head=$(git -C "$RUNNER_TEMP/squeal-source" rev-parse HEAD)
[ "$head" = "$SQUEAL_COMMIT" ] || { echo "squeal--v$SQUEAL_VERSION is at $head, not $SQUEAL_COMMIT: refused" >&2; exit 1; }
node "$RUNNER_TEMP/squeal-source/plugins/claude-code/dist/cli/squeal.mjs" --version
```

The repository's history was rewritten on 2026-11-17 and commit IDs changed while tags kept their names. For releases before `0.1.531`, read the tag commit via `git ls-remote https://github.com/hearsay-tools/squeal.git 'refs/tags/squeal--v<version>^{}'` (runtime asset SHA-256 values did not change).

### When the check says incomplete

Squeal never passes a function with missing or partial evidence. The JSON report's `gap` names why:

- `no-loader`: no selected test file loads its file. Add a test, pass `--test <file>`, set `coverage.children: true` for child processes, or list browser-only files in `coverage.exclude` at base.
- `not-finished`: a loader test file did not finish within `--timeout`. Speed it up or raise `--timeout`.
- `not-prepared`: a `nodeTest` entry's `prepare` failed, timed out, or is not yet declared on the base branch.
- `left-out`: a loader test file belongs to a check group out of scope (such as `"manual"`). Pass `--group <name>` or set `gate.groups` at base.
- `test-failed`: a selected test failed (`runs[].failed` names it).
- `skipped`: a loader test file skipped a test.
- `not-counted`: the file does not parse or exceeds `complexity.maxFileBytes`.
- `no-record`: the file changed during the run; run the check again.
- `not-joined`: Squeal could not match coverage to the function. Report it at https://github.com/hearsay-tools/squeal/issues with the JSON report.

Run `squeal code --base origin/main` locally to reproduce the same verdict (`--json` prints the report).

## Results from CI

For Vitest on GitHub Actions, start with the [four ready-made actions](#results-from-ci-with-squeals-actions). The CLI recipes below also cover other runners and custom workflows.

Your CI already runs your tests. With Squeal's GitHub Action, the test step records each test file's result, and a job after the tests publishes those results on a git ref of your repository. A developer's Squeal fetches the results of the `main` commit their branch starts from, so a test file that passed in CI at the same content does not run again locally. Supports Vitest and `node:test`.

Set it up once:

1. Pin one exact Node version for CI and developers, for example `26.13.0` in `.node-version` at the repository root. A result counts only on the Node version that recorded it, and Squeal's daemon runs the pinned version when installed.
2. Set `shared.ref` in `squeal.config.json`. Without it, developers' Squeal fetches nothing:

   ```json
   { "shared": { "ref": "refs/squeal" } }
   ```

   When a branch starts from a `main` commit whose CI results are not published yet, Squeal checks again every 30 s for up to 10 min and imports them as soon as they appear (`shared.lookAgain` configures both; `"forSeconds": 0` checks once):

   ```json
   { "shared": { "ref": "refs/squeal", "lookAgain": { "everySeconds": 30, "forSeconds": 600 } } }
   ```

   Known limitation: Squeal does not wait for CI results before queuing local tests. After pulling a fresh `main` commit whose results are not published yet, affected files queue immediately; any file still waiting when results arrive takes the CI result if its key and environment match. Until a new `main` commit's results appear, usually a minute or two after its tests pass, a developer's Squeal imports those of the nearest earlier commit that has them.

3. Add the action and the export job to your test workflow:

```yaml
name: Tests

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

jobs:
  test:
    runs-on: ubuntu-24.04
    strategy:
      matrix:
        shard: [1, 2, 3]
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - run: npm ci
      - uses: hearsay-tools/squeal/ci@v0
      - run: squeal ci record --out "$RUNNER_TEMP/squeal-parts" -- npx vitest run --shard=${{ matrix.shard }}/3
      - uses: actions/upload-artifact@v4
        if: github.event_name == 'push'
        with:
          name: squeal-parts-${{ matrix.shard }}
          path: ${{ runner.temp }}/squeal-parts/
          retention-days: 3

  node-test:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - run: npm ci
      - uses: hearsay-tools/squeal/ci@v0
      - run: squeal ci record --out "$RUNNER_TEMP/squeal-parts" -- node --test --test-reporter=spec --test-reporter-destination=stdout --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr test/*.test.mjs
      - uses: actions/upload-artifact@v4
        if: github.event_name == 'push'
        with:
          name: squeal-parts-node-test
          path: ${{ runner.temp }}/squeal-parts/
          retention-days: 3

  squeal-export:
    needs: [test, node-test]
    if: github.event_name == 'push'
    runs-on: ubuntu-24.04
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
          persist-credentials: false
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - run: npm ci
      - uses: hearsay-tools/squeal/ci@v0
      - uses: actions/download-artifact@v4
        with:
          pattern: squeal-parts-*
          path: ${{ runner.temp }}/squeal-parts
          merge-multiple: true
      - run: squeal ci export --parts "$RUNNER_TEMP/squeal-parts" --out "$RUNNER_TEMP/squeal-results.json.gz"
      - run: squeal ci publish "$RUNNER_TEMP/squeal-results.json.gz" --keep 100
        env:
          SQUEAL_TOKEN: ${{ github.token }}
          GIT_CONFIG_COUNT: "1"
          GIT_CONFIG_KEY_0: credential.helper
          GIT_CONFIG_VALUE_0: '!f() { echo username=x-access-token; echo "password=$SQUEAL_TOKEN"; }; f'
```

Notes on the workflow:

- `uses: hearsay-tools/squeal/ci@v0` puts `squeal` on `PATH` after `actions/setup-node` (Node 22.19 or later required) without extra downloads.
- `squeal ci record --out <dir> -- <command>` runs your test command unchanged, exits with its code, and writes one part file per Vitest or `node:test` process. Nothing may modify the tests' input files while recording.
- **Shards your command splits itself:** when each job runs its own file list (a script that splits by durations, for example) rather than the runner's `--shard`, add `--shard i/n` to `squeal ci record` so the parts say which shard of the split they are: `squeal ci record --shard ${{ matrix.shard }}/6 --out "$RUNNER_TEMP/squeal-parts" -- node scripts/my-shard.mjs ${{ matrix.shard }}`. Without `--select` it filters nothing. `squeal ci export` then needs a part for every shard `1` to `n` and refuses a test file that two parts ran. A job may record more than one command under the same `--shard`, as long as they run different files.
- For `node:test`, add `--test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr` beside your reporter on the developers' `.node-version`. An unrecorded node:test run on another Node can stay beside it.
- `squeal-export` runs on `main` pushes after all shards pass, and exports and publishes `refs/squeal/<commit>` in one job. The same push deletes the refs of `main` commits older than the newest 100, and the refs of commits that never reached `main` (a merge group that did not land) once their results are more than 24 hours old. It needs `fetch-depth: 0` to tell the two apart: a shallow checkout deletes no ref of a commit it cannot place.
- **The token:** the job has `contents: write`, but `persist-credentials: false` keeps the token out of the checkout, so `npm ci` and `squeal ci export` run without it. Only the publish step gets it, as a git credential helper in `GIT_CONFIG_*` variables.
- **Merge queues:** upload parts and run `squeal-export` on `merge_group` instead of `push`, checking out `github.event.merge_group.head_sha`. Keep `squeal-export` out of the queue's required checks: `main` then moves without waiting for it, and developers use the nearest published results for the minute or two before the new ones appear.
- **Pull requests never publish:** `squeal ci publish` refuses a `pull_request` or `pull_request_target` run with "published nothing" (a warning through the action), so code a pull request brings cannot write results developers trust.
- **Stricter token isolation:** to keep `contents: write` out of any job that runs your repository's code, split export (`contents: read`, uploads `squeal-results.json.gz`) from publish (`contents: write`, a `fetch-depth: 0` checkout without install, downloads the export and runs only `squeal ci publish`).

### Run only the affected tests on pull requests

`squeal ci select` reads the export of the nearest `main` commit that has one and lists, per project, the test files a pull request's commit must run: a file whose recorded inputs are all unchanged since that export is kept. It needs git history and Node, no install. It plans shards from the recorded durations and writes `full`, `selected_count`, `shard_count`, `matrix` and `export_commits` to the step's outputs with `--github-output`. When it has no export, or a lockfile or toolchain file changed, the plan is full and every shard runs a share of the whole suite.

```yaml
name: Pull request tests

on:
  pull_request:

permissions:
  contents: read

jobs:
  plan:
    runs-on: ubuntu-24.04
    outputs:
      shard_count: ${{ steps.select.outputs.shard_count }}
      matrix: ${{ steps.select.outputs.matrix }}
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - uses: hearsay-tools/squeal/ci@v0
      - id: select
        run: |
          mkdir -p "$RUNNER_TEMP/squeal-select"
          squeal ci select --runner vitest --target-seconds 300 --max-shards 4 --out "$RUNNER_TEMP/squeal-select/plan.json" --github-output
      - uses: actions/upload-artifact@v4
        with:
          name: squeal-select
          path: ${{ runner.temp }}/squeal-select/
          retention-days: 1

  vitest:
    needs: plan
    if: needs.plan.outputs.shard_count != '0'
    runs-on: ubuntu-24.04
    strategy:
      matrix: ${{ fromJSON(needs.plan.outputs.matrix) }}
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - run: npm ci
      - uses: hearsay-tools/squeal/ci@v0
      - uses: actions/download-artifact@v4
        with:
          name: squeal-select
          path: ${{ runner.temp }}/squeal-select
      - run: squeal ci record --select "$RUNNER_TEMP/squeal-select/plan.json" --shard ${{ matrix.shard }}/${{ needs.plan.outputs.shard_count }} --out "$RUNNER_TEMP/squeal-parts" -- npx vitest run

  node-test:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - run: npm ci
      - uses: hearsay-tools/squeal/ci@v0
      - id: select
        run: squeal ci select --runner node-test --format args -z --out "$RUNNER_TEMP/node-tests" --github-output
      - if: steps.select.outputs.full != 'false'
        run: squeal ci record --out "$RUNNER_TEMP/squeal-parts" -- node --test --test-reporter=spec --test-reporter-destination=stdout --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr test/*.test.mjs
      - if: steps.select.outputs.full == 'false'
        run: xargs -0 -r squeal ci record --out "$RUNNER_TEMP/squeal-parts" -- node --test --test-reporter=spec --test-reporter-destination=stdout --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr < "$RUNNER_TEMP/node-tests"

  tests:
    needs: [plan, vitest, node-test]
    if: always()
    runs-on: ubuntu-24.04
    steps:
      - run: |
          echo "plan: $PLAN, vitest: $VITEST ($SHARDS shards), node-test: $NODE_TEST"
          [ "$PLAN" = success ] && [ "$NODE_TEST" = success ] || exit 1
          [ "$VITEST" = success ] || { [ "$VITEST" = skipped ] && [ "$SHARDS" = 0 ]; }
        env:
          PLAN: ${{ needs.plan.result }}
          VITEST: ${{ needs.vitest.result }}
          NODE_TEST: ${{ needs.node-test.result }}
          SHARDS: ${{ needs.plan.outputs.shard_count }}
```

Notes on the recipe:

- **An empty plan:** when no Vitest file needs to run, `shard_count` is `0`. GitHub refuses a matrix with no entries, so the `vitest` job carries `if: needs.plan.outputs.shard_count != '0'` and is skipped. A full plan never has `0` shards.
- **The required check:** make branch protection require `tests`, not the shard jobs. A skipped job counts as passing for branch protection, and the shard names change with the shard count; `tests` fails unless every job passed or the `vitest` shards were skipped on an empty plan.
- **Vitest:** `squeal ci record --select <plan> --shard i/n` drops, inside Vitest, the files the plan proved unchanged and the files of other shards. It never drops a file the plan does not know, such as a new test file or a new project, and an empty shard passes. Do not pass Vitest a file list, `--shard` or `--changed`: Vitest's own filters are substring matches, and with them Squeal leaves the run as it is.
- **Other runners take the file list:** always through `xargs -0 -r` (or a guard on `selected_count != '0'`), since `node --test`, `jest` or `pytest` with no file runs everything. Run the runner's whole command when `full` is not `false`: a full plan's list need not name every test file (an export from before 0.1.786 records no test-file patterns, so its plan is full and lists only the files that export ran). The lines below are for a plan whose `full` is `false`:

  ```sh
  squeal ci select --runner node-test --format args -z | xargs -0 -r node --test
  squeal ci select --runner jest --format args -z | xargs -0 -r npx jest
  squeal ci select --runner pytest --format args -z | xargs -0 -r pytest
  ```

- **One runner per plan:** with `--github-output`, shards or `--format args`, name one runner with `--runner` or the projects with `--project`. Shard jobs read the plan job's `--out` file; they do not plan again, since a new export published meanwhile would split the files differently.
- **The Node:** `ci select` compares the export's Node with `.node-version` (or `.nvmrc`); a matrix over several Node versions or systems plans once per entry with `--target-node`, `--target-platform` and `--target-arch`.
- **`main` keeps the full suite:** pull request runs select; `main` and merge queue runs run everything and remain the only ones that publish.

### Reuse an earlier push's passes in a pull request

Optional. A later push of a pull request can keep the files that passed on its earlier push, not only those of `main`'s export. Each run saves its own export in a cache scoped to the pull request, and the next push's plan reads it beside `main`'s. Squeal checks the earlier export by the content of each input (git blob and tree ids), so it holds after a force-push or after `refs/pull/<N>/merge` moved. A file that failed is never carried: it runs again on the next push. These exports hold passes only, never coverage; keep this off if your pull requests need full coverage on every push. Pull requests from forks cannot save to the base repository's cache, so they plan against `main`'s export alone.

Change the recipe above: the `plan` job restores the cache and plans with both exports, the `vitest` shards upload their parts, and a `squeal-carry` job writes and saves the new export.

```yaml
jobs:
  plan:
    # runs-on, outputs and the first three steps as above, then:
    steps:
      - uses: actions/cache/restore@v4
        with:
          path: ${{ runner.temp }}/squeal-pr
          key: squeal-pr-${{ github.event.number }}-${{ github.run_id }}-${{ github.run_attempt }}
          restore-keys: squeal-pr-${{ github.event.number }}-
      - id: main
        run: squeal ci select --runner vitest --out "$RUNNER_TEMP/squeal-main.json" --github-output
      - id: select
        run: |
          mkdir -p "$RUNNER_TEMP/squeal-select"
          set --
          for commit in $(printf '%s' "$MAIN_EXPORTS" | tr , ' '); do set -- "$@" --export "$commit"; done
          if [ -f "$RUNNER_TEMP/squeal-pr/squeal-pr-results.json.gz" ]; then
            cp "$RUNNER_TEMP/squeal-pr/squeal-pr-results.json.gz" "$RUNNER_TEMP/squeal-select/carry.json.gz"
            set -- "$@" --export "$RUNNER_TEMP/squeal-select/carry.json.gz"
          fi
          squeal ci select --runner vitest --target-seconds 300 --max-shards 4 --out "$RUNNER_TEMP/squeal-select/plan.json" --github-output "$@"
        env:
          MAIN_EXPORTS: ${{ steps.main.outputs.export_commits }}
      # then upload squeal-select as above

  vitest:
    # as above, then after the record step:
    steps:
      - uses: actions/upload-artifact@v4
        if: always()
        with:
          name: squeal-parts-${{ matrix.shard }}
          path: ${{ runner.temp }}/squeal-parts/
          retention-days: 1

  squeal-carry:
    needs: [plan, vitest]
    if: always() && needs.plan.result == 'success'
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - run: npm ci
      - uses: hearsay-tools/squeal/ci@v0
      - uses: actions/download-artifact@v4
        with:
          name: squeal-select
          path: ${{ runner.temp }}/squeal-select
      - uses: actions/download-artifact@v4
        with:
          pattern: squeal-parts-*
          path: ${{ runner.temp }}/squeal-parts
          merge-multiple: true
      - id: export
        run: |
          mkdir -p "$RUNNER_TEMP/squeal-parts" "$RUNNER_TEMP/squeal-pr"
          set -- --select "$RUNNER_TEMP/squeal-select/plan.json" --with-input-hashes
          if [ -f "$RUNNER_TEMP/squeal-select/carry.json.gz" ]; then set -- "$@" --carry "$RUNNER_TEMP/squeal-select/carry.json.gz"; fi
          squeal ci export "$@" --parts "$RUNNER_TEMP/squeal-parts" --out "$RUNNER_TEMP/squeal-pr/squeal-pr-results.json.gz"
          if [ -f "$RUNNER_TEMP/squeal-pr/squeal-pr-results.json.gz" ]; then echo "saved=true" >>"$GITHUB_OUTPUT"; fi
      - uses: actions/cache/save@v4
        if: steps.export.outputs.saved == 'true'
        with:
          path: ${{ runner.temp }}/squeal-pr
          key: squeal-pr-${{ github.event.number }}-${{ github.run_id }}-${{ github.run_attempt }}
```

- The `main` step finds the `main` export Squeal would read by itself; naming any `--export` turns that search off, so the `select` step names it beside the earlier push's export. A file is kept when either export proves it unchanged.
- `squeal import` and `squeal ci publish` refuse these exports, and `squeal ci proof` does not take them as evidence: they never reach `refs/squeal/*`.

### Skip a duplicate full run on main

When a `main` commit differs from an earlier one whose full suite passed only in paths your tests never read (documentation, for example), `squeal ci proof` shows it and the run can skip its tests. Squeal ignores no path by default; list them in `squeal.config.json`, with `!` to take a path back:

```json
{ "ci": { "proof": { "ignore": ["docs/**", "**/*.md", "!docs/examples/**"] } } }
```

`ci proof` never ignores `squeal.config.json`, a path `inputs` names, or a path a test of the earlier commit's export read. Add a `proof` job to the first workflow and make the test jobs depend on it:

```yaml
jobs:
  proof:
    if: github.event_name == 'push'
    runs-on: ubuntu-24.04
    outputs:
      proven: ${{ steps.proof.outputs.proven }}
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 50
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - uses: hearsay-tools/squeal/ci@v0
      - id: proof
        run: |
          published=$(git ls-remote origin 'refs/squeal/*')
          set --
          for commit in $(git rev-list --first-parent --max-count=30 HEAD^); do
            case $published in *"refs/squeal/$commit"*) ;; *) continue ;; esac
            git fetch --no-tags origin "+refs/squeal/$commit:refs/squeal/$commit" || continue
            set -- "$@" --against "$commit"
            [ $# -lt 6 ] || break
          done
          if [ $# -eq 0 ]; then echo "proven=false" >>"$GITHUB_OUTPUT"; exit 0; fi
          squeal ci proof "$@" --github-output

  test:
    needs: proof
    if: ${{ !cancelled() && needs.proof.outputs.proven != 'true' }}
    # the rest of the job as in the first workflow
```

- `--against` takes only commits whose full suite passed. A commit with a `refs/squeal/<sha>` ref qualifies: its export job ran after every test job passed. A run that skipped its tests publishes no ref, so a proof never rests on another proof.
- Give `node-test` the same `needs` and `if`. `squeal-export` already waits for the test jobs, so a skipped run publishes nothing, and developers' Squeal uses the nearest earlier export.
- On a pull request the `proof` job is skipped and the tests run, which is why `test` checks `!cancelled()` rather than the default success of its needs.

### Squeal never decides your CI result

- When Squeal cannot run (for example on an older Node), it warns in the log and step summary and passes through: `squeal ci record` exits with your command's code and ignores `--select` and `--shard`, so each shard runs the whole command; `export` and `publish` exit `0`; `select` writes a full plan, every output key and the `--out` file, and exits `0`; `proof` writes `proven=false` and exits `0` (`1` with `--exit-code`).
- When recording fails, your test command's exit code still decides the step.
- When `export` or `publish` fails, it logs a warning and exits `0`. When `select` or `proof` fails, it warns and leaves the same full plan or `proven=false`.
- Only a workflow usage error (such as an unknown flag) fails a step. No `continue-on-error` is needed.

### Squeal versions in CI

Every Squeal release moves `v0` while CI action inputs and commands stay compatible (breaking changes start `v1`). To pin an exact commit instead, write `uses: hearsay-tools/squeal/ci@<commit> # v0` (Renovate `helpers:pinGitHubActionDigests` and Dependabot via plain `v<version>` tags keep pins current). Commit pins written before the 2026-11-17 history rewrite must be updated to the tag's new commit.

## Results from CI with Squeal's actions

These two workflows share results through Git. Start with the full run on your default branch to give pull requests a baseline. Pin Node (22.19 or newer) in `.node-version` and set `"shared": { "ref": "refs/squeal" }` in `squeal.config.json` as in [Results from CI](#results-from-ci). Without a baseline, pull requests run the full suite.

Each action includes setup. Keep your own checkout, dependencies and test command. Use Linux runners on GitHub.com and one pipeline per workflow run. Artifacts last one day and belong to one run attempt. To recreate them, re-run all jobs together.

**Pull requests:** plan once, then run the affected Vitest files across up to four shards.

```yaml
name: Pull request tests

on:
  pull_request:

permissions:
  contents: read

jobs:
  plan:
    runs-on: ubuntu-24.04
    outputs:
      shard_count: ${{ steps.select.outputs.shard_count }}
      matrix: ${{ steps.select.outputs.matrix }}
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - id: select
        uses: hearsay-tools/squeal/select@v0
        with:
          target-seconds: "300"
          max-shards: "4"

  vitest:
    needs: plan
    if: needs.plan.outputs.shard_count != '0'
    runs-on: ubuntu-24.04
    strategy:
      matrix: ${{ fromJSON(needs.plan.outputs.matrix) }}
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - run: npm ci
      - uses: hearsay-tools/squeal/record@v0
        with:
          shard: ${{ matrix.shard }}
          command: npx vitest run

  tests:
    needs: [plan, vitest]
    if: always()
    runs-on: ubuntu-24.04
    steps:
      - run: |
          echo "plan: $PLAN, vitest: $VITEST ($SHARDS shards)"
          [ "$PLAN" = success ] || exit 1
          [ "$VITEST" = success ] || { [ "$VITEST" = skipped ] && [ "$SHARDS" = 0 ]; }
        env:
          PLAN: ${{ needs.plan.result }}
          VITEST: ${{ needs.vitest.result }}
          SHARDS: ${{ needs.plan.outputs.shard_count }}
```

- `select` plans once and uploads the plan; its outputs are `matrix`, `shard_count`, `full`, `selected_count` and `export_commits`, as `squeal ci select --github-output` writes them. Each shard's `record` downloads that plan and reads the shard count from it, so every shard splits the same files even when a newer export appears during the run.
- **Guard on `shard_count`, nothing else.** Only `shard_count` `0` means nothing to run. A full plan (no export yet, or a lockfile changed) can name no file and still ask for four shards; a missing output is not an empty plan, and the matrix then fails rather than skips. Make branch protection require `tests`: it passes when every shard passed or the shards were skipped on a plan with `0` shards.
- `shard` in `record` is the matrix's shard number, and is for Vitest only. If the plan cannot be read, the shard warns and runs your whole command. Other runners keep the `squeal ci select --format args` lines above.
- `command` is Bash from your workflow, run once with `pipefail`; its exit code is the step's. Never put pull request text (titles, branch names) in it.

**Default branch:** run everything and publish the results. Replace `main` if your default branch has another name.

```yaml
name: Tests

on:
  push:
    branches: [main]

permissions:
  contents: read

jobs:
  test:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - run: npm ci
      - uses: hearsay-tools/squeal/record@v0
        with:
          command: npx vitest run

  squeal-export:
    needs: test
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
        with:
          persist-credentials: false
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - run: npm ci
      - uses: hearsay-tools/squeal/export@v0

  squeal-publish:
    needs: squeal-export
    runs-on: ubuntu-24.04
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: actions/setup-node@v4
        with:
          node-version-file: .node-version
      - uses: hearsay-tools/squeal/publish@v0
        with:
          keep: "100"
```

- `record` without `shard` records the whole command. To split a full run your own way, pass `shard: i/N` (for example `${{ matrix.shard }}/3`) to a command that already runs shard `i` of `N`; `squeal ci export` then needs every shard. To record several different jobs, use the setup in [Results from CI](#results-from-ci).
- `squeal-export` runs only after the tests passed, in a checkout of the same commit with your dependencies, and has no write permission. It uploads the export only when `squeal ci export` wrote one.
- `squeal-publish` is the only job with `contents: write`, and installs nothing. It publishes only on a push to the default branch or a `merge_group` run, from the checkout's own credentials; the action takes no token. `fetch-depth: 0` lets it delete old refs (`keep`, default 100), as in the setup above.
- `publish` has no output that says it published. A pull request, a missing export or a refusal leaves a warning and a passing step.
- For a merge queue, add `merge_group:` to `on:`.

## Project docs

- [Product vision](docs/vision.md)
- [Development process](docs/process.md)
- [Styleguide](docs/styleguide.md)
- [Work board](docs/board.md)
- [Specifications](docs/specifications/)
- [Architecture decisions](docs/decisions/)

## License

Licensed under the [Apache License, Version 2.0](LICENSE). Third-party software bundled in Squeal's CLI and plugin distributions is listed in [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES).
