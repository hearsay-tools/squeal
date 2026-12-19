# Wave 11a-2 review: FAIL

**6 proven blockers, 0 should-fix, 0 nits.** `cand/032w11a-2`, `a8d26a0f1d7ff84b21d3d88ab9130fb3dc210380..c641e26ea9e1f9b7e71d580a2742a3f35158820c`. B3 is 032-337. The others are 032-342.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w11a-2` returned `c641e26ea9e1f9b7e71d580a2742a3f35158820c` twice. `git diff --shortstat a8d26a0f1d..HEAD`: 60 files changed, 6627 insertions, 203 deletions. `git diff --check a8d26a0f1d..HEAD` and `git status --short`: empty.
- `pnpm install --frozen-lockfile` (pnpm 12.15.0, 325 packages), `pnpm run lint` (5526 files, 3 warnings, 2 infos, no fixes), `pnpm run typecheck`, `pnpm run build`: each exited 0. Tree stayed clean.
- `gh run list --commit $(git rev-parse HEAD)` and `gh run view <id> --json name,headSha,status,conclusion,jobs,attempt`: all three at this SHA, attempt 1. Private material `50483392104` passed. Rust `50483392056` passed Ubuntu x64 and ARM, **failed macOS 26**. `gh run view 50483392056 --log-failed`: `122 passed; 2 failed`, exit 101. One is B6. The other is `rust/crates/squeal-cli/tests/transfer/daemon.rs:31` (`WouldBlock`, import exited 0 not 1). The latter test is outside the diff. Attribution unverified, not a finding.
- Rust parity `50483392222`: all six jobs passed. `gh api --allow-escape-sequences repos/{owner}/{repo}/actions/jobs/155770139111/logs`: `5 passed (5)`, `315 passed (315)` for CLI parity on Node 22.19.0. The engine step used both Nodes. Separate 315-case run on Node 26 unverified.
- Squeal revision 0: `Tests not listed: remote dormant (starts on first code edit or squeal run)`. Affected tests unverified. No live status call, local Cargo build or full Vitest suite. Step 6c benchmark inputs would be `0.1.812` (`ace84ed8f3`) vs `c641e26ea9` (`@hooks`, `@contention`): no job owner or result supplied. Unverified, no sandbox launched.

For the targeted checks below, `R` is the supplied debug binary, `T` the committed `plugins/claude-code/dist/cli/squeal.mjs` run with Node 26.13.0. `SQUEAL_RUNNER_HOST=$T`, disposable git repositories and isolated HOME, TMPDIR and XDG directories. Ran Rust first for cold gates. `git show --stat -1` changes only board and test fixture since `f982b9282a`. The local binary corroborates the candidate source paths below, not an independently verified exact-SHA build. Common test config: `{"nodeTest":[{"name":"node","include":["*.test.cjs"]}]}`.

## Blockers

Paths in this section are relative to `rust/crates/squeal-cli/src/` unless rooted at a repository directory.

### B1. Proven: proof certifies a comparison missing a generated input

`proof/checkout.rs:74-91` derives `absent` only from additions between commits. `proof/sides.rs:42-54` checks those and a tracked diff, then admits reuse or execution. Neither catches a required untracked file in the caller. Spec 023 D4.9/D5.2 and `src/cli/proof-side.ts:134-154` require the held-input check, separate from the missing-import check.

In a package with a name and version, commit `x.cjs` exporting 3, then 2. Keep the same node:test in both commits: try `require('./generated.cjs')`, fall back to `require('./x.cjs')` on error and assert the value is 2. Leave `generated.cjs` exporting 2 untracked. Run `proof x.test.cjs --case source --source x.cjs --base HEAD^ --repeat 2 --json`:

- Rust: exit 0, `dirty: ["generated.cjs"]`, `proven`, 3 runs. The fallback creates a red the caller would not see.
- TS: exit 3, `not comparable`, `needs generated.cjs`, 0 runs.

**Fix:** Before reuse or execution on each side including control, apply `src/core/commit-side/needs.ts` to the keyed loads against the side and caller HEAD. Account for intentional overlays, hidden paths and tracked links. Refuse unheld generated inputs present in the checkout or caller. Keep absent-at-both resolution candidates valid. Pin both cases.

### B2. Proven: `code --base --narrow` misses a failing importer and exits 0

`code_gate/scope.rs:147-173` keeps direct importers and immediately continues when no namesake exists. It never fills the remaining tier from transitive readers. The namesake path ranks direct files by path, not duration. `code_gate/collect.rs:91-112` then leaves out a selected file. This breaks `reference/commands.json:184-185` and 026 D5.2.

Commit `x.cjs` exporting a function returning 1, `wrapper.cjs` re-exporting `require('./x.cjs')`, `direct.test.cjs` expecting the direct call to return 2 and `other.test.cjs` expecting the wrapper call to return 1. Change only the function to return 2. Cold `code --base HEAD --narrow --json`:

- Rust: exit 0, `pass`, `scope.narrowed: 1`, only `direct.test.cjs` measured, `other.test.cjs` in `loaders.leftOut`. Repeated in a fresh clone.
- TS: exit 3, `incomplete`, both selected and measured, `other.test.cjs` failed, `gap: "test-failed"`.

**Fix:** Match `src/core/code/gate/narrow.ts:53-94` and `selectEditWork` per source and group, including direct fallback, observed direct marks, transitive/runtime readers and stored duration ranking. Pin this cold case and a warm duration tie-break. Do not solve it by running the whole closure.

### B3. Proven: a new session silently loses the existing worktree's hooks

`daemon/settings.rs:52-78` excludes `CODEX_SESSION_ID` but retains `CODEX_THREAD_ID` and `CLAUDE_CODE_SESSION_ID`. These are real launcher inputs (`plugins/codex/bin/squeal-launcher:113,176`). `hook/provider.rs:50-99` reconstructs settings each call. `rust/crates/squeal-daemon/src/socket/mod.rs:76-83` compares the entire environment. `service/hooks.rs:233-238` and `service/registry.rs:252-264` in that crate reject a mismatch. The client maps the refusal to `hook unavailable`.

With coverage disabled, an empty `node_modules`, one passing test and `SQUEAL_HOOK_DEBUG=1`, sent distinct SessionStart requests (`session_id`, `cwd`, `source: startup`) to `hook codex session-start` in the same worktree. Thread A registered and printed SQUEAL. Thread B returned 0, **empty stdout**, stderr `squeal codex session-start hook: hook unavailable`. A third session with thread A worked. Claude Code with its own session environment failed too, then worked with the original environment. Reproduced twice; same detached daemon, orderly shutdown. The existing shared-clone test varies the payload, not the environment this way.

**Fix:** Separate volatile harness/session metadata from immutable validation settings at construction. Preserve validation-relevant environment differences, owner/registration pins and conflict checks. Exercise two real thread environments and a harness switch through session-start, post-tool-use and stop.

### B4. Proven: gate removes the failure log and omits machine evidence

`code_gate/runner.rs:179-196` creates logs under the runner's `TempDir`. `code_gate/collect.rs:187-194,219-288` closes the runner and emits neither `log` nor `estimate`. Spec 020 D3.5/D7/D17.1 and 032 D15 protect the diagnostic path and machine fields, not just the verdict.

Cold `code --base HEAD^ --json` on one changed function and one passing loader: both exited 0, but only TS gave `runs[0].estimate` = `{"seconds":null,"files":1,"known":0,"width":4}`. In B2's edit with **two direct** importers (`x.test.cjs` expects 2, `other.test.cjs` expects 1), `code --base HEAD --narrow --json` exited 3 in both. TS gave the estimate and `runs[0].log` pointing to a kept `runs/gate-…` directory. Rust gave neither. The failing test name does not recover the deleted diagnostics.

**Fix:** Compute the run estimate after parts/store selection, before setup. Retain failed/unfinished logs securely before runner cleanup, report a usable path and test that it survives process exit. Keep SQLite read-only per this wave. Coordinate retention/pruning with the store owner rather than creating a second writer.

### B5. Proven: proof skips installation in supported package layouts

`proof/checkout.rs:108,131-154` returns success without starting any installer when the only lock is `npm-shrinkwrap.json`, `bun.lock` or `bun.lockb`. A fresh clone of an npm project using shrinkwrap and importing a package from `node_modules` then runs without that dependency. No lock plus `package.json` also skips install. With multiple locks the loop ignores `packageManager`. This follows directly from the exhaustive three-name loop, not a claim about a particular package registry. Compare 023 D4.3/D5.1, `src/core/checkout/install.ts:44-49` and `src/core/scheduler/install-command.ts`.

**Fix:** Use the existing `squeal_remote::tree_install::install_command` selection on each mixed tree's manifest and locks. Preserve the install ceiling, check tracked bytes afterward and surface install failure as setup, not test evidence. Test shrinkwrap-only, declared manager among two locks and plain manifest with local manager fixtures.

### B6. Proven: exhausting the proof budget during startup loses the rerun

`code_gate/runner.rs:142-152,170-174` turns runner startup/listing errors into strings and closure errors into `None`. `proof/mod.rs:113-131,168-180,219-221,268-270` treats them as ordinary unknowns, counting only a later budget marker. Contrast `src/cli/proof-green-steps.ts:124-143` and `src/cli/proof.ts:92-108`.

Exact-SHA macOS CI failed `rust/crates/squeal-cli/tests/proof/mod.rs:198`: `--repeat=2 --timeout=1` returned 3 but `notRun` was `Int(0)`, expected `1`. The earlier store and repeat assertions passed. Independent startup-only check: set `SQUEAL_NODE` to a wrapper delaying Node 1.4 s, add `--timeout 1` to B1. Exit 3, `usedMs: 1009`, `runner host: start #1 timed out`, `runs: 0`, `notRun: 0`, `rerun: null`. CI does not establish which setup step ran out there.

**Fix:** Carry a typed deadline outcome through setup, listing, keying and execution. Count files still waiting to start and emit the longer rerun. Keep genuine setup errors and already-started timeouts distinct. Add a controlled delayed-host test instead of weakening the macOS assertion.

## Should-fix and nits

None. No incidental JS or prose difference contributes to FAIL.

## What fits

- `git diff a8d26a0f1d..HEAD -- rust/Cargo.lock`: six existing workspace edges only. Zero lock entries for `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, `hyper`. `rust/Cargo.toml:15` still denies unsafe code. No new unsafe block or allowance. Existing exceptions are not literally limited to allocator/setsid: e.g. the poll allowance at `remote/sleep.rs:141` was already at line 136 of the base. No TS source, plugin dist, frozen schema or key-version definition change.
- `squeal-cli/Cargo.toml:16` enables `daemon-allocator` and the binary installs it. `nm` found jemalloc in the supplied debug binary. `readelf -p .rodata "$R" | grep -E 'private-pair|bench-run|scratch-probe'` returned no matches. `"$R" --version`: 0.1.812. `"$R" hook --scratch`: exit 2. This is not a release-size measurement.
- `scratch/live.rs`, `scratch/socket.rs` and `launch/spawn.rs` separate live and development checks, admit owned 0775 roots, create a 0700 store directory, check lock/DB/sidecar identities and reject links. Runtime path must fit `<104` bytes or use the fallback. Private socket publication and detached `current_exe` launch retain the lifetime lock. `tests/daemon/mod.rs` covers v1 results, a linked DB refusal and all three harnesses. The isolated hook probe saw `backgroundThread: true`, `dirtyDecayMs: 1000` and `drained: true`.
- `writer/database.rs:119-181` uses NOFOLLOW and validates the full fingerprint before committing lazy contract DDL. After TS gate seeding and `timeout -s TERM 2 "$R" daemon .` (124), read-only SQLite checks returned `user_version=1` for main, code and lint and two main result rows. `code_gate/cache.rs` uses read snapshots, not a new writer. The passing loader's coverage and score matched TS. No claim of exhaustive parts or cache parity.
- `remote/sleep.rs:228-305` resolves the real worktree before addressing it, tries live tag 13 before legacy, and does not replay a lost poll. `tests/remote/pools/live.rs` checks the untouched legacy listener, one provider sleep and no provider call for a removed worktree.

## Inputs for the repair wave

1. Fix B3 before further hook wiring. Retain the caller deadline and the 2 s connect cap. Test the same live owner with distinct sessions, not one fresh daemon per case.
2. For proof, carry B6's one deadline (default 600 s) through B5's mixed checkout and install (at most 300 s or the time left), then B1's held-input check before cache or run. Red evidence gates green; unconditioned control comes last. Verify cleanup and unchanged caller index, files and stores on error too.
3. For the gate, apply B2 before parts and keyed store reuse, then B4 before prepare/run and before teardown. Keep one 600 s default run budget. Check cold and warm gates, real parts, both Node versions and usable failure diagnostics. Recheck all three CI runs on the repair SHA, including macOS and the outstanding transfer result. Benchmark evidence remains outstanding.
