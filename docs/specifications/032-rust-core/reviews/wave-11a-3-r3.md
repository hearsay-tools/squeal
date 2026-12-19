# Wave 11a-3 R3: FAIL 5e1384a83f61d1350e037420f795d42364a3d3e4

**1 proven blocker (B6), 1 nonblocking note, 0 nits.** B2's live-claim guard and R2-S1 close. Both original macOS failures pass. B6 still holds a covered forced fast request behind slow work and executes the same fast file twice if another fast child has already joined. Bounded to [R2](wave-11a-3-r2.md) and its repair delta. No change to the other dispositions.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD origin/cand/032w11a-3-r3   both 5e1384a83f61d1350e037420f795d42364a3d3e4
git diff --shortstat 3c6760b949..HEAD         27 files changed, 1035 insertions(+), 180 deletions(-)
git diff --check 3c6760b949..HEAD             no output
pnpm install --frozen-lockfile                Done in 1.9s using pnpm v12.15.0
pnpm run lint                                 Checked 5526 files in 10s. No fixes applied. Found 3 warnings. Found 2 infos.
pnpm run typecheck                            tsrs --fast --noEmit, exit 0
pnpm run build                                tsrs --fast -p tsconfig.build.json and build:plugin (5 adapters), exit 0
git status --short                            empty before and after verification
```

Exact-SHA Actions evidence: `gh run list -R hearsay-tools/squeal -c $(git rev-parse HEAD) --json databaseId,headSha,name,status,conclusion,attempt`, `gh run view <id> --json headSha,status,conclusion,jobs,attempt`, `gh api repos/hearsay-tools/squeal/actions/jobs/<job>/logs`.

- **Private material 50504601602:** success, attempt 1.
- **Rust 50504601745:** failure, attempt 1. Ubuntu x64 job 155835233193 passed (CLI 202/202). ARM 155835233535: CLI 201 passed, 1 failed. `squeal-cli/tests/daemon/mod.rs:171`, `native_hooks_share_detached_clone`: session-start returned 0 but stderr said `hook unavailable`. macOS-26 155835233599: CLI 200 passed, 1 failed. `squeal-cli/tests/lifecycle/bounds.rs:24`, `holds_are_transactional_and_busy_never_launches`: `began.elapsed() < Duration::from_secs(20)` failed. Attribution to this delta **unverified**. Neither failure is counted as a review blocker. Recheck both before landing.
- **Rust parity 50504601652:** success, attempt 1, all six jobs. Job 155835233538: CLI `315 passed (315)`, engine `148 passed; 0 failed` twice.

**Unverified:** no affected verdict beyond Squeal's revision-0 dormant remote / no dependencies startup report. No live-store query or remote wake, local full suite, Cargo rebuild or boat run. Process 6c inputs: `squeal--v0.1.812` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`) vs the SHA above, `@hooks` (ref, wt-3, stress), `@contention` (wt-3, wt-6, stress, store-7g-wt3), `@scheduler` (ref, wt-3, load-50, size-l). No benchmark job or result verified.

Probes used the supplied exact-SHA debug binary (`--version` 0.1.812) and the committed TypeScript bundle, disposable Git repositories and private `HOME`, `TMPDIR` and `XDG_RUNTIME_DIR`. `nodeTest` app, `**/*.test.mjs`, coverage off, lookup-only baseline, `node_modules` present, `slow.include=["**/z.test.mjs"]`. Each test appended `1` to its own start marker outside the worktree and waited for its own release file. Rust paths below are relative to `rust/crates/`.

## Blocker

### B6, proven, 032-339: one fast child masks the full owner's outstanding forced coverage

004 D2 (`spec.md:49`): the joined fast request “ends with its own files and is not held by the slow lane”. This is the same covered `run --fast --force` as R2, still at revision 0 with the same keys and x running forced. The only extra step is a plain fast join before the forced join. Reproduced against TS on **both Node 22.19.0 and 26.13.0**.

1. Use `squeal-cli/tests/run/repairs.rs:283-317` with x fast and z slow. `start`, `run --all --force`. Once x starts, issue `run --fast` without a wait. Keep its printed ID.
2. While x is still gated, launch `run --fast --force --wait 6000`. Leave x gated another 650 ms. Read `checkpoints` and `checkpoint-lanes.<worktree>`. Release x only. Check both the caller and the rows 600 ms after z starts. Then release z and count `runs` by `checkpoint_id` and the start markers.

| Observation | Rust | TypeScript |
| --- | --- | --- |
| Fast IDs while x runs | 1 | 2 |
| While z runs, full still open | Only first fast ID completed. Forced caller still waiting. | Both fast IDs completed. Forced caller exited 0. |
| After z finishes | Forced caller exits 0 on a new checkpoint. Full owns 2 runs, late fast ID owns 1. x=`11`, z=`1`. | Full owns both runs. x=`1`, z=`1`. |

`squeal-daemon/src/registration/drive/checkpoint.rs:187-205` considers the full owner only if `!self.child.busy()`. The plain child cannot return a forced receipt either. `squeal-cli/src/run/live.rs:78-88` retries Busy. When the child clears, x is already credited, so `checkpoint.rs:228-237` correctly refuses to count that past result as a new forced run. The caller waits for z and dispatches x again. TS checks coverage against the owner, not the last join (`src/core/scheduler/checkpoint-requests.ts:72,93`).

**Fix:** let the full owner admit each covered fast request independently of existing children. Keep a durable ID, lane and remaining set per request, e.g. a collection of non-dispatching child slots. Capture results for all of them, including opening slots, and return only the owner's ID to the journal. Drain all open IDs on orderly stop. Extend `covered_fast` with the interleaving above. Require both fast IDs before releasing x, both complete before releasing z, no fast-owned run and only one x start in total. Do not relax the strict outstanding-run test.

## Should-fix note

**R3-S1, proven, nonblocking: the no-ask decision and the named wait's advice disagree.** In the B2 probe below, both versions settle with exit 3 and no `asked`. TS `selection.testFiles[0].reason` names A's running key and `next` says its result will be shared. Rust says the baseline queued nothing and emits `command: "squeal retry x.test.mjs"`. This changes the suggested action (011 C15, 032 D15), not just wording. `squeal-status/src/unknown.rs:52-56` uses `squeal-states/src/claims.rs:44-51`'s legacy heartbeat. `squeal-cli/src/status_wait/details.rs:43-50` offers retry for every keyed unknown. Pass the corroborated native claim into the named reason and next-step projection, suppress retry for a live claimant and assert the JSON and text in `status_wait/guard.rs`. This is a separate reporting note, not a failure of R2's transaction guard.

## What fits

- **B2 closed for the live flight.** `squeal-engine/src/assembly/run/claims.rs:12-73` parks the call by sequence. `squeal-daemon/src/registration/drive/claims.rs:15-58` commits the selected root/project/path/key before send. Inventory retains only matching live keys; `journal/batch.rs:135-182` clears the exact claims in the results transaction. `registration/mod.rs:210-212` clears residual claims after retirement. With linked B started before A, identical x keys, `run tests` in A, then B's `status --wait 1200 --json x.test.mjs` at marker +350 ms: one `running` row, no B marker, no `retries` or `retries-asked`, one completed run and both pending values NULL after release, on both Node versions. Removal of x in A, stopping A or a different key in B each allowed B's ask. A disposable runner-host wrapper exiting mid-run produced `crashed` and cleared A's claim. A wait in the gap before recovery could ask and both roots then ran. Once A’s recovery run started, B again made no ask. The guard covers an active flight, not future dispatches.
- **B6 single-child controls pass.** Without the extra plain request, `run --fast --force --wait 6000` printed the separate fast ID, exited 0 before z ended, and left both runs on the full owner. After x completed with z gated, `run --fast --wait 6000` returned 0 with `test_files=[]` before z ended. Both cases had one start per file on both Node versions. The two CI tests also check `last_completed` vs `last_completed_full`.
- **R2-S1 closed.** With x cached by `run tests --wait 6000`, gate x again, `run --all --force`, `stop`. The original checkpoint remained open with `owed.ids=[original]` and `remaining=strict=[x]`. Release x and `start`: one new completed run on the original ID, progress cleared. Another stop/start and `status --wait 3000 x.test.mjs` returned 0 without a fourth start. Stopping during z saved only z (`done=1,total=2`), x stayed at one start. Stopping with a joined child preserved both IDs and they finished together on restart, as 004 D2 allows. `checkpoint/owed.rs:101-134,137-189` consumes the exact saved value before dispatch and subtracts only durable owning runs.
- **Both macOS repairs verified.** `squeal-cli/src/lifecycle/legacy.rs:31-48` and `src/remote/sleep.rs:164-235` verify the endpoint before and after connect, before any write, then use nonblocking I/O and poll under the 2 s deadline with a 65536-byte reply bound. `tests/status_wait/remote.rs:46` changes only the cold SSH test budget to 15000 ms. `all_twelve_public_start_handoffs`, `a_cold_named_wait_wakes_before_discovery`, the real linked-root test, both covered-fast tests and both owed tests all logged `ok` on all three platforms.

## Inputs for the next review

Keep the revision, withdrawal and key fences, owner-only attribution, lookup vs strict distinction, and the 004 D2 restart exception. Preserve the lesser of 10 s and remaining wait for asks, 30 s and remaining deadline for socket calls. Recheck the mixed join and both original B6 controls on the replacement SHA, plus the failed CI jobs. No change to frozen schemas, key format, JS wire, Cargo.lock, TypeScript or plugin bundles in this delta.
