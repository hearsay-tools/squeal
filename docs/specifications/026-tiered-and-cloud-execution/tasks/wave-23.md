# Spec 026 Wave 23: a lost remote in named waits and retry (row `026-58`, issue #333)

## W1: row `026-58`. Shape: **repair** (reproduce, then fix). Use /worker. Harder row.

**Outcome.** When the remote is lost, a named wait and `squeal retry` say so truthfully, and no asked run stays "pending" forever. Once a remote is back, the named files get verdicts.

**Read.** Issue #333 (`gh issue view 333`), `research/issue-333.md`, spec 026 D8, D12, D14, 021 D13 (`whenLost`), and archived row 026-31 (#278's fix, `test/cli/remote-outage-retry.test.ts`, `remote-outage-diagnostics.test.ts`).

**First, reproduce** in a test with the existing fake-remote fixtures. Set up a keyed named file with a run already asked, then lose the remote (the host ends), then name the file in a wait and retry it. Find out why the asked run never starts and stays in the store. Then replace the remote with a sleeping one and wake it. Report the cause you find before you widen the fix.

**Seam.** `src/cli/retry.ts` `askLine`, the joined branch of `askNoResultRun` (about line 217): first edit, consult outage evidence (`src/cli/remote-outage-text.ts` `outageOf`) before you answer "already pending". Then the named-wait deadline text in `src/cli/wait/**` and `src/core/status/next-step.ts` ("no key, a runner call failed"). Also check `outageOf` returning null for a same-target sleeping summary while files are still unknown from the loss.

**Rules.** Keep `whenLost` as it is: under `not-run` nothing runs locally, and under `local` files fall back to local. Do not relax input or environment proof (`lane-proof.ts`). Name the remote, the loss reason and time, the effective policy and the supported recovery. Give retry timing only when it is known; otherwise say it is unknown.

**Owns:** `src/cli/retry.ts`, `src/cli/remote-outage-text.ts`, `src/cli/wait/**`, `src/core/status/{next-step,unknown-files,remote-status}.ts`, and the scheduler and remote-lane request lifecycle code the cause leads to (name it in your report); their tests. Do not edit `docs/`. Do not run `pnpm run build` or commit `plugins/*/dist`. No key-format change. A direct `vitest` run gets explicit paths and a timeout.

**Done when** tests show: a keyed pending request and a failed keying under a lost remote; repeated waits and retries name the lost remote and policy instead of "pending"; retry does not report "already pending" for a run that has no runner; after a reconnect or replacement the selected files get verdicts with no stranded request; `not-run` files stay unknown, `local` files run locally; a remote-only input refusal still refuses. Finish with lint, typecheck, `squeal status --wait 60000 <changed paths>`, and list the decisions the spec did not settle and every exported name you added. Benchmark cells: the daemon start and hook cells if the scheduler changes (the coordinator runs them).
