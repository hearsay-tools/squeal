# Wave 32: the gate says when it reads no stored result (row 020-76)

Coordinator 0b48821d, 2026-12-01. Evidence: `research/gate-run-place.md` (in this repository coverage is off, so `squeal code --base` reads no stored result and keeps none, and prints nothing about it). The human, 2026-12-01 (task 8e9f68fe): "Q10 Now: Yes, message and measure": one line when stored results are not read; it names the reason and says the files run on this machine. Spec 020 D21. One worker, `--backend antigravity --model gemini-4-neon --effort high`. Starts from `cand/0.1.709` (row 020-75 changes the same two files).

Use /worker. Shape: slice.

Rules: read `CLAUDE.md` and the files it lists, then spec 020 D11.7, D17.3 and D21. Never a full suite, never `squeal run --all`. Read affected results with `squeal status --wait 60000 <changed-path>...`. Every direct run: `timeout 900 pnpm exec vitest run <paths> --maxWorkers=4`. No `pnpm run build`. `pnpm run lint` and `pnpm run typecheck` before the commit. Do not edit `docs/board*`, `spec.md`, `status.md` or this file.

Outcome: when `squeal code --base` does not read the stores because the worktree's policy has coverage or complexity off, and at least one selected test file is to run, stderr gets one line before the selection's lines:

```
squeal code: stored results were not read (coverage is off in squeal.config.json), so all 160 selected test files run on this machine
```

With `complexity.enabled` false and coverage on, the reason reads `complexity is off in squeal.config.json`; with both off, `coverage is off in squeal.config.json`. One file: `so the 1 selected test file runs on this machine`. Nothing else changes: no JSON field, no exit code, no key, no kept result, and no line for the files-only run behind `squeal proof`.

Seam. `storedFiles` (`src/core/code/gate/with-stores.ts`) returns `null` for two reasons: outside a repository, and the worktree's policy with coverage off (`coverageOn`, `src/core/code/coverage/runtime.ts`: `coverage.enabled && complexity.enabled`). `collectWithStores` then builds no `sources`. First edit: make the second reason a value the base run's collector receives (a `storesOff?: "coverage" | "complexity"` member of the collector's options, set by `collectWithStores` from the same `readPolicy(root)` that `storedFiles` already makes; no second read of the policy), and in `collectEvidence` (`src/core/code/gate/collect.ts`), right after `storedOf(...)` and before `orderRuns`, tell one `note` when it is set and the count of files to run (each pick's `run` not in `known`) is above zero. The files-only entry (`gateFilesAt`, `session-files.ts`, `session-run.ts`) does not set it.

Owns: `src/core/code/gate/with-stores.ts`, `collect.ts` (the member and the note only), `session-run.ts` or `session-base.ts` only if the value must pass through them; new `test/cli/code-gate-stores-off.test.ts`. Leave alone: everything else under `src/`, every existing test (report before editing one; a test whose fixture has coverage off and compares stderr exactly gains the line: list each such file with the line it gains, and change nothing else in it).

State reads, each its own moment with its pin:

| Read | Before | After | Pin |
|---|---|---|---|
| the worktree policy in `storedFiles` (`readPolicy(root)`) | once, when the stores would open | the same read gives the reason; no second read | the ordered log of a run with coverage off has the same policy reads as on the base |
| the line's place | no line | after the adapters' notes and a container entry's line (D20.3), before the selection's lines and the estimate; never after a run started | `runMoments`: its index in the log between the adapters' open and the first `squeal code: node:test:` or `Vitest:` selection line |
| the count | not computed | from the selection already made: no closure read, no store read, no clock read added | the log's adapter calls equal a run without the line (coverage on, empty stores) up to the stored lookup |
| `io.env`, `io.cwd`, `io.now`, `io.hostLoad`, `io.chunkFiles`, `process.env` | as `research/gate-session.md` lists | none added, none moved | `ioReads: true`: the `io.*` entries equal those of the same run on the base |

Done when (`test/cli/code-gate-stores-off.test.ts`, through `runMoments` of `test/cli/code-gate-moments-kit.ts`):

- coverage off: the line, once, at its place, with the count and "coverage is off"; exit code and JSON equal a run on the base but for nothing (compare the parsed report with the line's absence in mind: stdout holds no trace of it);
- complexity off, coverage on: "complexity is off";
- coverage on (default policy): no line, first and second run;
- coverage off and no file to run (a change no test loads): no line;
- coverage off with a container entry beside a host entry: the count is the host files only;
- the files-only run (`runGateFiles`, `store: true`, coverage off): no line in its notes;
- `timeout 900 pnpm exec vitest run test/cli/code-gate-stores-off.test.ts test/cli/code-gate-moments.test.ts test/cli/code-gate-files-moments.test.ts test/cli/code-gate-container.test.ts test/code/gate/session-events.test.ts --maxWorkers=4` passes, and `squeal status --wait 60000 <each changed path>` names no failure or what it leaves unknown is run directly in batches of at most 8 files.

Commit as `feat(020-76): the gate says when coverage off keeps it from reading stored results`. Report decisions this brief did not settle before building on them.
