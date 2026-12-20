FAIL f8132a19b0eec4d5d684775bc741e5f7f9eb59ac

One proven blocker, R10-B12, with two paths to an unverified cutover. No other should-fix items or nits. Rows 032-346 and 032-347. Narrow review of `aea101ee84..f8132a19b0` against [R9](wave-11c-r9.md) and [the brief](../tasks/wave-11c.md). The exact R9 retargets now fail closed. The new shell discovery still stops a linked writer after naming only the inactive main worktree, or after accepting a broken link back to the clone.

## Verification

Linux x64. `export GIT_NO_REPLACE_OBJECTS=1`. Isolated HOME, XDG and TMPDIR for the fixtures. Parent's prebuilt debug `squeal --version`: `0.1.812`. No live install, local full suite or benchmark. Step 6c unverified: no job or inputs on the rows, no daemon or store code in this delta.

```text
git rev-parse HEAD HEAD^{tree}
f8132a19b0eec4d5d684775bc741e5f7f9eb59ac
4b9774e7629da4392e228a3c4287d669f61bb428
pnpm install --frozen-lockfile --store-dir=<pnpm store>   Done in 1.9s using pnpm v12.15.0
pnpm run build                         exit 0 (Node 26)
git diff --stat aea101ee84..HEAD       2 files changed, 290 insertions(+), 63 deletions(-)
git status --short                     empty before and after build, checks and probes
```

Both Node v26.13.0 and v22.19.0 first on PATH and in `SQUEAL_NODE`, other Node in `SQUEAL_PEER_NODE`:

```text
sh -n install.sh                       exit 0
git diff --check aea101ee84..HEAD      empty
git diff --name-only aea101ee84..HEAD  install.sh and test/cli/install-sh-rust.test.ts only
pnpm run lint                          5528 files, 3 warnings, 2 infos outside delta, exit 0
pnpm run typecheck                     exit 0
pnpm run check:private                 8153 added lines in 49 files, ok (empty local denylist skipped)
pnpm run check:version origin/main     0.1.812 -> 0.1.812, adapter 1.0.4 -> 1.0.4, ok
SQUEAL_BIN=<debug binary> squeal hold -- pnpm exec vitest run test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts test/cli/install-sh.test.ts test/cli/install-antigravity.test.ts
                                       Node 26: 92 passed, 1 failed (53.45 s); Node 22: 93 passed (58.51 s)
squeal status --wait 60000 install.sh test/cli/install-sh-rust.test.ts
                                       revision 12, 15 selected current, no known failures on each Node
```

Node 26 `test/cli/update-cutover.test.ts:183`: `squeal update: No such file or directory (os error 2)`. This case executes the unchanged Rust binary, not `install.sh`. `squeal retry test/cli/update-cutover.test.ts --reason environment` found no known failure in the worktree. With the same binary, `squeal hold -- pnpm exec vitest run test/cli/update-cutover.test.ts -t 'update stops both live Node writers launched via bin/squeal'` passed in isolation (1 passed, 5 skipped). Cause unverified. Worktree: one unrelated unknown of 2905 (`test/checkout/left-under.test.ts`).

`gh run view <id> --json databaseId,name,attempt,headBranch,headSha,status,conclusion,jobs` on `cand/032w11c-r10`, exact SHA above:

| Workflow | Run | Result |
| --- | --- | --- |
| Private material | 50571323623 | Attempt 1 success |
| Rust release bundles | 50571566087 | Attempt 1 success, all four targets |
| Rust parity | 50571323558 | Attempt 1 failure, native hook processes (floor-first). Other five jobs passed. |
| Rust | 50571563495 | Attempt 1 failure, Ubuntu x64 and ARM. macOS 26 passed. |
| CI | 50571323557 | Attempt 1 success, six Node 22 shards, Node 24, Node 26, CI result, export and publish |

Failures outside the delta, not the basis for this verdict. No rerun planned for this SHA:

- Rust parity job `156043702584`: `history::arrival::lost_live_vote`, `crates/squeal-daemon/tests/hook_process/fixture.rs:176`. Ready but no registered roots after 2 s. 94 passed, 1 failed, 3 filtered.
- Rust x64 job `156044479186`: `status_at::live::join_pending_does_not_repeat`, `crates/squeal-cli/tests/status_at/mod.rs:46`. Output comparison failed. 263 passed, 1 failed.
- Rust ARM job `156044479501`: `lifecycle::live_start_join_stop_and_remove`, `crates/squeal-cli/tests/lifecycle/mod.rs:58`. `stop` exited 1, `unsafe clone layout` on the socket. 263 passed, 1 failed.

## R10-B12. Proven: incomplete registration or Git evidence still authorizes a stop

Row 032-347 and the [cutover decision](../status.md#decisions-so-far) require listing active worktrees before stopping their daemons. Both branches below reproduce on both Nodes. Each uses a fresh [R6 fixture](wave-11c-r6.md#r6-b12-proven-blocker-shell-switches-with-a-live-writer-launched-through-path), `0.1.812` packaged with `scripts/package-rust-bundle.ts`, a committed `nodeTest` project, `node_modules/` in both worktrees, and `$HOME/My App/bin` first on PATH. Only `other` is registered. Before each mutation I checked the real tag-7 Stats reply against the daemon PID and the worktree ID of `other`, and waited for the runner host.

### A. Missing Stats substitutes main for the linked registration

`install.sh:904-910,939-942,1072-1097`. Rust rejects an unusable runtime directory (`rust/crates/squeal-daemon/src/scratch/live.rs:96-100`). The installer checks only absoluteness and length. It misses the real socket under `/tmp/squeal-<uid>` and returns `null`. The back-link check removes the broken checkout from `openRoots`. With no Stats, `probe` adds `dirname(common)` instead. Repeating the same incomplete census in `stop` does not fix it.

```sh
cd "$HOME"
ln -s squeal-beta 'My App/bin/squeal'
common="$HOME/work tree/.git"
git -C 'work tree' worktree add --detach -q "$HOME/other"
mkdir -p other/node_modules
XDG_RUNTIME_DIR="$HOME/not-there" squeal --serve-live "$common"  # terminal 1
# Terminal 2, same HOME, PATH and fixture, XDG_RUNTIME_DIR=$HOME/run:
cd "$HOME"
common="$HOME/work tree/.git"
(cd other && XDG_RUNTIME_DIR="$HOME/not-there" squeal start)
# Wait for the linked registration, then:
printf 'gitdir: %s\n' "$common" > other/.git
cd 'work tree'
sh "$installer" --native --version 0.1.812 --pi  # answer y, or add --yes
```

`strace -f -e trace=kill,connect` recorded zero connections to the daemon socket and successful `SIGTERM`. The only PID line named `$HOME/work tree`. Exit 0, daemon and runner host gone, `current` published. With an intact `other/.git` the same missing-runtime case listed both `other` and the inactive main. With a normal runtime, moving `run/squeal` to `old-socket` after registration and breaking `other/.git` also stopped the linked writer under main's name.

### B. Reachable Stats, but the checkout no longer resolves to the held clone

`install.sh:869-876,1080-1086`. Repeat with the normal runtime in both terminals. Replace the `printf` step with either mutation below, one per fresh fixture. The installer accepts a missing space after `gitdir:` and does not check the `commondir` redirect. The registration hash still identifies the path, not its current Git association.

```sh
printf 'gitdir:%s/worktrees/other\n' "$common" > other/.git
# OR
git init -q third
printf '%s\n' "$HOME/third/.git" > "$common/worktrees/other/commondir"
```

`git -C other rev-parse --path-format=absolute --git-common-dir` exited 128 (`invalid gitfile format`) in the first case and printed `$HOME/third/.git` in the second. Both had three installer connections to the correct socket, listed `other`, stopped both processes and published `current` with exit 0.

| Daemon / runner host stopped | Node 26 | Node 22 |
| --- | --- | --- |
| A, PTY | 2441866 / 2441889 | 2460098 / 2460121 |
| A, `--yes` | 2442009 / 2442032 | 2460211 / 2460234 |
| A, moved socket directory, `--yes` | 2442110 / 2442146 | 2460317 / 2460350 |
| B, invalid gitfile, `--yes` | 2441222 / 2441245 | 2459443 / 2459466 |
| B, different common directory, `--yes` | 2441334 / 2441357 | 2459555 / 2459578 |

**Repair:** Resolve the socket using the daemon's runtime eligibility and fallback rules. Fail closed if a live writer's registrations cannot be verified. Do not equate unavailable Stats with a verified empty inventory. Check the actual Git link syntax, reverse pointer and common directory against the held clone, as in `scratch/git.rs`. Extend `test/cli/install-sh-rust.test.ts` with both branches, verifying no signal, no publication and an accurate linked-only positive control.

## What fits

- Both Nodes: `squeal daemon ./tree` on `work tree`, retargeted to the unregistered sibling or to a separate `git init other` after `mv other moved`. All eight PTY and `--yes` attempts exited 1 (`cannot verify daemon root for PID`), without a signal or `current`. Daemon and runner host survived each refusal.
- Different valid daemon and installer runtimes: registering main and linked listed exactly `other`, `work tree` in order. Linked only listed exactly `other`. Both drained all PIDs, published and left no nonempty store WAL. With daemon `XDG_RUNTIME_DIR` unset and installer runtime set, three connections to `/tmp/squeal-<uid>/squeal-<clone>.sock` verified and drained linked only. A pointer to main's `.git` was refused with either valid or unset daemon runtime, both processes alive. Deleting the pointer altogether also refused with no installer signal or publication; the daemon remained but the runner host was no longer live at observation.
- Stale TS lock recovery: `node squeal.mjs daemon .` in `<common>/squeal` holding the old linked lock after the move and re-init gave `cannot resolve daemon root for PID`, exit 1. No signal or publication, process alive.
- `readFrame` accumulates split headers and bounded bodies, checks exact size and compact JSON. `nativeStats` pins the clone, incarnation and PID. `discover` and `stop` await probes. `stop` compares the registration map and claim. With the real daemon suspended, both Nodes surfaced `Stats timeout` through the async error handler. Adding `other` while the PTY prompt was open gave `daemon list changed; retry`. Both exited 1 without signals or publication, all writers alive.
- D3: no schema, encoding, key, runner-host protocol, plugin, version or Rust delta. Stable `SQUEAL_VERSION=0.1.812`. `git diff --name-only b387388dc9..HEAD -- rust/` was empty since R6.

## Next wave

Do not land this SHA. Apply the step 6 repair budget. Preserve verified bundle before drain, worktree before store, shell's 15 s per group and Rust's 60 s stop budget. Re-review both branches on the repaired SHA with its own CI.
