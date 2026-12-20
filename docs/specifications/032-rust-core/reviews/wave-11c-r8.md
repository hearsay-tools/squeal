FAIL 5db60b3433f06c7eeb53a366db9528d07a0fdec2

One proven blocker, R8-B12. No other should-fix items or nits. Rows 032-346 and 032-347. Narrow review of `763c86350b..5db60b3433` against [R7](wave-11c-r7.md) and [the brief](../tasks/wave-11c.md). The exact R7 reproductions pass, but the new relative-root lookup can ask consent for the wrong worktree and signal a daemon whose root is missing.

## Verification

Linux x64, temporary HOME and XDG directories. `export GIT_NO_REPLACE_OBJECTS=1 CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=3`. Parent's prebuilt debug `squeal --version`: `0.1.812`. No local full suite, live installation or benchmark. Step 6c unverified: no job or inputs on the rows, no daemon or store code in this delta.

```text
git rev-parse HEAD HEAD^{tree}
5db60b3433f06c7eeb53a366db9528d07a0fdec2
c64d409356fac9d1f521f153bb7cb19548c76fa5
git diff --stat 763c86350b..HEAD     2 files changed, 230 insertions(+), 69 deletions(-)
git diff --check 763c86350b..HEAD    empty
git status --short                    empty before and after build, checks and probes
pnpm install --frozen-lockfile --store-dir=<pnpm store>   Done in 1.8s using pnpm v12.15.0
pnpm run build                        exit 0 (Node 26)
```

Both Node v26.13.0 and v22.19.0, first on PATH and in `SQUEAL_NODE`, with the other in `SQUEAL_PEER_NODE`:

```text
sh -n install.sh                     exit 0
SQUEAL_BIN=<debug binary> squeal hold -- pnpm exec vitest run test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts test/cli/install-sh.test.ts test/cli/install-antigravity.test.ts
                                     4 files, 80/80 passed per Node (42.82 s / 44.28 s)
pnpm run lint                        exit 0, 3 warnings, 2 infos
pnpm run typecheck                   exit 0
pnpm run check:private               7629 added lines in 47 files, ok (local denylist empty, skipped)
pnpm run check:version origin/main   0.1.812 -> 0.1.812, adapter 1.0.4 -> 1.0.4, ok
```

`squeal status --wait 60000 install.sh test/cli/install-sh-rust.test.ts`: initial startup timeout. Repeat at revision 7: 15 selected current, no known failures. Worktree: one unrelated unknown of 2905 (`test/checkout/left-under.test.ts`).

`gh run view <id> --json databaseId,name,attempt,headBranch,headSha,status,conclusion,jobs`: `cand/032w11c-r8`, exact SHA above.

| Workflow | Run | Result |
| --- | --- | --- |
| Private material | 50566255549 | Attempt 1 success |
| Rust release bundles | 50566277922 | Attempt 1 success, all four targets |
| Rust parity | 50566255530 | Attempt 1 failure, native hook processes (dev-first). Other five jobs passed. |
| Rust | 50566275314 | Attempt 1 failure, Ubuntu ARM. Ubuntu x64 and macOS passed. |
| CI | 50566255543 | Attempt 1 success, all six Node 22 shards, Node 24, Node 26 and CI result |

Job `156027745914`: 94 passed, 1 failed, 3 filtered out. `endings::slow::first_poll_rotates_once_then_holds_on_the_new_nonce` panicked at `crates/squeal-daemon/tests/hook_process/fixture.rs:176`. Job `156027812901`: 263 passed, 1 failed. `status_at::live::regressions::accepts_both_zero_wait_asks_while_installing` panicked at `crates/squeal-cli/tests/status_at/live/regressions.rs:77`. Both paths are unchanged. Neither failure is the reason for this verdict.

## R8-B12. Proven: a missing relative root can pass confirmation and publish

`install.sh:894-919,960,994,1019-1020`. Row 032-347 requires confirmed cutover. Rust canonicalizes the path as supplied (`rust/crates/squeal-cli/src/daemon/mod.rs:66-68`). `resolve(cwd,rawRoot)` at line 909 instead removes `tree/..` before `realpathSync` sees it. Even a missing `tree` then resolves to the launch directory. For a foreground native daemon, the lifetime lock identifies the clone, but line 919 exempts `daemon` from matching the resolved path to it. Rechecking the same incorrect path does not prove which worktree the user confirmed.

Use the isolated [R6 fixture](wave-11c-r6.md#r6-b12-proven-blocker-shell-switches-with-a-live-writer-launched-through-path), with a committed `nodeTest` project, `node_modules/` directory, local `0.1.812` bundle and `$HOME/My App/bin` first on PATH. Start in a fresh HOME per case:

```sh
cd "$HOME"
ln -s squeal-beta 'My App/bin/squeal'
ln -s "$HOME/work tree/node_modules" tree
squeal daemon tree/..
```

Wait for the runner host and an open `$HOME/work tree/.git/squeal/daemon-lifetime.lock`. From a second terminal in the same environment:

```sh
cd "$HOME/work tree"
unlink "$HOME/tree"
sh "$installer" --native --version 0.1.812 --pi
```

The PTY listed only `$HOME`, not `$HOME/work tree`. Answering `y` yielded `Installed native Squeal 0.1.812`, exit 0, `current` published, daemon exited by SIGTERM and runner host gone. Required: refuse without signalling or publishing. Even without `unlink`, `--yes` printed the wrong root. A second PTY case needs no `..`: launch `squeal daemon ./tree` with `tree` pointing directly to `work tree`, then repoint it to a different `git init` checkout before the scan. Confirmation named only the other checkout, but `y` killed the original writer and published.

| Daemon / runner host stopped | Node 26 | Node 22 |
| --- | --- | --- |
| Missing `tree` in `tree/..` | 2131482 / 2131498 | 2131874 / 2131890 |
| Repointed `./tree` | 2131622 / 2131638 | 2131971 / 2131987 |
| Intact `tree/..`, wrong label | 2130712 / 2130728 | 2132048 / 2132064 |

Resolve the raw relative components physically from the writer's cwd, without lexical normalization first. Validate the resulting worktree against the held clone, including linked worktrees. Refuse ambiguous or missing roots before signalling. Extend `test/cli/install-sh-rust.test.ts:345-353,383-414` to cover these paths with a registered daemon and assert the confirmation root, signal outcome and `current` state.

## What fits

Independent probes on both Nodes, same fresh fixture, `sh "$installer" --native --version 0.1.812 --yes --pi` except where noted:

- Native PATH `squeal daemon .` and TS `node <bundle>/squeal.mjs daemon .` listed the PID and canonical worktree, exited 0, drained daemon and runner host and left no nonempty WAL. TS had moved to `.git/squeal` and its store process was listed too. Native daemon/host: 2127163/2127179 and 2129320/2129336. TS: 2127245/2127284 and 2129394/2129429.
- `squeal-link --serve-live "$PWD/.git"`, then absolute `squeal-beta start`: repointing the alias to a copy before discovery or at the PTY prompt (omit `--yes`, then answer `y`) returned 1 with `daemon executable changed for PID`. Both processes survived, `current` absent. Same refusal for a same-name alias and a deleted executable. Removing a plain `./tree` root gave `cannot resolve daemon root for PID`, exit 1, same preservation.
- Lockless Node scripts `squeal --serve-live <common>`, `squeal.mjs daemon .`, `squeal.mjs daemon ./missing` and `unrelated.mjs daemon .` were not listed or stopped. Install exited 0.
- `install.sh:977-987`: a non-dumpable same-UID fixture with daemon-shaped argv gave real `EACCES` on `/proc/<pid>/environ`. A preload logged the actual reads and released the dying fixtures after the first stat. Live `S` to `S` after 25/26 ms: exit 1, process untouched, no `current`. `S` to `Z` and `S` to `ENOENT` after reaping: skipped, exit 0 on both Nodes.
- D3: only `install.sh` and `test/cli/install-sh-rust.test.ts` changed. No Rust, shims, SQLite v1 schema, key inputs, `KEY_FORMAT_VERSION = 21`, protocol, plugin, package or 47-entry inventory changes. Package and stable `SQUEAL_VERSION` remain `0.1.812`.

## Next wave

Do not land this SHA. Apply the step 6 repair budget. Preserve bundle verification before drain, worktree before store, shell's 15 s per group and Rust's 60 s stop budget. Re-review the repaired SHA and check its CI.
