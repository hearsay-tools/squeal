# Wave 11a-3 R4: PASS 2e64c13b5638e0821ec0d40950311586b25e251d

**0 blockers, 0 new should-fix items, 0 nits.** [R3](wave-11a-3-r3.md) B6 closes for 032-339. A plain fast join no longer holds the covered forced fast caller behind slow work. Both finish on the owner's single fast run. No change to R3's other dispositions for 032-57, 032-338, 032-339 or 032-340.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD origin/cand/032w11a-3-r4   both 2e64c13b5638e0821ec0d40950311586b25e251d
git diff --shortstat 5e1384a83f61..HEAD -- rust  3 files changed, 111 insertions(+), 15 deletions(-)
git diff --check 5e1384a83f61..HEAD             no output
pnpm install --frozen-lockfile                Done in 212ms using pnpm v12.15.0
RAYON_NUM_THREADS=3 pnpm run lint             Checked 5521 files in 7s. No fixes applied. Found 3 warnings. Found 2 infos.
GOMAXPROCS=3 pnpm run typecheck               tsrs --fast --noEmit, exit 0
GOMAXPROCS=3 pnpm run build                   tsrs + build:plugin (5 adapters), exit 0
git status --short                            empty before and after checks
```

Base `5e1384a83f61d1350e037420f795d42364a3d3e4`. The only other file in the range is the R3 review. Rust crate paths below are relative to `rust/crates/`.

### Exact-SHA Actions

`gh run list -R hearsay-tools/squeal -c $(git rev-parse HEAD) --json databaseId,headSha,headBranch,name,status,conclusion,attempt`, `gh run view <id> --json headSha,status,conclusion,jobs,attempt` and `gh api repos/hearsay-tools/squeal/actions/jobs/<job>/logs`:

- **Private material 50506084016:** success, attempt 1.
- **Rust 50506084032:** success, attempt 2, all three platforms. macOS job 155842574315 passed CLI 202/202 and the prelude test. ARM job 155842574558 passed CLI 203/203 on attempt 2, including the cached-fast control. Attempt 1 ARM job 155839843577: 202 passed, 1 failed. `covered_fast_cached_finishes_before_slow` failed at `start` (`squeal-cli/tests/run/repo.rs:62`, `unsafe clone layout: .../store.sqlite-journal`), before asking for any checkpoint. Not evidence of a child regression. macOS job 155839843550 passed CLI 202/202 then failed in the private hook `with_call` (`squeal-daemon/tests/service/prelude.rs:214`, `Unavailable`). Ubuntu x64 job 155839843234 passed (CLI 203/203). All three logged `ok` for the new mixed test, the single forced child, both `run::owed` tests, the linked native claim, all twelve handoffs, the cold named wait and both tests red in R3 CI.
- **Rust parity 50506083995:** success, attempt 2, all six jobs. Job 155843771995 logged `ok` for `stalled_initial_and_obsolete_update_keep_observation_order`. Attempt 1 passed five jobs, including CLI 315/315 and engine 148/148 twice (155839843713). Dev-first clone daemon job 155839843761 failed at `squeal-daemon/tests/registration/commit/ordering.rs:50` (`fixture barrier timed out`).

**Unverified:** no affected verdict for Rust. `squeal checks` listed zero test files at startup (remote dormant). No live-store query, remote wake, local full suite, Cargo rebuild or benchmark. Process 6c: `squeal--v0.1.812` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`) vs the candidate above, `@hooks`, `@contention`, `@scheduler`. No job or result verified.

## B6: live comparison

I used the supplied `rust/target/debug/squeal` from the coordinator's clean Rust tree at the candidate SHA. TS controls: the committed `plugins/claude-code/dist/cli/squeal.mjs` and the compiled package entry `dist/cli/index.js` (`package.json`, not `dist/cli.js`). All reported `0.1.812`. The bare build lacked the node:test recorder and reporter and crashed before x started. I staged a copy with the bundle's unchanged `dist/node-test` assets at `dist/runners/node-test/runtime` and repeated the comparison. Each cell used a fresh Git repo, private home, temp and runtime directories, `squeal-cli/tests/run/mod.rs` CONFIG and the two `repairs.rs` gates. The tests recorded their Node versions and appended one marker per start outside the repo.

`start`; `run --all --force`; after x started, `run --fast` without a wait, then `run --fast --force --wait 6000`. At +650 ms I checked both IDs against `checkpoints` and `checkpoint-lanes.<worktree>` before releasing x. I checked the rows again 600 ms after z started, collected the waiter before releasing z, then counted runs by `checkpoint_id` and read both markers.

| Node | CLI | Open fast IDs during x | Fast completed with full open, z gated | Forced exit before z release | Final owner / child runs | x / z starts |
| --- | --- | ---: | ---: | ---: | --- | --- |
| 26.13.0 | Rust | 2 | 2 | 0 | 2 / 0 | 1 / 1 |
| 26.13.0 | TS bundle and compiled, each | 2 | 2 | 0 | 2 / 0 | 1 / 1 |
| 22.19.0 | Rust | 2 | 2 | 0 | 2 / 0 | 1 / 1 |
| 22.19.0 | TS bundle and compiled, each | 2 | 2 | 0 | 2 / 0 | 1 / 1 |

## Delta and controls

- **Admission and bounds.** `squeal-daemon/src/registration/drive/checkpoint.rs:191-264` keeps the full owner available across unlike children. Same-mode eligible receipts still coalesce. The sole push requires a covering full owner and fewer than `MAX_CHILDREN = 64` live child slots, counting opening and closing slots. At capacity, no new slot: reuse an eligible receipt or return Busy. Verified by inspection, not a 65-client load test. The bound is on live child slots, not historical lane metadata or saved IDs.
- **Completion and expiry.** `checkpoint.rs:143-154,267-281` and `checkpoint/slot.rs` recheck every running child, capture matching results even while opening, tick children without dispatch and retain only busy slots. Only the owner dispatches and returns an ID to the journal. `squeal-cli/tests/run/repairs.rs:380-460` now pins the mixed join and both start counts. The independent probe additionally checked attribution. On both Nodes a forced waiter timing out at 850 ms exited 3 without cancelling either child. Both then completed before z finished. Changing x while both were open abandoned all three old IDs.
- **Forced versus plain.** On both Nodes a lone forced child completed before z, as did a plain child with `test_files=[]` after x. A forced request against a plain owner, or after the forced owner had credited x, got no false receipt: exit 3 at 850 ms and no new ID. Matching keys, outstanding queued/running work and strict coverage still matter. Only x held a Rust `running` claim during the mixed join. Both `test_file_keys.pending` values were NULL after completion or orderly stop.
- **Orderly stop.** `checkpoint/owed.rs:137-194` drains every child, waits for closing writes and appends still-open IDs to the owner's debt. No owner means abandon the remaining children. On both Nodes stopping during x saved `[full,plain,forced]`, `done=0,total=2`, `remaining=strict=[x,z]`. Restart completed all three with two owner runs and cleared progress (004 D2 restart exception). Pre-caching x did not discharge forced debt: cache fill, interrupted start, resumed start, no fourth start after another stop/start. Stopping during z after the two fast completions saved only the full ID and z (`done=1,total=2`), strict for a forced owner. A separate plain-owner control saved just z with `strict=[]`. No x rerun.

## Inputs for the next wave

No B6 repair remains. Keep owner-only dispatch and attribution, per-lane completion before handoff, the revision and key fences, and strict debt based on durable owner runs. No frozen surface changed, no D15 waiver needed. R3-S1 remains a separate reporting note, not reopened here.
