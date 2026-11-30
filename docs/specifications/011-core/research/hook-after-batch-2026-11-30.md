# Did the hook after each batch of tool calls get slower between 0.1.683 and 0.1.689?

Researcher task 5b0c7e53, 2026-11-30, for the `ref` cell of `bench/results/2026-11-30-0.1.683-vs-0.1.689-default-AMD-EPYC` ("Hook after each batch of tool calls (median)" 59 ms against 72 ms, +22%, outside the spread). Source read at `5739511248` (0.1.683) and `0643830d53` (0.1.689). One paired run on boat.dev, cell `ref` only, four versions, three runs each: `bench/results/2026-11-30-0.1.683-vs-0.1.685-vs-0.1.687-vs-0.1.689-default-AMD-EPYC` (committed with this file). No test was run on this host.

**Answer: not shown.** The hook's own code did not change. Its bundle is byte-identical apart from the version string and one field in a daemon-side store write. The first pair puts 0.1.689 about 13 ms slower in every run. The four-version run does not confirm it. There, 0.1.689's three runs read 69, 64 and 49 ms against 45, 53 and 54 ms for 0.1.683. Its two slow runs fall in the stretch where plain Vitest, with no Squeal code at all, was also slowest on that machine. Its third run is faster than two of the three 0.1.683 runs. No single landing stands out: the four-version means climb 51, 53, 58, 61 ms, and no step is outside the spread. What remains is a lean, not a finding. Across six rounds, 0.1.689 was slower than 0.1.683 in five, by +11 to +24 ms, and faster by 5 ms in one. In the same rounds the daemon's CPU per edit was also higher.

**Recommendation: no revert.** At most one board row, and it should be a measurement rather than a fix (see "What I would do").

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Is the 72 ms in every 0.1.689 run of the first pair, and does it follow run order? | In every run: 68, 71, 75 ms against 57, 60, 59 ms. Run order does not explain it inside that pair: 0.1.683's runs 2 and 3 came after two 0.1.689 runs and stayed at 60 and 59 ms. 0.1.689 alone climbs (68, 71, 75). | verified by experiment (existing results) |
| 2 | Does the after-batch hook's path add a store read, file read or process start? | No. `plugins/claude-code/dist/post-tool-batch.mjs` differs only by the version string and an optional `notRun` field in `recordUnknownRuns`, a daemon-side store write that only builds the row object. The same holds for `pre-tool-use.mjs`. The daemon changes on the edit path of a cell with no remote runner and no container only move values around, with no I/O. | read in source code |
| 3 | Is the slowdown real, and which landing did it? | Not shown. In the four-version run the version order follows the run order in two of the three rounds, and the slowest 0.1.689 runs fall in the machine's slow stretch. No version step is outside the spread. | verified by experiment; attribution inferred |

## Findings

**1. In the first pair, the slowdown appears in every 0.1.689 run and hits most calls.** `verified by experiment` (`2026-11-30-0.1.683-vs-0.1.689-default-AMD-EPYC`, `cells/ref@*/session-wt0.jsonl`, 27 after-batch calls per run). The run order was 683, 689, 689, 683, 683, 689. For calls that told the agent nothing, the median was 46 to 49 ms for 0.1.683 against 61 to 64 ms for 0.1.689. Calls that told the agent something were also slower. So the whole distribution moved, not a few outliers. The hook before each tool call moved too (43, 49, 44 against 52, 49, 56 ms). The same metric in cell `wt-3` did not move (55, 63, 58 against 54, 57, 60 ms in worktree 0). Plain Vitest gives no hint that the machine was slower during the 0.1.689 runs (32.6, 33.3, 32.7 s against 31.2, 32.6, 35.9 s).

**2. The hook process does the same work in both versions.** `read in source code`. The bundle diff over `5739511248..0643830d53`:

- `plugins/claude-code/dist/post-tool-batch.mjs`: `recordUnknownRuns` copies `notRun` into the row when it is set (bundle lines 1325 to 1335, from `src/core/store/repos/unknown-runs.ts:37-46`). `squealVersion()` returns "0.1.689". Nothing else changed; the file is 113 bytes larger.
- The hook (`src/harness/claude-code/hooks/post-tool-batch.ts`) calls `deliver` in `src/harness/shared/deliver.ts`, which did not change. The status modules the hook bundles, such as `remote-status.ts`, compile to the same code. The `src/core/status` changes in range (`snapshot.ts`, `unknown-files.ts`, `standing-facts.ts`, `next-step.ts`) reach only the CLI bundle.
- The hook talks to the daemon only for its write lease and `ping` (bundle lines 16554 to 16653). It asks for `sync` only when the git HEAD moved (`syncOnHeadMove`, line 503), and the bench session does not commit.

The daemon side changed, and the hook waits on the daemon and shares four vCPUs with it. Here is what changed there:

- `src/core/daemon/commit-start.ts:92-99`: the same check through the shared `notHeld` (`src/core/commit-side/needs.ts:33-43`). It runs only in a commit daemon.
- `src/core/daemon/composite-flights.ts:104`, `container-guard.ts:143`, `report-merge.ts:97`: these run when a run did not start or crashed, or when reports are merged.
- `src/core/scheduler/{failures,files,ledger,outage-recovery,record-tier}.ts`: the reason for a blocked or unknown file is now a value (rows 026-72 to 026-74). On a run that started, this adds one `notRun: null` field per run.
- `src/core/daemon/daemon.ts:1101`: one more dynamic import, only when a remote runner is configured.

None of these adds a store read, file read or process start on the edit path of cell `ref`.

**3. The four-version run does not separate the versions from the machine.** `verified by experiment` (`2026-11-30-0.1.683-vs-0.1.685-vs-0.1.687-vs-0.1.689-default-AMD-EPYC`, one sandbox, steal 0.0 to 0.1%).

| Run (time order) | Version | Hook after batch, median | No-message calls, median | Plain Vitest (no Squeal) | Daemon CPU per edit |
|---|---|---:|---:|---:|---:|
| 1 | 0.1.683 | 45 ms | 42 ms | 29.0 s | 0.72 s |
| 2 | 0.1.685 | 49 | 43 | 28.3 | 0.79 |
| 3 | 0.1.687 | 56 | 50 | 30.5 | 0.94 |
| 4 | 0.1.689 | 69 | 56 | **35.8** | 1.17 |
| 5 | 0.1.689 | 64 | 53 | **33.2** | 1.00 |
| 6 | 0.1.687 | 64 | 55 | 28.4 | 0.96 |
| 7 | 0.1.685 | 52 | 48 | 30.9 | 0.85 |
| 8 | 0.1.683 | 53 | 48 | 30.4 | 0.85 |
| 9 | 0.1.683 | 54 | 49 | 29.0 | 0.87 |
| 10 | 0.1.685 | 58 | 51 | 32.7 | 0.86 |
| 11 | 0.1.687 | 55 | 49 | 31.0 | 0.83 |
| 12 | 0.1.689 | **49** | **44** | 30.2 | 0.79 |

- The means by version are 51, 53, 58 and 61 ms. The scorecard marks 0.1.683 → 0.1.685 and → 0.1.689 as noise. It does not mark 0.1.683 → 0.1.687 (+16%), because one 0.1.687 run (run 6, 64 ms) is high next to the slow stretch.
- Plain Vitest runs at each cell's start without any Squeal code. It took 35.8 and 33.2 s in runs 4 and 5, slower than any other run (28.3 to 32.7 s). Those are exactly 0.1.689's two slow runs.
- Across the 12 runs, the after-batch median correlates with plain Vitest time at r = 0.66, and the before-tool median at r = 0.64. A straight-line fit on plain Vitest leaves version residuals of −2.4 ms (0.1.683), −2.3 (0.1.685), +4.4 (0.1.687) and +0.3 (0.1.689). `inferred` (computed from these runs). Plain Vitest is measured before the sessions, not during them, so it is a weak proxy for the machine's speed.
- In round 3, the steadiest round (plain Vitest 29.0 to 32.7 s), the versions read 54, 58, 55 and 49 ms. 0.1.689 is the fastest.

**4. The two experiments disagree, and their combined lean is small.** `inferred`.

| | Round 1 | Round 2 | Round 3 |
|---|---:|---:|---:|
| First pair: 0.1.689 minus 0.1.683 | +11 | +11 | +16 |
| Four-version run: 0.1.689 minus 0.1.683 | +24 | +11 | −5 |

- 0.1.689 was slower in five rounds of six. In the four-version run its largest gaps sit in the machine's slow stretch. In the first pair, no machine change is visible.
- The daemon's CPU per edit goes the same way: 0.87 to 0.92 s against 0.94 to 1.13 s in the first pair, and 0.72 to 0.87 against 0.79 to 1.17 in the four-version run. The metric includes the daemon's Vitest runs, so a slower machine inflates it too.
- What decides it: whether the 0.1.689 daemon does more CPU work per edit than 0.1.683 on the same edits, measured without the hook timings.

## What I would do

- **No revert.** No commit on the hook's path adds work. A revert would target a landing that this evidence does not name.
- **Board row, optional, the coordinator's call:** one measurement and no fix. Profile the daemon (`--cpu-prof`) on one scripted `ref` session for 0.1.683 and 0.1.689 on one sandbox, and compare main-thread CPU per edit. Add the bisection to 0.1.685 or 0.1.687 only if that differs. It is cheaper than another paired benchmark and answers finding 4 directly. Alternatively, fold this file into proposed row 026-78 as further evidence of drift in one version's hook times inside one sandbox: here 0.1.689's runs read 69, 64, 49 ms.
- **Nothing for the scorecard now.** One possible change for whoever owns `bench/`: record a machine-speed probe during the sessions, not only before them, so that a hook change outside the spread can be checked against the machine.

## Open questions

- Does the 0.1.689 daemon spend more CPU per edit than 0.1.683 on the same edits? Not determined: this needs a profile or more runs, beyond this task's budget of one benchmark.
- Why `wt-3` shows no gap in the first pair while `ref` does. Not determined. Each worktree in `wt-3` ran the same 27 after-batch calls, so the sample size is not the reason.

## Sources

- `bench/README.md`: cells, metrics, "Subsets first", the comparison's noise rule.
- `bench/results/2026-11-30-0.1.683-vs-0.1.689-default-AMD-EPYC/`: `scores.json`, `meta.json` (run order), `run.log`, `cells/*/cell.json` (`phases.plainVitest`), `cells/*/session-wt*.jsonl`.
- `bench/results/2026-11-30-0.1.683-vs-0.1.685-vs-0.1.687-vs-0.1.689-default-AMD-EPYC/`: the step 3 run, made with `bench/boat-run.sh --ref 5739511248 --ref ee543a52ca --ref 871b15b001 --ref 0643830d53 --cells ref` (sandbox `bx_h7kaw7mu`, 2026-11-30 22:29 to 23:41 UTC). `bench/results/TREND.md` was left unchanged as the brief asked.
- `git diff 5739511248..0643830d53` on `plugins/claude-code/dist/{post-tool-batch,pre-tool-use}.mjs`, `src/core/daemon/`, `src/core/scheduler/`, `src/core/commit-side/needs.ts`, `src/core/store/repos/unknown-runs.ts`, `src/core/status/`.
- `docs/board/proposed/026-78.md`: the climb within one version's runs that it describes.
