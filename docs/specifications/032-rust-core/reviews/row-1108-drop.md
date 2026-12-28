PASS 4b1b009db792bf8a94df002650453c0d0eec46f4

Zero blocking findings, zero should-fix, six notes, no nits. The review covers base `ab4014d2b0c8040a73aaf1cbbc88bcd3ff1413b3` through head `4b1b009db792bf8a94df002650453c0d0eec46f4`: saved test results are dropped once in a repository that has used a remote test machine, or has one set up.

Two reviewers. GPT-6.1 Sol began on `918cf02b96` and found the one fault, a broken pool file that wrote the mark as "no remote" for good; `4b1b009db7` repairs it. Claude Opus 5.6 finished on the repaired head. Every number below was read or recounted from raw logs by the second reviewer, unless a line says otherwise.

## What was not tested

- A full disk and a store that stays busy during the first start. Read in the code only: an error in `before_ready` ends the daemon's start, and the mark is not written.
- A changed `HOME` or `XDG_CONFIG_HOME` between two starts, and a start through a systemd scope. Read in the code only: the launcher passes its own pool path to the detached daemon (`launch/spawn.rs`).
- macOS, containers, Jest and `node:test` end to end. The probes use Vitest 5.0.3 and pytest.
- The cost on a large store in a release build, and the cost per hook.
- The full suite, the benchmark (`docs/process.md` step 6c) and the parity shards on this head. They belong to the coordinator and are pending or unread here. Squeal's affected results were not requested, because the brief forbids Squeal commands against the host's store.

## Verification

All runs used GitHub `ubuntu-24.04` machines and `GIT_NO_REPLACE_OBJECTS=1`. The probe is `drop_probe/two.py` on branch `cez/60735288-rev-drop-2`.

| Check | Result |
| --- | --- |
| `git rev-parse HEAD` | the assigned head |
| `pnpm install --frozen-lockfile`, `lint`, `typecheck`, `build` on the exact head (run 52361780076) | all exit 0; lint printed 7 warnings and 2 infos; the tree stayed clean |
| 8 upgrade unit tests on the exact head (run 52360182525) | 8 passed |

Real programs: beta.245 from its release archive; stable from `git archive squeal--v0.1.812`; the head with only the version stamp 0.2.0-beta.246 on top, a debug build. The stamp is needed because a daemon and a program of different versions refuse each other.

## A. Upgrade

A round counts only when beta.245 gave a **proven wrong pass in both worktrees**: status said `pass` for the current files, plain Vitest said `fail`. The file was added after the Tree request and before the first Run request. The linked worktree took the shared pass over. Each store also held right passes and two right failures (Vitest and pytest).

`squeal status` of the new program was polled about every 50 ms, in both worktrees in turn, from before the launch to the end.

| Way to start | Rounds counted | Status reads | Wrong pass shown | Old rows left | Known failure told again | Files unfinished |
| --- | --- | --- | --- | --- | --- | --- |
| `squeal start` | 10 of 10 | 3,576 | 0 | 0 | 0 | 0 |
| both worktrees at once | 10 of 10 | 3,844 | 0 | 0 | 0 | 0 |
| hook, old daemon killed as in a reboot | 10 of 10 | 3,610 | 0 | 0 | 0 | 0 |
| `kill -9` during the start | 10 of 10 | 3,583 | 0 | 0 | 0 | 0 |
| beta.245 still running: start refused, `stop`, `start` | 10 of 10 | 3,628 | 0 | 0 | 0 | 0 |
| **real update**: beta.245 installed and running, an edit, `squeal update` to a packed beta.246 | 10 of 10 | 3,633 | 0 | 0 | 0 | 0 |

Runs 52367538470 (`start`, both, update) and 52368808884 (hook, kill, refused start).

- At the end both worktrees equalled plain Vitest and pytest for all five files. A third, new worktree showed `fail` for the wrong test, never the old pass.
- Before the first start, `status --at HEAD` said `no result` and `export` refused.
- Taking the last edit back did not bring the old pass back (20 of 20: update and refused start).
- `kill -9`, both kill series together (20 rounds, 47 kills): 31 kills hit before the mark and every old run was still there; 16 hit after it and no old run was left. No state in between.
- After an explicit `squeal stop`, a hook does not start the daemon. The files then stay `pending`, never `pass` (10 rounds of an earlier series).

**The probe can see the fault.** The same head with `pending_upgrade` always false was caught in 2 of 2 rounds: `status` and `status --at` gave the old wrong pass and `export` wrote it out.

## B. Scope

Run 52362443284, on the repaired head, 10 rounds each.

| Repository | Rows and keys | Tests run again |
| --- | --- | --- |
| never had a remote machine | unchanged, 10 of 10 | none |
| remote machine set up after the first start | unchanged, 10 of 10 | none |
| set up, never used | dropped once, 10 fresh rows, 10 of 10 | yes |
| used earlier, removed since | dropped once, 10 fresh rows, 10 of 10 | yes |
| pool file broken at the first start, repaired later | dropped once, 10 fresh rows, 10 of 10 | yes |

On `918cf02b96` the last case kept all old rows in 10 of 10 rounds. That is the fault the repair closes.

## C. Back and forth

| Sequence | Rounds | Result |
| --- | --- | --- |
| head, beta.245, head | 5 of 5 (run 52365024308) | no wrong pass, no second drop, every start worked |
| head, stable 0.1.812, head | 9 of 9 (5 in run 52367538470, 4 in 52369721465) | the same; stable read the store and ran its own tests |

After stable, the head shows some files as `stale` until the next edit or run, because the remote runner sleeps. beta.245, stable, beta.245 does exactly the same (2 of 2), so the change does not cause it. `squeal run --all` then gave the right values in all 4 rounds that tried it. In that control the old wrong pass was still shown, as expected without the change.

## Mutations

| Mutation | Unit tests | Is the code right there? |
| --- | --- | --- |
| scope always false | 6 red | yes |
| known states deleted, so an old failure is new | 3 red | yes |
| `pending_upgrade` always false | green: gap | yes, the real-program control above goes red |
| mark written outside the transaction | green: gap | yes: `apply` writes the mark and drops the rows in one writer job, and 47 kills found no state in between |

Run 52358919620, on the stamped `918cf02b96`.

## Notes, none blocking

1. **Two missing tests** (proven). Nothing in the repository goes red for the two green mutations. One test that opens a store without the mark through `status`, `status --at` and `export`, and one that fails the writer job after the mark, would hold both.
2. **A wrong pass made after the mark stays** (by reading). Going back to beta.245 and hitting its fault again saves a new wrong pass, and the next update does not drop it. One normal update cannot do this: a clone has one daemon, and versions refuse each other.
3. **Status before the first start is slower on a large store** (proven, debug build, first reviewer's probe at `918cf02b96`). With 46,000 results and no remote machine, `status` took 2.07 s, five times; the first start took 0.79 s. It ends with the first start. A release build was not measured.
4. **A machine removed from the pool file before the update can leave no trace** (accepted by the coordinator): no failing run, no `remote-machine:*` record and every file run again locally. Old rows then stay.
5. **A pool file with any broken pool counts as "remote set up"** for every repository that starts with it (the coordinator's decision). Cost: one extra run of the tests.
6. **`squeal import` of an old export can bring an old result back** (accepted). The only caller of the import is that command; nothing imports by itself.

## The repair, 918cf02b96..4b1b009db7

Three files. The settings loader now records which entries it rejected at the place that rejects them; `configured_remote` reads that. Ordinary loading takes the same path and keeps its messages. A missing file still means "no remote", and a broken entry for another repository does not drop this one (both held by the new test).

## Numbers of the first reviewer that do not count

Its upgrade rounds (runs 52359727455 and 52360866424) never had a proven wrong pass in the linked worktree, and its second seed gave none at all. Reason: with a Vitest and a pytest remote runner, beta.245 sends the tree again several times before the first run, so it picks the edit up. The new probe seeds with Vitest alone and adds pytest after it.

Early series of the second reviewer on the same branch are left out of the tables above where the probe itself was wrong: one session id for two worktrees, and one shared current folder for polls and main thread. None of them showed a wrong pass from the new program. The few passes in the `A-stagger` series came from beta.245, which the probe had switched the polls to.

## For the next step

The candidate still needs its full CI, macOS and parity on the exact commit. Nothing in this review asks for a code change.
