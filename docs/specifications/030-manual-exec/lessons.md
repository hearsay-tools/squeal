# 030 Manual command execution: end-to-end proof and live dogfooding lessons

Row 030-07, 2026-12-07, 16:44 to 17:04 UTC. Inputs: `spec.md` (D1 to D7, Testing 2 and 3), `status.md`, `tasks/wave-4.md`. Every run used the Claude Code plugin's bundle built from this row's branch (`test/e2e/spec-026-build.ts`, the bundle `plugins/claude-code/dist` ships) as CLI and daemon. The remote was a real non-root loopback `sshd` (`test/e2e/remote-sshd.ts`) behind the `ssh` provider (`target: "127.0.0.1"`): the daemon's shared `ControlMaster` connection prepared the tree and the command's own `ssh` ran it. Each fixture had throwaway `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_RUNTIME_DIR` and HOME directories, so its host pool, `pools.json` and store were its own. Host: 16 vCPUs, 62 GiB RAM, load average 2.2 to 5.3 from other worktrees during the runs.

## Verdict

Zero blockers remain. The dogfood found one product bug, B1, fixed in this row (`src/core/runner-host/remote/tree-owner.ts`): after any remote `squeal exec`, the next remote Vitest run of the same worktree failed. The six end-to-end cases of `test/e2e/spec-030-exec.test.ts` pass on Node 26.13.0 and on the Node 22.19.0 floor. Four non-blocking follow-ups are listed at the end.

## B1: a same-worktree sweep emptied the live Vitest host's coverage directory

**Seen:** the first e2e case ran `squeal exec` on the remote, then edited `src/math.ts`. `squeal status --wait 120000 src/math.ts` answered:

```text
Unknown (1):
  1 no result: vitest: ENOENT: no such file or directory, open '<remote tree>/tmp/coverage/coverage-kYxW1q/skip.json': test/math.test.ts; `squeal retry test/math.test.ts` runs it once
```

**Cause:** `exec-end`'s sweep (`sweepDirty`) and a crashed exec's sweep at the next attach (`handOverInTurn` on `dirty`) reused the worktree hand-over's `removeLeftovers`, which empties `tmp/coverage/`. At a hand-over the previous owner's hosts are gone. At a same-worktree sweep they still run: Vitest's remote coverage provider makes its `coverage-<random>/` directory under `tmp/coverage/` once per host, and the next run reads it.

**Fix:** `removeLeftovers` takes whose tree it stays. A hand-over to another worktree empties `tmp/coverage/` as before; a same-worktree sweep removes everything else in `tmp/` (the exec's pid file) and leaves `tmp/coverage/` as it is. `test/runner-host/remote/tree-dirty.test.ts` now expects the coverage directory kept by both same-worktree sweeps, and pins that a hand-over still empties it. The e2e case fails without the fix and passes with it.

## End-to-end cases (`test/e2e/spec-030-exec.test.ts`)

| Case | What it proves |
| --- | --- |
| Remote exec | The remote install's bin directory is first on `PATH` (a program only there runs); stdout and stderr stream; exit `0` and `7` pass through; the store's results, runs and revision are unchanged; no `pool.mark.exec.*` mark and no host permit while it runs; `owner.json` is `dirty` while it runs; after it, the untracked file is gone, `dirty` is cleared, `installed.json` is byte- and mtime-identical, `files.json` does not name the file; the next edit gets a current result with no `unsynced` note |
| Crash recovery | `squeal ps --json` lists it `placement: "remote"`, `remoteMachineId: "127.0.0.1"`, `cpuPct` and `privateBytes` null, and flags neither the wrapper nor `ssh`. SIGKILL to the wrapper alone: the hold is still in the store 12 s (two heartbeats) later, `holderGone` is false, `ssh` lives. SIGKILL to `ssh`: the daemon prunes the hold and frees the busy lane (`its hold ended; its tree is left dirty for the next attach`), `dirty` and the residue stay. The next edit runs clean; the next `squeal exec` attaches, sweeps the residue, clears `dirty`, keeps `installed.json`, and `files.json` does not name the residue |
| `squeal start` | Prints `Kept the hold for ... it runs on remote machine 127.0.0.1; validation resumes when it exits`; the entry stays and `status --json` still lists the hold `placement: "remote"`. A second `squeal exec` meanwhile exits `125` within 15 s naming `squeal hold`, runs nothing here or there, and leaves the first command's file and `dirty` in place; the first then exits `0` and is swept |
| Dead daemon | `whenLost: "not-run"`: exit `125`, the exact refusal line naming `squeal hold -- true`, 0 `ssh` calls, no hold, no mark. `whenLost: "local"`: runs in the worktree with 1 host permit of 4 (one lock held, by the wrapper; one mark), says `not on the remote: no Squeal daemon serves this worktree`, exits `3` as its command, 0 `ssh` calls; afterwards no hold, mark or held permit |
| 8-way burst | `capacity.hostSlots: 4`, daemon serving; 4 `squeal exec` and 4 `squeal hold` of a 500 ms Node script started at once: at most 2 started before the first ended (the 4 permits alone would admit 4), the peak stayed at 2, waiters printed `waiting for a host permit: N of 4 cores marked busy`, all 8 exited `0`, and no permit lock is held and no `pool.mark.exec.*` mark is left |
| Local `ps` | A local `squeal hold` is listed `placement: "local"` with its worktree, command pid, a `permitIndex` and a positive `remainingMs`; no flag on its processes or on this pool's files |

Runs, `pnpm exec vitest run test/e2e/spec-030-exec.test.ts`:

| Node | Result | Duration |
| --- | --- | --- |
| 26.13.0 | 6 passed | 53.4 s |
| 22.19.0 | 6 passed | 54.2 s |

## Dogfood 1: an 8x parallel `-t` flake loop through remote `squeal exec`

A remote-configured fixture (the case 1 world) with `test/flaky.test.ts`, one test that fails when `Math.random() >= 0.8`. After the daemon settled (`run --all --wait`, 5.4 s from daemon start), one command:

```sh
squeal exec -- sh -c '( for n in $(seq 1 3); do node <vitest.mjs> run -t "sometimes fails" test/flaky.test.ts; done ) & ... (8 workers) ... & wait'
```

The loopback remote tree has no `node_modules` of its own, so the loop called the repository's Vitest by path. Only one `squeal exec` owns a remote tree at a time (review 0.1.777 B2), so 8 parallel loops are one command with 8 background jobs, not 8 commands.

| Measure | Value |
| --- | --- |
| Wall time, 24 Vitest runs | 3.4 s |
| Peak Vitest runs at once | 8 |
| Failed runs (the flake) | 4 of 24 |
| `pool.mark.exec.*` marks, held host permits here (sampled every 250 ms) | 0 and 0 |
| Host CPU busy over the run | 58% (the loopback remote is this host) |
| Exit code | 0 |
| Next edit's verdict after the exec | 0.4 s, `no known failures; 1 test file, each with a current result`, all 7 test files current, 0 `unsynced` notes |

During the run, `squeal status` said `On hold: ... for <command> ...; edits are recorded and not run. squeal start keeps a live remote hold until it exits.`; `status --json` listed the hold `placement: "remote"`, `remoteMachineId: "127.0.0.1"`; `squeal ps --json` listed it remote with `cpuPct` null; `squeal start` printed the `Kept the hold` line. The command ended before the next read, so this run shows no entry kept after `start`; the e2e `squeal start` case shows that with a command that waits. The daemon logged one `squeal exec <token>: on remote machine 127.0.0.1` and no refusal.

## Dogfood 2: an 8x local burst

A local fixture with the same flaky test and a serving daemon, default `capacity.hostSlots` (15 on 16 CPUs, so each unmeasured command marks 7 cores). Eight `squeal exec -- sh -c '<3 runs of the -t loop>'` started at once. Two runs:

| Measure | Run 1 | Run 2 |
| --- | --- | --- |
| Wall time, 24 Vitest runs | 9.4 s | 9.3 s |
| Peak Vitest runs at once, peak held permits | 3, 3 | 3, 3 |
| Commands that waited, each saying so once | 5 (`waiting for a host permit: 21 of 15 cores marked busy; ...`) | 5 |
| Host CPU busy over the run | 22% | 13% |
| Failed runs (the flake) | 1 of 24 | 6 of 24 |
| Exit codes | eight `0` | eight `0` |
| Afterwards: marks, held permits, holds | 0, 0, 0 | 0, 0, 0 |
| Next edit's verdict | 0.4 s, no known failures | 0.4 s, no known failures |

During the burst `squeal status` showed one `On hold:` line per held command, each ending `squeal start ends the hold.` (local holds).

## Follow-ups (none blocks)

1. **The gate admits 3 of 8 at the default slots, then keeps that rate.** The gate admits while the fresh marks' cores are below `hostSlots` (`exec-permit.ts`): 0, 7, 14 < 15, so the third starts and 21 cores are marked. A command shorter than the mark's first CPU sample keeps its initial 7 cores all its life, so a burst of 1.5 s commands never gets past 3 at once and waiters poll every 2 s: 9.3 s locally for work the remote did in 3.4 s. Spec D5.3 holds (8 cannot all pass at once); whether short commands should be measured sooner is a tuning question for a later row.
2. **Status names every command hold `squeal hold`.** A remote `squeal exec` shows as `On hold: \`squeal hold\` since ...`. The hold entry does not record which verb started it. Wording only.
3. **A `squeal ps` snapshot can show a just-finished local command as a separate row.** In burst run 1, a snapshot taken at 1.5 s listed 3 rows with a permit index and `cpuPct: null` beside 5 waiting rows; those 3 commands ended at about 1.6 s, inside the snapshot's sampling window. Run 2, with the pids recorded, showed no such row. Cause not confirmed: consistent with `ps` reading the store, its process samples and the marks at slightly different moments. The rows are gone at the next snapshot.
4. **On a loopback remote, the remote's CPU is this host's.** The 58% host CPU of dogfood 1 is the remote's work; what this proves is 0 local permits and 0 marks, not a flat host. A command that wraps the test harness (`squeal hold -- pnpm exec vitest ...`, as this row ran its dogfood) is listed by `ps` with the CPU of everything below it, the loopback `sshd`'s sessions included (827% in dogfood 1).

The bundles under `plugins/*/dist` were not rebuilt in this row (outside its ownership); B1's fix reaches them at the coordinator's build, and until then the bundle-drift checks fail on this branch, as expected.
