# Card 10, wave 1: the runner-kind table and one process pool

Coordinator eca68fd1 (lane B), 2026-11-30. Design: `specifications/011-core/research/runner-kinds.md`. Rows in `docs/board/active/011-core.md`, heading "Card 10". Two rows, disjoint files, run in parallel. Workers: `--backend antigravity --model gemini-4-neon --effort high` (board, Standing models, override of 2026-11-30).

Rules for both (this repository is new to you):
- Read `CLAUDE.md`, `docs/styleguide.md`, the design file and your row first. Then use /worker.
- Tests first: write the new test, see it fail where it should, then change code.
- Never run the full suite. Run single test files with a timeout: `timeout 600 pnpm exec vitest run <paths>`. Before you finish, read `squeal status --wait 60000 <every changed path>` and report what it says, including pending or unknown checks.
- Run `pnpm run lint` and `pnpm run typecheck`. Do not run `pnpm run build`, and do not commit anything under `plugins/`.
- No behaviour change: no text, exit code, JSON shape, key or lane name changes. If a step seems to need one, stop and report it.
- Commit on your branch with `row 011-NNN` in the subject. Final message: what changed, the done-when evidence (commands and output), and any decision the design did not settle.

## 011-448: the runner-kind table (slice)

Outcome: one data table says what each runner kind is; the builders, host, proxy, runner gate, remote and daemon kind lists ask it; a test pins what three readers answer for a Jest project today.

- First edit: create `src/core/types/runner-kinds.ts` exactly as the design's "The module" (type-only imports, no call at module level; `KINDS` a literal). Then `test/runners/kinds.test.ts` (design, "Tests", first bullet).
- Then `test/status/jest-readers.test.ts`: pin today's answers for a policy with one Vitest project and one Jest project: `runnerOf` in `src/core/scheduler/slow.ts` gives `"vitest"` for the Jest project; `groupView(policy).of(jestFile)` is a user group `{ runner: "vitest", tests: ["**/*.test.ts"] }`; `wholeFileReasons` in `src/cli/status-wait-focus.ts` has no entry for the Jest file. Comment: "today's answer; row 011-450 flips it". Do not change those three readers in this row.
- Then ask the table in: `src/core/runner-host/runners.ts` (switch to an exhaustive `Record<RunnerKind, ...>`, lazy imports kept per entry), `runner-host/proxy.ts` `hostTraits`, `runner-host/protocol.ts:23`, `runner-host/remote/settings.ts:35`, `scheduler/runner-gate.ts:28-45`, `runner-host/remote/dormant.ts:53-60`, `runner-host/remote/daemon-lane.ts:368-373`, `daemon/runner.ts:307-315`, `container/runner.ts:55`, `container-guard.ts:49`, `daemon/daemon.ts:506` and `:2082-2084` only.
- Owns those files and the two new tests. Leave alone: `src/runners/**` (row 011-240's), `daemon/*-runners.ts`, `scheduler/slow.ts`, `status/standing.ts`, `cli/status-wait-focus.ts`, `daemon/policy*.ts`, `src/core/types/runner-traits.ts`, `test/kit/`.
- Done when: the row's done-when in the board.

## 011-240: one process pool (slice)

Outcome: node:test, pytest and Jest run their processes through `src/runners/process/pool.ts`; each keeps its own completion rule.

- Read the row, then the three pools: `src/runners/node-test/run/run.ts:166-257`, `src/runners/pytest/run/run.ts:151-246`, `src/runners/jest/run/run.ts:166-304` (and `jest/run/warm.ts:21-22,486`, `jest/run/index.ts`).
- First edit: `test/runners/process/pool.test.ts` for the interface in the row's scope (a deadline, a stop, the `signalled` stamp, `beforeSignal` called before SIGTERM, timers cleared after a `start` that throws), with real short-lived child processes started through `startGroup` from `src/runners/process/group.ts`. Then `src/runners/process/pool.ts`.
- Then move Jest first (it has no key-format component), then pytest, then node:test. node:test's slot is its release function; keep its `fileStarted` and release on a `start` that throws (review 0.1.464 S1).
- After the node:test and pytest moves run `timeout 900 pnpm exec vitest run test/keys/key-format.test.ts`. If it reports changed lines that no case runs, add one validity case per runner that stops a run mid-file in `test/keys/validity/cases/adapter/node-test.ts` and `pytest.ts`, following the existing deadline cases there (pytest `:648-666`, node:test `:459-470`). Never change an adapter version or `KEY_FORMAT_VERSION`.
- Owns: `src/runners/process/pool.ts`, its test, the three `run.ts`, `jest/run/warm.ts`, `jest/run/index.ts`, the two validity case files, and imports only in the existing run tests. Leave alone: `src/runners/process/group.ts`, `src/core/**`, `test/kit/**`.
- `pool.ts` imports nothing from a runner's folder (`test/runners/boundaries.test.ts`).
- Done when: the row's done-when in the board.
