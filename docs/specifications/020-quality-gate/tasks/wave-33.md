# Wave 33: the coverage-off fact moves from the gate's output to `squeal checks` (row 020-78)

Coordinator 0b48821d, 2026-12-01. The human, 2026-12-01 (task 8e9f68fe), on the line row 020-76 added to `squeal code --base`: "Is this actually something the agent needs to know in the first place?" It is not: an agent cannot act on a repository setting. "Q17 Gate: Yes, move it to squeal checks". Spec 020 D21 as amended. One worker, `--backend antigravity --model gemini-4-neon --effort high`.

Use /worker. Shape: slice (a revert, then one paragraph).

Rules: read `CLAUDE.md` and the files it lists, then spec 020 D21. Never a full suite, never `squeal run --all`. Squeal's background results can be wrong today (a defect of the shared remote machine, spec 026 `research/remote-mixed-tree-failures.md`): do not act on a `PASS -> FAIL` you did not cause before running that test file directly, and prove this row with direct runs, one at a time: `timeout 900 pnpm exec vitest run <paths> --maxWorkers=2`. No `pnpm run build`. `pnpm run lint` and `pnpm run typecheck` before each commit. Do not edit `docs/board*`, `spec.md`, `status.md` or this file.

## Step 1: `squeal code --base` goes back to its output before row 020-76

First edit: `git revert --no-edit 35c7a101c3 40bfc7616e` (in that order: the list entry, then the change; both are on main). That removes `tellStoresOff`, `storesOff`, `noteStoresOff` and `resolveStored`, `test/cli/code-gate-stores-off.test.ts`, its `test/version-sensitive.txt` entry and the three `note` expectations in `test/code/gate/session-events.test.ts`. If a revert conflicts, stop and report; do not resolve by hand beyond an import line. Squash nothing: two revert commits, messages as git writes them with `(row 020-78)` appended.

Then one pin, so the line cannot come back unnoticed: in `test/cli/code-gate-moments.test.ts`'s plain-run case, or a new case beside it through `runMoments` with a policy that has `coverage: { enabled: false }`, assert that no stderr line holds `stored results were not read`. Owns for this step: only what the reverts touch and that one assertion.

## Step 2: `squeal checks` states the fact

Outcome: when the worktree's policy has coverage or complexity off, `squeal checks` prints one paragraph after the last check's block and before its last paragraph ("Squeal does not cover ..."):

```
Quality gate (`squeal code --base <ref>`): coverage is off (coverage.enabled in squeal.config.json), so the gate reads no stored results and runs every test file it selects on the machine it is started on.
```

With `complexity.enabled` false and `coverage.enabled` true: `complexity is off (complexity.enabled in squeal.config.json), so ...`, the rest the same. With both off: the coverage form. With both on: no paragraph, and the output is byte for byte what it is today. The command name in the backticks is the one `checksText` already receives as `command` (so `squeal` or the absolute launcher), followed by ` code --base <ref>`.

Seam: `src/cli/checks-text.ts`. First edit: a function `gateFact(policy, command): string | null` there, by the rule `coverageOn` uses (`src/core/code/coverage/runtime.ts`: `coverage.enabled && complexity.enabled`; the reason is `coverage` unless only complexity is off), and `checksText` puts it, when not `null`, between the blocks and `notCovered`, as a paragraph of its own (one blank line before, one after). `src/cli/checks.ts` does not change: it already reads the policy once (`readPolicy(root)`) and hands it to `checksText`.

Owns: `src/cli/checks-text.ts`, `test/cli/checks.test.ts` (new cases only; existing cases stay as they are, and the case "ends with what Squeal does not run" must still pass unchanged). Leave alone: `src/cli/checks.ts`, everything under `src/core/` and `src/harness/`, the skill files under `plugins/**/skills/`.

State reads: none added, none moved. The paragraph is computed from the policy value `checksCommand` already read; no second `readPolicy`, no store read, no `io.env`, `io.cwd` or clock read. Pin: a `readPolicy` spy in one case counts one call with the paragraph and one without.

Done when (`timeout 900 pnpm exec vitest run test/cli/checks.test.ts test/cli/code-gate-moments.test.ts test/code/gate/session-events.test.ts test/version-sensitive.test.ts test/cli/code-gate-container.test.ts --maxWorkers=2`):

- `test/cli/checks.test.ts`: coverage off prints the paragraph once, at its place (after the last block, before "Squeal does not cover"); complexity off with coverage on names complexity; both on prints none and the whole output equals the same fixture's output on the base (compare with a stored string or the existing cases); the last paragraph is still last; one `readPolicy` call;
- the gate pin of step 1 passes; `test/code/gate/session-events.test.ts` is back to its expectations before row 020-76; `test/version-sensitive.test.ts` passes;
- `git diff a345f2b205 HEAD -- src/core/code/gate/` shows no difference left from row 020-76 (the gate's source is what 0.1.709 had; say so with the command's output);
- `pnpm run lint`, `pnpm run typecheck` clean.

Commit step 2 as `feat(020-78): squeal checks says when coverage off keeps the quality gate from stored results`. Report: the commits, commands with real output, decisions this brief did not settle, type changes.
