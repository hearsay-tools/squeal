# A stale result after a file appears in a directory a test copies (row 018-102)

Row 018-102, Wave 37, 2026-12-11. The human: "Reproduce it first". No `src/` change.

## Verdict

**Reproduced, and it is not about git tracking.** The failing runs ran on a remote machine whose tree never received `ci/args.sh`. The file was created while the daemon's dormant remote was connecting: after the connect listed the worktree's files, before the remote bound. Two defects together let the failing result stand as current:

1. **The add was never sent.** At the wake, the scheduler drops the invalidations a dormant remote owes (`forgetOwed`). Nothing else re-sends a file added between the connect's tree listing and the bind.
2. **The run's proof did not cover the file.** `ci/**` is a declared input (`squeal.config.json`), so the key holds the local `ci/args.sh`. The remote lane's proof covers only the runner's closure and the config files. A run on a tree without the file was "proven", and its failure was stored at a key that matches the worktree.

Staging and committing change no file's bytes, so the key stays the same and nothing re-runs. `squeal run tests` only queued, behind a tier in flight. Had it run, it would have failed the same way on the same tree.

## Evidence from the incident

Sources: the shared store's `runs` rows and run logs, the daemon log of the worktree, and the 018-94 worker's transcript. The worktree was `cez/01a00c80`, daemon worktree id `81dd71a23bfd…`.

Daemon log (times UTC; host, pool and address names left out):

```text
07:07:26 stack (linux/x64, Node v26.13.0, dormant): starts on first code edit or squeal run
07:07:50 stack: finding a free pool of <pool A>, <pool B>
07:08:56 <guest>: git history sent at 51b30220c3
07:09:12 <host>: tree of 30766 files, 0 sent (0.0 MiB, 0.0 MiB on the wire)
07:09:19 <host>: installed with pnpm install --frozen-lockfile
07:09:20 remote stack <pool A>, <pool B>: bound to <pool A>
07:09:58 <host>: invalidate of 2 paths (change ci/fallback.sh, change ci/lib.sh), 2 files written
07:10:18 <host>: invalidate of 2 paths (change test/ci-action/fallback.test.ts, change test/ci-action/wrapper.test.ts)
07:10:43 <host>: invalidate of 1 path (add test/ci-action/fallback-usage.test.ts)
07:10:46 <host>: invalidate of 1 path (change README.md)
07:11:11 <host>: invalidate of 1 path (change test/ci-action/fallback-usage.test.ts)
07:11:51 <host>: git history brought to 3bb94cfe4e
07:12:39 daemon stopped: no session registered for 3 s after its last one ended
```

The transcript shows `ci/args.sh` written at **07:09:09.4**. That is after the connect listed the tree (between 07:08:56 and 07:09:12) and before the bind (07:09:20). No invalidate line ever names `ci/args.sh`. Every later run of the `test/ci-action/` files ran on the remote, for example run `605f05bb` at revision 31:

```text
at ~/.squeal-remote/squeal/trees/repo-…/root/test/ci-action/fallback-usage.test.ts:122:54
+ "stderr": "/tmp/squeal-ci-action-checkout-QYq6TW/ci/bin/squeal: 7: .: cannot open
  /tmp/squeal-ci-action-checkout-QYq6TW/ci/bin/../../ci/args.sh: No such file
```

The test copies the remote tree's `ci/` with `cpSync` (`test/ci-action/checkout.ts`, `checkout()`). The copy has no `args.sh` because the remote tree has none. Each such run logged `run proven over N paths`.

The worker's view (transcript, 07:11:30 and 07:11:54, after `git add` and after the commit):

```text
squeal status --wait 90000 test/ci-action/fallback-usage.test.ts ci/args.sh
  … observed at revision 28, current
Named test files at revision 31: 32 known failures: 32 tests; 8 test files, each with a current result
```

Its direct runs passed (43/43) in the worktree, which has the file. The worker read the results as "runs see only git-tracked files". The remote tree does include untracked files (`tree.ts`, `treePaths`: `git ls-files --cached --others --exclude-standard`); the file was simply never sent.

The commit moved HEAD, and the daemon brought the remote's git history to it (07:11:51). That fetches objects; it writes no working-tree file. `squeal run tests <8 files> --wait 300000` answered at 07:12:03 that those files were queued behind a Vitest tier running since 07:11:49, and that "a running tier is not interrupted". The worker ended its turn, and the daemon stopped 36 s later with no session left.

## The mechanism, with files and lines

- `src/core/runner-host/remote/pool-router.ts:515`: under `whenFull: "wait"` (this host's `remote.json`), a stack is dormant for the whole walk, connect included. Runner work in that time is owed, not sent.
- `src/core/runner-host/remote/connect.ts:452` (`prepareTree`): the connect lists the worktree's files once (`treeEntries`) and sends what the remote lacks. A file added after this line is not in that listing.
- `src/core/scheduler/runner-wake-open.ts:383` with `src/core/scheduler/runner-work.ts:279` (`forgetOwed`): at the wake, with the baseline owed, the owed invalidations are dropped. The comment says "a wake's start lists, walks and keys every file afresh". For a remote lane that start reads the remote's tree, which predates the add. The paths are queued as edits, so the test files run again, but no runner hears `add ci/args.sh`. The lane queues an invalidation it hears while connecting and sends it (`lane.ts` `invalidateThere`; the control in the test confirms this), but it never got one.
- `src/core/runner-host/remote/lane.ts:1165` with `lane-proof.ts:38` (`runInputsOf`): a run's proof is the planner's closure plus the environment's config files. Policy-declared inputs are added to keys by the core (`src/core/scheduler/keying.ts:351`, `createDeclaredInputs`) and never reach the lane. A declared input missing or different on the remote is not compared before or after the run. A closure path is compared: the lane finds "tree differs at <path>; sending again" and repairs it (first control in the test).

Why the result was current: the key of each `test/ci-action/*.test.ts` file holds the local hash of `ci/args.sh` (declared input `ci/**`, keyed from the local cache, which saw the add). The proof covered other paths only, so the failing run was stored at the worktree's current key. `git add` and `git commit` change no file's bytes. The key stays the same, and the failure stays current until `ci/args.sh` changes.

What Squeal records as these tests' inputs for `ci/`: the declared-input glob's files from the local cache, here every file under `ci/`, `args.sh` included. No observed read and no directory listing: the read happens in a `sh` child of the test, and the shell `.` source is not observed.

## The reproduction

`test/runner-host/remote/stale-untracked-copy.test.ts`, 2 controls and 2 `it.fails`:

| Case | What it shows | Today |
|---|---|---|
| lane, closure names the file | a file written during the connect's install (a fake `npm`) is missing on the remote after the connect; the pre-run check sends it | passes |
| lane, closure does not name it (`it.fails`) | the run is proven over a tree without it | fails at the last line: the remote has no `ci/args.sh` |
| scheduler, add after the bind | the runner hears `add ci/args.sh` | passes |
| scheduler, add during the walk | a dormant remote under "wait" whose walk is held; the add is owed until the bind | before row 018-105: failed at the last line, `expected [] to include 'add ci/args.sh'`, and the test file still ran; since 018-105: passes (see below) |

Each `it.fails` was also run without `.fails`. Each failed only on its final assertion; every earlier assertion held (lines 103 and 214 at commit `bd7281ae99`).

Commands and results (2026-12-11):

```text
timeout 600 pnpm exec vitest run test/runner-host/remote/stale-untracked-copy.test.ts --maxWorkers=2
  Node v26.13.0:  Tests  2 passed | 2 expected fail (4)
  Node v22.19.0:  Tests  2 passed | 2 expected fail (4)
```

The brief's other shape, a local scratch project with an untracked add, then a stage and a commit, does not reproduce. Locally, an add under a declared-input glob re-keys and runs. `test/scheduler/declared-inputs.test.ts` already pins it: "A new file under the glob joins math's closure only". A stage or commit changes no bytes and needs no run. The incident needs a remote tree.

## Fixes and their size

Row 018-102 applied neither. The human chose "Both, A first" (2026-12-11): fix 1 is row 018-105 (done, below), fix 2 is row 018-106. The two fixes are independent:

1. **Send the owed paths at the wake** (closes the scheduler `it.fails`). In `#catchUp` (`runner-wake-open.ts:377`), hand `forgetOwed`'s paths to the runner as one `invalidate` before `runBaseline`, or keep them owed for the gate's first open `invalidate`. A local runner re-reads them, which costs little. A remote lane sends them. About 10 lines plus the test's `.fails` removed. Risk: the baseline's listing and the invalidate's `relist` must not run twice; `test/scheduler/dormant-*.test.ts` covers the dormant start. Alternative in the connect: list the tree again after the install and send the difference. That leaves a smaller window open (an add after the second listing and before the bind), so the scheduler fix is preferred.
2. **Prove declared inputs on a remote run** (closes the lane `it.fails`). The lane takes the key's declared inputs (or the whole closure the key was built from) into `runInputs`, so a missing or different declared input is sent before the run (`tree differs …; sending again`) or leaves the run unproven. This is the general guard: it also covers a declared input lost any other way. It needs a new lane option fed from `keying.ts`'s `DeclaredInputs.for(testFile)`, about 30 to 60 lines across `lane.ts`, `daemon-lane.ts` and the assembly. Spec 021 D11 (the run proof) should say declared inputs are proven.

Either fix alone would have prevented this incident; fix 2 also stops a wrong result from being stored as current. Fix 2 changes the remote proof, so per `docs/process.md` step 6c it needs the remote benchmark cell group.

## Row 018-105: fix 1 done (2026-12-11)

`RunnerWork.forgetOwed` (`src/core/scheduler/runner-work.ts`) now returns the owed paths (`paths`, queued as edits as before) and the same paths as invalidations (`invalidations`). Those are the merged owed changes as `add`, `change` or `delete`, then the touched paths that no change names, as `touch`. `RunnerWakeOpen.#catchUp` (`src/core/scheduler/runner-wake-open.ts`) sends them to the runner as one `invalidate` (`#sendOwed`), under a runner-part bound and `tryRunner`, before `runBaseline`. A failure is noted, as a refinement's is, and the baseline goes on.

Why this option, and not keeping the paths owed for the gate's first open `invalidate`:

- **Timing.** The gate hands owed paths to the next refinement's `invalidate`, which comes after the baseline. The baseline's own runs go to the remote first, on a tree without the file: the incident again.
- **No second listing.** A gate-owed path also marks the runner stale, so that later `invalidate` reports every project recreated and the scheduler lists again after the baseline already did. `#sendOwed` ignores the answer of its `invalidate`. The baseline that follows lists and keys every open runner anyway (and `gate.keyed` clears the gate's debt), so a recreate or relist the runner reports is covered by that one listing.
- **Cost.** A runner here re-reads at most the owed paths. The test asserts the one `invalidate` is exactly `["change src/core.ts", "add ci/args.sh"]` and comes before the first run.

The scheduler case in `test/runner-host/remote/stale-untracked-copy.test.ts` is now a passing test. Without the fix it fails with `expected undefined to deeply equal [ 'change src/core.ts', …(1) ]` (checked by reverting the two source files). The lane case stays `it.fails` for row 018-106.

Checks, 2026-12-11, `timeout 600 pnpm exec vitest run <paths> --maxWorkers=2`, with the new test file, `test/scheduler/dormant-*.test.ts`, `test/scheduler/runner-wake*.test.ts`, `test/scheduler/lease-wait*.test.ts`, `test/runner-host/remote/lane*.test.ts` and `test/runner-host/remote/daemon-lane*.test.ts`:

```text
Node v26.13.0:  Test Files  59 passed (59)   Tests  524 passed | 1 expected fail (525)
Node v22.19.0:  Test Files  59 passed (59)   Tests  524 passed | 1 expected fail (525)
```

`test/scheduler/runner-wake-fixture.ts` returns the new shape from its fake `forgetOwed`. Its event order (`forgetOwed`, `baseline`, …) is unchanged, because a fake that owes nothing sends no `invalidate`.

## Open points

- The test copies `ci/` at runtime, and `ci/**` is declared. Without the declaration, a file a test only reads through a child shell is in no key at all, locally or remotely. That is the general limit of `inputs`; this repository declares the folder.
- I did not check whether `squeal status` should mark a remote run whose tree lacks a declared input. Fix 2 makes that unnecessary.
