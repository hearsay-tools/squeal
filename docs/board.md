# Board

Current and planned tasks. The coordinator keeps this file and the files under `docs/board/`; workers do not edit them. One task is one worker, one branch, one result. A wave runs its tasks in parallel and ends with a review whose findings shape the next wave.

Status values: `planned`, `running`, `review`, `done`, `dropped`; phases, partial completion and human holds follow the leading status; for Triage rows also `proposed` (awaits the human's decision, authorizes nothing) and `approved (the human, date)` (the owning coordinator numbers, moves and briefs it; `docs/process.md`, Issue triage).

## Layout

| Path | Holds |
| --- | --- |
| `docs/board.md` | This index: purpose, status values, the layout, one link per open-rows file, grep recipes, standing models. No task rows, no release notes. |
| `docs/board/active/<NNN-slug>.md` | One per spec with open rows (slug = the spec directory name), plus `repository.md` (Repository coordination and Later) and `triage.md` (open Triage rows that are neither proposed nor approved, such as held or in part done): open rows verbatim under their wave headings. |
| `docs/board/proposed/gh-<N>.md` | One Triage row awaiting the human's decision: a heading, then the one-row table. The file name is the row's key: `gh-<N>` for an issue; a few older rows keep other keys (`023-54`, `vitest-env-owner`). |
| `docs/board/approved/gh-<N>.md` | One Triage row the human approved that its coordinator has not yet numbered and moved into a spec. |
| `docs/board/archived/<NNN-slug>.md`, `repository.md`, `triage.md`, `releases.md` | Finished rows verbatim under their original wave headings; release notes; finished Triage rows. |

A row is finished when its status cell starts `done`, `dropped`, `released`, `superseded` or `closed` (and its current state, before any `was:`, does not say `open until`), or its current state says it moved to another row (`moved to row`, `moved into row`, `taken as row`, `merged into`, `approved as row`, `approved for research (row`) and not only in part. Anything else is open. `pnpm run check:board` (`scripts/check-board.ts`) enforces this layout; `docs/process.md` says when a row moves between the files.

## Open rows

- [Feature 003: node:test runner](board/active/003-node-test-runner.md)
- [Feature 005: agent adoption](board/active/005-agent-adoption.md)
- [Feature 006: model evals](board/active/006-model-evals.md)
- [Feature 007: pytest runner](board/active/007-pytest-runner.md)
- [Feature 008: OpenCode adapter](board/active/008-opencode-adapter.md)
- [Feature 009: Pi adapter](board/active/009-pi-adapter.md)
- [Feature 010: CI cost](board/active/010-ci-cost.md)
- [Feature 011: core](board/active/011-core.md)
- [Feature 012: Claude Code adapter](board/active/012-claude-code-adapter.md)
- [Feature 013: Vitest runner](board/active/013-vitest-runner.md)
- [Feature 014: squeal ps](board/active/014-ps.md)
- [Feature 015: coverage and complexity](board/active/015-coverage-complexity.md)
- [Feature 016: extensions](board/active/016-extensions.md)
- [Feature 017: lint checks](board/active/017-lint-checks.md)
- [Feature 018: CI and shared results](board/active/018-ci-and-shared-results.md)
- [Feature 019: run triggers](board/active/019-run-triggers.md)
- [Feature 020: one quality gate](board/active/020-quality-gate.md)
- [Feature 021: remote store and remote execution](board/active/021-remote-store-and-execution.md)
- [Feature 023: results at a commit](board/active/023-results-at-commit.md)
- [Feature 024: Antigravity adapter](board/active/024-antigravity-adapter.md)
- [Feature 026: tiered local checks and cloud sandboxes](board/active/026-tiered-and-cloud-execution.md)
- [Feature 032: Rust core](board/active/032-rust-core.md)
- [Repository coordination](board/active/repository.md)
- [Triage](board/active/triage.md)

Triage rows awaiting the human are one file each under `docs/board/proposed/`; rows the human approved that wait for a number, under `docs/board/approved/`.

## Finished rows

- [Feature 001: core validation loop](board/archived/001-core-loop.md): frozen 2026-10-17 as history, its 390 closed rows; its subsystems continue as Feature 011 (core), 012 (Claude Code adapter) and 013 (Vitest runner); the decisions behind the split are in `specifications/001-core-loop/split-proposal.md`.
- [Feature 002: Codex adapter](board/archived/002-codex-adapter.md)
- [Feature 003: node:test runner](board/archived/003-node-test-runner.md)
- [Feature 004: slow suites by policy](board/archived/004-slow-suites.md)
- [Feature 005: agent adoption](board/archived/005-agent-adoption.md)
- [Feature 006: model evals](board/archived/006-model-evals.md)
- [Feature 007: pytest runner](board/archived/007-pytest-runner.md)
- [Feature 008: OpenCode adapter](board/archived/008-opencode-adapter.md)
- [Feature 009: Pi adapter](board/archived/009-pi-adapter.md)
- [Feature 010: CI cost](board/archived/010-ci-cost.md)
- [Feature 011: core](board/archived/011-core.md)
- [Feature 012: Claude Code adapter](board/archived/012-claude-code-adapter.md)
- [Feature 013: Vitest runner](board/archived/013-vitest-runner.md)
- [Feature 014: squeal ps](board/archived/014-ps.md)
- [Feature 015: coverage and complexity](board/archived/015-coverage-complexity.md)
- [Feature 016: extensions](board/archived/016-extensions.md)
- [Feature 017: lint checks](board/archived/017-lint-checks.md)
- [Feature 018: CI and shared results](board/archived/018-ci-and-shared-results.md)
- [Feature 019: run triggers](board/archived/019-run-triggers.md)
- [Feature 020: one quality gate](board/archived/020-quality-gate.md)
- [Feature 021: remote store and remote execution](board/archived/021-remote-store-and-execution.md)
- [Feature 022: selection strategy](board/archived/022-selection-strategy.md)
- [Feature 023: results at a commit](board/archived/023-results-at-commit.md)
- [Feature 024: Antigravity adapter](board/archived/024-antigravity-adapter.md)
- [Feature 025: performance](board/archived/025-performance.md)
- [Feature 026: tiered local checks and cloud sandboxes](board/archived/026-tiered-and-cloud-execution.md)
- [Feature 027: Docker execution](board/archived/027-docker-execution.md)
- [Feature 028: Jest runner](board/archived/028-jest-runner.md)
- [Feature 029: Proxmox remote provider](board/archived/029-proxmox-remote-provider.md)
- [Feature 030: manual command execution](board/archived/030-manual-exec.md)
- [Feature 031: boat.dev remote provider](board/archived/031-boat-remote-provider.md)
- [Releases](board/archived/releases.md)
- [Repository coordination](board/archived/repository.md)
- [Triage](board/archived/triage.md)

## Finding rows

```sh
grep -l '| running' docs/board/active/*.md            # what is running
grep -n '| planned' docs/board/active/011-core.md     # a spec's planned rows
ls docs/board/proposed/ docs/board/approved/          # Triage awaiting the human, approved and not numbered
grep -rn '^| 011-321 ' docs/board/                     # one row by number, open or finished
grep -rln 'gh-217' docs/board/                         # every row naming an issue
```

## Standing models

**Temporary override for coordinator a1964cc6 / stable Codex plugin (human, 2026-10-27):** use OpenAI models for new workers until changed. Discover Codex models before dispatch; pass runner/model/effort explicitly. The three already-running wave-5 Claude workers continue. This overrides the defaults below for this task.

**Override for the architecture cards of 2026-11-30 (human, 2026-11-30, task 8e9f68fe):** the coordinators that build the seven Strong cards of `specifications/011-core/research/architecture-review-2026-11-30.md` run on Claude Code with Fable or Opus, and their workers run `--backend antigravity --model gemini-4-neon --effort high` ("Workers should use Neon on High effort. Coordinators should be Fable / Opus"). Reviewers and researchers keep the defaults below. It applied to those cards' rows only and ended on 2026-12-01, when the last of them landed (0.1.704); a later pass on these cards names its own models. Row 026-94 (the human, 2026-12-01, task 8e9f68fe) was such a pass with the same choice; it is released in 0.1.706. The human, 2026-12-01 (task 8e9f68fe, "Build as before"), keeps the same choice for the work that follows the architecture recount of 2026-12-01: row `gate-run-place` and the rows of the review's "Worth exploring" pieces run with coordinators on Fable or Opus and workers `--backend antigravity --model gemini-4-neon --effort high`, until the last of them lands. The last of them landed on 2026-12-02 (0.1.741), so this override has ended; later rows use the defaults below unless the human names other models.

**Reviewers while Codex does not answer (human, 2026-12-25 and 2026-12-26, task 60735288):** the reviews of the Squeal Rust betas run on Claude Code with Opus, high. Codex came back on 2026-12-26 but refuses most calls with 429; the human: "Use Claude for reviews for now. Test Codex in 1-2 hours". When a short Codex call works again, new reviews go back to it; an Opus review that has begun ends with its own reviewer.

Every spawn passes `--backend`, `--model` and `--effort` explicitly. Workers: `--backend claude --model opus --effort medium` by default, `--effort high` for harder rows, no `xhigh` unless the human names a row (human, 2026-11-14; replaced 2026-10-19's xhigh). Researchers: `--backend claude --model opus --effort high`. Reviewers: `--backend codex --model gpt-6.1-sol --effort high` (human, 2026-10-07; earlier reviews ran on Opus). Researchers may also run `--backend codex --model gpt-6-astra --effort high` (human, 2026-10-07). Never Fable for a worker (human rule). Dogfooding (human, 2026-10-09): the worker that runs a dogfood stays on Opus; the agent sessions it starts as "users" pick the model by what the check needs: `haiku` where only the daemon is observed (an edit to make, a session to end), `sonnet` where the agent's own reading of Squeal's messages matters in ordinary work, `opus` where that behaviour is the question itself (whether the agent trusts the report or runs suites itself); each dogfood brief names the model per session. Claude models run only in Claude Code and Cursor (human rule, 2026-10-14): a session in any other harness (Pi, OpenCode, Codex, eval or dogfood) runs OpenAI or Grok, tiered `gpt-6-luna` / `gpt-6-astra` / `gpt-6.1-sol` in place of haiku / sonnet / opus, with `grok-4.7` as a second provider; never disguise another harness's request as Claude Code. A quota or spend refusal preserves the work and asks the human; no silent substitution. The human's newest instruction outranks this section. Easier rows (small, one seam, a clear done-when) may go to `--backend pi` with `--model cliproxy-grok/grok-4.6` or `--model zai/glm-5.3` where applicable (human, 2026-11-20); harder rows stay on Opus.
