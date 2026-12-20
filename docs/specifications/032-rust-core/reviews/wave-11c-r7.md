FAIL 961b0a4db4c2e7f6394a58125816a2c4a217df46

One proven blocker, R7-B12, with two ways to lose a live native writer. No other should-fix items or nits. Rows 032-346 and 032-347. Narrow re-review of `e0a19e29dc..961b0a4db4` against [R6](wave-11c-r6.md) and [the brief](../tasks/wave-11c.md). The exact R6 reproduction is fixed.

## Verification

Linux x64. `export GIT_NO_REPLACE_OBJECTS=1 CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=3`. Temporary HOME, XDG and scratch directories. Reused the parent worktree's debug `squeal` (`--version` printed `0.1.812`). No local full suite, live installation or benchmark. Step 6c unverified: no job or inputs on the rows, no daemon or store code in this delta.

```text
git rev-parse HEAD HEAD^{tree}
961b0a4db4c2e7f6394a58125816a2c4a217df46
3ac530447675f11e06f762339d5403a68edfa12d
git diff --shortstat e0a19e29dc..HEAD    2 files changed, 138 insertions(+), 14 deletions(-)
git diff --check e0a19e29dc..HEAD        empty
git status --short                        empty before and after build, tests and probes
pnpm install --frozen-lockfile --store-dir=<pnpm store>   Done in 1.8s using pnpm v12.15.0
pnpm run build                            exit 0 (Node 26)
```

Both Node v26.13.0 and v22.19.0, selected first on PATH and in `SQUEAL_NODE`, with the other in `SQUEAL_PEER_NODE`:

```text
sh -n install.sh                         exit 0
SQUEAL_BIN=<debug binary> squeal hold -- pnpm exec vitest run test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts test/cli/install-sh.test.ts test/cli/install-antigravity.test.ts
                                         4 files, 68 passed per Node (38.48 s / 37.93 s)
pnpm run lint                            exit 0, 3 warnings, 2 infos
pnpm run typecheck                       exit 0
pnpm run check:private                   7394 added lines in 46 files, ok (local denylist empty, skipped)
pnpm run check:version origin/main       0.1.812 -> 0.1.812, adapter 1.0.4 -> 1.0.4, ok
```

`squeal status --wait 60000 install.sh test/cli/install-sh-rust.test.ts`: startup wait timed out. With this worktree's daemon socket linked in the temporary runtime directory, revision 7: 15 selected current, no known failures. Worktree: 1 unknown of 2905 (`test/checkout/left-under.test.ts`).

`gh run view <id> --json databaseId,name,attempt,headBranch,headSha,status,conclusion,jobs`: `cand/032w11c-r7`, exact SHA above.

| Workflow | Run | Result |
| --- | --- | --- |
| Private material | 50563821364 | Attempt 1 success |
| Rust release bundles | 50563882786 | Attempt 1 success, Linux and Darwin x64/arm64 |
| Rust parity | 50563821305 | Attempt 1 success, all six jobs |
| Rust | 50563879643 | Attempt 1 failure, Ubuntu x64. Ubuntu ARM and macOS passed. |
| CI | 50563821307 | Attempt 1 failure, Node 22 shard 5/6 and CI result. Other five shards, Node 24 and 26 passed. Export and publish skipped. |

CI job `156020179483`: 4184 passed, 23 skipped, 1 failed. Unchanged `test/daemon/serve-before-lookup.test.ts:243`, `leaves no scan mark when the start pass fails`: `the apply turn not met in 60000 ms`.

Rust attempt 1, Ubuntu x64 job `156020355185`: `squeal-cli` 262 passed, 2 failed. `status_at::live::join_pending_does_not_repeat` compared running vs known in the initial response (`tests/status_at/mod.rs:46`). `status_at::live::regressions::simultaneous_zero_wait_runs_serialize_admission` got exit 3 instead of 0 (`:206`). Unchanged paths, not attributed to this repair.

## R7-B12. Proven: a live writer can disappear from the installer's list

Row 032-347 requires detection and drain before publication. In both cases below `install.sh` printed `Installed native Squeal 0.1.812` and exited 0 with the daemon and runner host still alive. Each daemon held `daemon-lifetime.lock`. I checked the processes before teardown, then stopped the fixtures.

Use the isolated [R6 fixture](wave-11c-r6.md#r6-b12-proven-blocker-shell-switches-with-a-live-writer-launched-through-path) through the `cd` step. Use a fresh home per case. The unpacked binary is `$HOME/My App/bin/squeal-beta`, its directory first on PATH, cwd `$HOME/work tree`. Run the installer from a second terminal in that worktree with the same HOME, XDG paths and local `SQUEAL_RELEASE_SOURCE`.

1. **Relative foreground root.** `ln -s squeal-beta "$HOME/My App/bin/squeal"; squeal daemon .`. Wait for the runner host, then `sh "$installer" --native --version 0.1.812 --yes --pi`. No PID listed. Both store and code WALs remained nonempty. The changed regexp (`install.sh:853`) accepts bare `squeal` only with an absolute worktree. `rust/crates/squeal-cli/src/daemon/mod.rs:44-68` accepts and canonicalizes `.`. Resolve the foreground root from the writer's cwd, retaining raw argv for the identity check at `install.sh:875`. Do not loosen the absolute-common-dir contract for the serve flags.
2. **PATH symlink changes.** `ln -s squeal-beta "$HOME/My App/bin/squeal-link"; squeal-link --serve-live "$PWD/.git"`. After bind, register via `"$HOME/My App/bin/squeal-beta" start`. Run `sh "$installer" --native --version 0.1.812 --pi` on a terminal. After the daemon PID and `Continue? [y/N]` appear, run `(cd "$HOME/My App/bin" && cp squeal-beta next && ln -sfn next squeal-link)` elsewhere, then answer `y`. The real executable and lock have not changed. The new PATH check (`install.sh:889-901`) drops the PID before checking the lock (`:914-919`). `stop` checks only that every fresh entry was confirmed (`:964-966`). The now-empty scan skips the pre-signal check at `:980` and passes `:990`. Repointing **before** the first scan with `--yes` also succeeds, lists no PID and leaves both WALs nonempty.

| Surviving daemon / runner host | Node 26 | Node 22 |
| --- | --- | --- |
| `squeal daemon .` | 1969155 / 1969172 | 1970486 / 1970503 |
| Alias changed at prompt | 1976275 / 1976297 | 1976521 / 1976543 |
| Alias changed before scan | 1972170 / 1972192 | 1973490 / 1973525 |

Distinguish an unrelated process from a matching namespace, argv and open lifetime lock whose executable identity cannot be confirmed. Refuse publication on the latter without signalling it. Reconcile both directions before signalling or checkpointing: a listed but now missing writer must actually have exited. Keep the executable, inode and lock checks. `test/cli/install-sh-rust.test.ts:315-345` waits for a lock path and checks the direct child's exit with a stable alias and absolute root. Add a registered daemon plus runner host, `daemon .`, and alias replacement before and during confirmation. Assert either a verified drain or, for ambiguous identity, nonzero refusal without switching.

## What fits

- Exact R6: bare `squeal-beta --serve-live "$PWD/.git"`, then absolute `squeal-beta start` and `sh "$installer" --native --version 0.1.812 --yes --pi`. Listed the daemon, exited 0, neither process survived (26: 1968341/1968365, 22: 1969794/1969816). No nonempty WAL.
- Both Nodes also drained `./bin/squeal-beta`, stable `squeal-link` on absolute and relative PATHs, bare `squeal daemon` with absolute worktree, and HOME-less PATH alias to `current/bin/squeal` on `--uninstall`. The installer did not need the daemon's PATH. Different-HOME control not listed or stopped.
- Both Nodes ignored all three unrelated `node "$HOME/My App/squeal"` processes (`--serve-live`, `--serve-live-inherited`, `daemon`, no locks or socket). Both listed and drained real TS daemon/store pairs via `squeal.mjs`, `bin/squeal` and built `dist/cli/index.js` with no nonempty WAL.
- D3: only `install.sh` and `test/cli/install-sh-rust.test.ts` changed. No Rust, shims, v1 schema, key inputs, `KEY_FORMAT_VERSION = 21`, protocol, plugin, package or 47-entry inventory changes. Package and stable `SQUEAL_VERSION` remain `0.1.812`.

## Next wave

Do not land this SHA. Apply the step 6 repair budget. Preserve verification before drain, worktree before store, shell's 15 s per group and Rust's 60 s stop budget. Require independent re-review and CI on the repaired SHA.
