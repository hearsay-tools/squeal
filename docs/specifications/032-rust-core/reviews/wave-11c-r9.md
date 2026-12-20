FAIL 2e82ae2ed633b6d0263ebe9e52a6a82c91ceb788

One proven blocker, R9-B12. No other should-fix items or nits. Rows 032-346 and 032-347. Narrow delta `e0427473fa..2e82ae2ed6` against [R8](wave-11c-r8.md) and [the brief](../tasks/wave-11c.md). The exact R8 cases pass. The new clone-membership check still accepts a retargeted root and can stop a writer without naming its active worktree.

## Verification

Linux x64. Isolated HOME and XDG directories. `export GIT_NO_REPLACE_OBJECTS=1 CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=3`. Parent's prebuilt debug `squeal --version`: `0.1.812`. No live install, local full suite or benchmark. Step 6c unverified: no job or inputs on the rows, no daemon or store code in this delta.

```text
git rev-parse HEAD HEAD^{tree}
2e82ae2ed633b6d0263ebe9e52a6a82c91ceb788
e03d808975f2e01328c62631fda9c621a0bcb106
git diff --stat e0427473fa..HEAD     2 files changed, 124 insertions(+), 9 deletions(-)
git diff --check e0427473fa..HEAD    empty
git status --short                    empty before and after build, checks and probes
pnpm install --frozen-lockfile --store-dir=<pnpm store>   Done in 1.8s using pnpm v12.15.0
pnpm run build                        exit 0 (Node 26)
```

Both Node v26.13.0 and v22.19.0, first on PATH and in `SQUEAL_NODE`, with the other in `SQUEAL_PEER_NODE`:

```text
sh -n install.sh                     exit 0
SQUEAL_BIN=<debug binary> squeal hold -- pnpm exec vitest run test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts test/cli/install-sh.test.ts test/cli/install-antigravity.test.ts
                                     4 files, 87/87 passed each (46.31 s / 49.14 s)
pnpm run lint                        exit 0, 3 warnings, 2 infos outside delta
pnpm run typecheck                   exit 0
pnpm run check:private               7833 added lines in 48 files, ok (empty local denylist skipped)
pnpm run check:version origin/main   0.1.812 -> 0.1.812, adapter 1.0.4 -> 1.0.4, ok
```

`squeal status --wait 60000 install.sh test/cli/install-sh-rust.test.ts`: revision 8, 15 selected current, no known failures. Worktree: one unrelated unknown of 2905 (`test/checkout/left-under.test.ts`).

`gh run view <id> --json databaseId,name,attempt,headBranch,headSha,status,conclusion,jobs`: `cand/032w11c-r9`, exact SHA above.

| Workflow | Run | Result |
| --- | --- | --- |
| Private material | 50568840466 | Attempt 1 success |
| Rust release bundles | 50568855656 | Attempt 1 success, all four targets |
| Rust parity | 50568840482 | Attempt 1 failure, native hook processes (dev-first). Other five jobs passed. |
| Rust | 50568852852 | Attempt 1 success, Ubuntu x64, Ubuntu ARM and macOS |
| CI | 50568840465 | Attempt 1 success, six Node 22 shards, Node 24, Node 26 and CI result |

Rust parity attempt 1, job `156035787082`: native hook processes (dev-first), 94 passed, 1 failed, 3 filtered out. `fixture::start::expired_after_prepare_cannot_claim_an_active_registration` panicked at `crates/squeal-daemon/tests/hook_process/history/start.rs:274`. That path is unchanged. This is not the reason for the verdict.

## R9-B12. Proven: a linked-worktree path can stand in for the actual active root

`install.sh:883-889,971-984,1016,1041-1042`. Row 032-347 requires confirmed cutover. The lifetime lock proves the clone. The new `cloneRoots.includes(root)` accepts any sibling in the clone's worktree list, even a stale entry now occupied by an unrelated repo. `roots` starts with that new target. The loop appends open linked roots but never checks the open main worktree. Discovery, confirmation and the final probe can agree on the wrong path.

Use the isolated [R6 fixture](wave-11c-r6.md#r6-b12-proven-blocker-shell-switches-with-a-live-writer-launched-through-path), with committed `nodeTest` project, `node_modules/`, packaged `0.1.812` and `$HOME/My App/bin` first on PATH. Start in a fresh HOME per case:

```sh
cd "$HOME"
ln -s squeal-beta 'My App/bin/squeal'
git -C 'work tree' worktree add --detach -q "$HOME/other"
# Omit the next two commands for the inactive sibling case.
mv other moved
git init -q other
ln -s "$HOME/work tree" tree
squeal daemon ./tree
```

Wait for `work tree/.git/squeal/daemon-lifetime.lock` and a runner host. In a second terminal in the same environment:

```sh
cd "$HOME/work tree"
unlink "$HOME/tree"
ln -s "$HOME/other" "$HOME/tree"
sh "$installer" --native --version 0.1.812 --pi
```

The PTY named **only** `$HOME/other`. The daemon had `$HOME/work tree` open, not `$HOME/other`. Answer `y`: exit 0, `current` published, both processes gone. In the stale case `git -C "$HOME/other" rev-parse --path-format=absolute --git-common-dir` returned `$HOME/other/.git`, not the held clone. `--yes` also switched. `strace -f -e trace=kill` recorded `kill(2293565, SIGTERM) = 0` and `kill(2293749, SIGTERM) = 0` in the two `--yes` runs.

| Daemon / runner host stopped | Node 26 | Node 22 |
| --- | --- | --- |
| Inactive sibling, PTY | 2259671 / 2259688 | 2261076 / 2261092 |
| Separate repo at stale path, PTY | 2260543 / 2260559 | 2261178 / 2261194 |
| Separate repo at stale path, `--yes` | 2293565 / 2293581 | 2293749 / 2293777 |

Verify the claimed foreground root against live registration evidence for that PID, not just Git's candidate list. Include the main worktree when collecting active roots. Refuse an unverified root before signalling or publishing. Extend `test/cli/install-sh-rust.test.ts:370-402` with both retargets, waiting for a real registration and asserting both PIDs survive and `current` stays absent. Keep a positive linked-root control.

## What fits

Independent probes on both Nodes, same fresh fixture, `sh "$installer" --native --version 0.1.812 --yes --pi` unless noted. Checked the full PID line, installer signals, process state and publication. Successful drains left neither daemon nor runner host alive and no nonempty `*-wal` in the store directory.

- `tree` pointing to `work tree/node_modules`: both `daemon tree/..` and `daemon "$HOME/tree/.."` named exactly `$HOME/work tree` and drained, exit 0. Unlinking `tree` before discovery for the relative form gave `cannot resolve daemon root for PID`, exit 1 with PTY and `--yes`.
- `daemon ./tree` repointed to a fresh independent repo with no linked history before discovery (PTY and `--yes`) or after PTY confirmation (second `ps` scan) gave `cannot verify daemon root for PID`, exit 1. The relative Node fixture holding the original TS worktree lock after retarget gave the same refusal. All refusals preserved the writer and any runner host, with no signal or `current`.
- Real native and TS `daemon .`, a native `./tree` pointing to its actual linked worktree, and registered `--serve-live` via `link/../squeal-beta` or `PATH=link/..:...` drained, exit 0. A repointed executable alias was refused without signalling or publishing. A lockless `node squeal.mjs daemon ./tree` was not listed or signalled, exit 0.
- D3: `git diff --name-only e0427473fa..HEAD` listed only `install.sh` and `test/cli/install-sh-rust.test.ts`. No Rust, shims, SQLite v1 schema, key inputs, `KEY_FORMAT_VERSION = 21`, protocol, plugin, package or 47-entry `inventory.txt` changes. Package and stable `SQUEAL_VERSION` remain `0.1.812`.

## Next wave

Do not land this SHA. Apply the step 6 repair budget. Preserve bundle verification before drain, worktree before store, shell's 15 s per group and Rust's 60 s stop budget. Re-review the repaired SHA and check its CI.
