# Beta.5 R6: an edit during a busy Vitest backlog tier, 2026-12-21

Row 032-354 (`tasks/beta-5-r6.md`). Base `5d10915ba7`. Measured with the same Boat sandbox for every build: base (`d58e7d8fe3df`), discovery only (`13b41b657166`, commit `7c6965df82` alone), and the final policy cut (`772959df0ba7`, through `72a3ea5140`). The binary prefixes are the first 12 hex digits of each release binary's SHA-256. `GIT_NO_REPLACE_OBJECTS=1` throughout. No benchmark: a throwaway driver, not committed.

## Verdict

The delay is real, and it has two causes. Fixing only the first does not help:

1. **Discovery.** While a local Vitest backlog tier runs, the engine defers listing an edit until the tier ends. Only a paired Vitest Batch tier listed beside its run.
2. **No yield.** 011 C4 step 5 cuts a backlog tier once an edit's re-key queues work in its lane. In Rust that rule sits in `Scheduler::step`, which the engine never calls while a flight exists. So `Step::Cancel` cannot happen during a tier, and the edit waits for the whole tier.

With isolated listing alone, a second Vitest instance lists the edit within 85–159 ms. The failure still arrives after the tier, 16.0–17.0 s after the edit, against 16.1–16.8 s on base. With the policy cut too, it arrives in 4.9–6.4 s. Whole-tree CPU is unchanged within noise. Peak PSS rises by 21–68 MiB, run for run, for one extra Vitest instance while the tier ends. TS 0.1.812 delivered the same failure in 1.4 s (`beta-5-r6-load.md`). The remaining gap is probably the cut's grace and the old tier's teardown before the edit's tier starts (inferred, not timed).

## Four separate things

| Step | Before | After | Evidence |
|---|---|---|---|
| Discovery of the edit | Waits for the tier to end | A second instance lists it beside the tier, edits only, never timer traffic | `busy.rs`, second instance at +60–159 ms |
| Yield allowed by policy | Unreachable while a flight runs | `Scheduler::backlog_cancellation` applies `preempt`'s backlog rule to that one tier | `squeal-scheduler/tests/backlog_cancellation.rs` |
| Running the test | After the whole tier | The edit's tier runs next, on the listing instance | `busy_yield.rs` |
| Hook delivery | After the whole tier | See "Hook delivery" | driver `hook` scenario |

Listing is not completion. The tier keeps its own session (H0) through its ack. Its key cannot satisfy the edit's new key or pay the edit's news. Only its own report, with its environment proven on H0, settles a file.

## Results

One leaf break, `src/m24.ts`, 4 s after a broad `CORE_VERSION` edit. Latency runs from the leaf write until `status --wait test/m24.test.ts` returns FAIL. The window runs from the broad edit until the broad wait ends. CPU is the process tree's utime, stime, cutime and cstime, so it is conserved across reaped children. PSS and RSS are sums over the daemon and all descendants, sampled every 100 ms.

### Busy (three runs each)

| Build | Leaf FAIL (s) | Second instance after edit (ms) | Broad wait (s) | Tree CPU (s) | Peak RSS (MiB) | Peak PSS (MiB) | Peak instances |
|---|---|---|---|---|---|---|---|
| Base | 16.8, 16.5, 16.1 | none | 48.4, 47.6, 46.7 | 316, 313, 306 | 1018, 1028, 1038 | 605, 615, 624 | 1 |
| Discovery only | 17.0, 16.1, 16.0 | 159, 119, 85 | 49.7, 47.8, 46.6 | 320, 308, 304 | 1118, 1131, 1122 | 679, 691, 683 | 2 |
| Policy cut | 5.3, 4.9, 6.4 | 74, 60, 132 | 67.5, 65.3, 66.0 | 322, 309, 315 | 1112, 1097, 1084 | 673, 658, 645 | 2 |

Daemon CPU without children, recorded from the second run on: base 3.1 s, discovery only 3.5 and 3.4 s, policy cut 4.1 and 4.5 s. Per second of window that is 0.066 cores on base, 0.073 and 0.074 with discovery only, and 0.062 and 0.068 with the cut: about the same rate, over a longer window. No run left a process behind after `squeal stop`.

### What the new path costs

Medians, policy cut against base:

- **Leaf failure:** 5.3 s instead of 16.5 s, 11.2 s sooner.
- **Broad wait:** 66.0 s instead of 47.6 s, 18.4 s later. The cut starts 011 C4's 20 s backlog quiet, and the unfinished files run again after it. Spec 011 makes the same trade.
- **Whole-tree CPU:** 315 s against 313 s, +2 s. Base runs spread by 10 s.
- **Peak PSS:** 658 against 615 MiB, +43 MiB. Peak RSS: 1097 against 1028 MiB, +69 MiB.
- **Instances:** 2 instead of 1 while the tier ends. The tier's own instance exits after its ack. One stays.

### Repeated edits (one run each)

Break, fix, break, fix, each waiting for its own result.

| Build | Leaf results (s) | Broad wait (s) | Tree CPU (s) | Peak PSS (MiB) | Instances started |
|---|---|---|---|---|---|
| Base | 16.1, 18.6, 9.1, 1.4 | 49.3 | 308 | 550 | 1 |
| Discovery only | 17.4, 19.2, 1.9, 9.2 | 51.3 | 323 | 739 | 4 |
| Policy cut | 5.2, 2.0, 1.4, 1.4 | 71.5 | 319 | 664 | 2 |

Discovery only starts a new listing instance for each backlog tier that an edit detaches: four in one run. The policy cut detaches once. After the cut the backlog lane is quiet, so later edits list normally.

### Quiet control (one run each)

No backlog tier. Break and fix of the same leaf.

| Build | Break, fix (s) | 30 s idle CPU (s) | Peak PSS (MiB) | Instances |
|---|---|---|---|---|
| Base | 1.48, 1.48 | 0.41 | 314 | 1 |
| Discovery only | 1.47, 1.44 | 0.44 | 312 | 1 |
| Policy cut | 1.69, 1.45 | 0.48 | 314 | 1 |

There is no second instance and no change outside a busy backlog tier. The 1.69 s is a single run.

### Hook delivery

A Claude Code session, played through `squeal hook claude-code`. It sends PreToolUse, writes the leaf break, then sends PostToolBatch. After that, a Read PostToolBatch every 250 ms until a hook's context names `m24` and FAIL. Latency runs from the write to that hook. Two runs each.

| Build | Hook FAIL (s) | Hook calls until then | Second instance (ms) | Tree CPU (s) | Peak PSS (MiB) | Peak instances |
|---|---|---|---|---|---|---|
| Base | 17.7, 18.1 | 62, 63 | none | 318, 324 | 636, 618 | 1 |
| Discovery only | 17.8, 18.4 | 47, 47 | 93, 84 | 320, 336 | 752, 729 | 2 |
| Policy cut | 6.9, 7.3 | 19, 21 | 113, 133 | 341, 333 | 668, 670 | 2 |

Delivery follows the test run. Against the busy medians, from different runs, the hook carries the failure about 1.4 s (base) and 1.8 s (policy cut) after `status --wait` returned it: the 250 ms polling and the hook calls themselves. The first PostToolBatch after the edit answered in 35–60 ms in every build and did not carry the failure. No hook waited on the tier. Fewer hook calls with discovery only means each call took longer while two instances ran; the policy cut needed 19–21 calls.

## A cut that cannot be sent records nothing

Review asked whether a finished tier still proving its environment could record a cut. It could:

- After its run answers, a flight stays active while it drains, rechecks and proves its environment. A detached tier always proves it.
- `preempt` returns nothing only once every file of the tier has ended. The owned session records `FileEnded` only while its call is live. So a frame drained after the reply leaves a file un-ended, and so does an unlisted path.
- `backlog_cancellation` would then record the cut and the 20 s quiet. But `Flight::request` sends nothing without a call.

`Flight::cuttable` (a request not yet sent, or a live call not yet cut) is now checked before the scheduler is asked. A request not yet sent keeps its old path: it is barred. `busy_proving.rs` drops H0's `fileEnded` for the slow file and holds H0's environment answer. It releases the hold during the proof, and checks two things: the tier ends Completed, and a forced backlog re-run starts within 10 s rather than after a 20 s quiet. Without the guard it fails: the re-run is still queued after 12 s, held by the quiet the cut recorded. With the guard it passes.

The busy cut is sent with its call live, so the guard does not change the measured path.

## Code

- `7c6965df82`: an edit during a local Vitest backlog tier lists on a second instance.
  - The tier keeps its session and proves its own environment (`Flight::detached`, `needs_proof`).
  - The owned drain records `FileEnded` for its own run id only.
  - Routed and remote hosts are excluded, and a restart's empty host list is read with `get`.
- `458761cc94`: controls.
  - Edit and Turn tiers still defer discovery.
  - A reload during a detached tier cuts it through its own session. Nothing is accepted, and its instance exits.
- `61d05c39a5`: `Scheduler::backlog_cancellation`, `preempt`'s rule for one running backlog tier.
  - It shares `record_cancel` with `cancellations`.
  - A hold, a due deadline, a cut already recorded, or a non-backlog tier returns nothing.
  - It never starts a tier.
- `72a3ea5140`: the cut is a signal only, named `backlog` or `supersession`, as TS `yields.ts` aborts with its decision. No stop, no protocol change. The all-affected Stop path is unchanged.
- `286ba9fa12`: `Flight::cuttable` decides a backlog cut only while it can be sent (above).

## Checks

On the same Boat sandbox, for the committed tree:

- `cargo fmt --check`: clean.
- Workspace Clippy with `-D warnings`: clean. Clippy run on `-p squeal-daemon` alone reports two dead-code errors in `registration/handle.rs`, the same on base.
- `squeal-wire`: 20 passed.
- `squeal-scheduler`: all suites passed.
- Engine `--include-ignored discovery cancel::vitest`: 35 passed, including the seven busy tests, before rustfmt wrapped one assertion. On the formatted, committed tree: fmt clean, workspace Clippy clean, and the ten `busy` engine tests passed.

Red runs:
- The cut test fails on discovery only.
- Removing `|| self.detached` from `needs_proof` fails the environment test.
- Without the guard, `busy_proving.rs` fails.

The full engine assembly suite ran on the first commit only: 201 of 213. Ten needed `SQUEAL_PEER_NODE` and passed with Node 22.19. Two `cancel::pytest_*` tests need uv's Python 3.13, which the sandbox lacks. Local `squeal status` gave no verdict: this worktree has no installed dependencies.

## Behaviour found that predates this row

- A config reload under an admission hold does not cut a held backlog tier. Base does the same.
- After a cut, the leaf's Edit tier also takes a cut file of unknown duration (011 C4 tier sharing).
- Without the guard, the owned drain drops a `FileEnded` that arrives after the reply. The guard makes this harmless for cuts. The scheduler still records it as not ended until the report.

## Gaps

- `squeal-daemon/tests/service/boundary/post_edit.rs` is unchanged: its fixture runs node:test, not Vitest. Hook delivery is measured only by the driver.
- The `get(f.part)` window during a restart is not reached by any test. Indexing fails no test, so it is defensive.
- Receipt and terminal in both arrival orders, and slots charged until ack, rest on the existing wire and scheduler tests (`squeal-wire` session tests, `cancel::vitest`). No new test covers them for this path.

## Method

- **Sandbox:** Boat `large` `bx_u338wxf7`, 8 vCPU, BogoMIPS 7099.99, 16 GB.
- **Software:** Node 26.13.0, with Node 22.19.0 as `SQUEAL_PEER_NODE` for tests. `bench/gen-project.mjs` with 500 files and `--cases 30`, Vitest 5.0.3. The plugin's `squeal.mjs` was the runner host.
- **Isolation:** each run had its own project copy, HOME, runtime, cache and TMPDIR.
- **Steps:** `squeal start`, `run --all --wait`, then a 10 s idle window (30 s for quiet). Then the broad edit and its `status --wait 300000`. 4 s later the leaf cycle.
- **Order:** builds interleaved within each round (base, discovery only, policy cut), so slow drift touches all three alike.
- **Load:** nothing else ran on the sandbox during the matrix. Rust tests ran on it before and after, not during.

The sandbox was deleted after use. No sandbox of another owner was touched.
