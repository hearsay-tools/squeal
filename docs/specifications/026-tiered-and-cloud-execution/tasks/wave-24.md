# Spec 026 Wave 24: disk refusal recovery and retry status (row `026-59`, issue #330)

## W1: row `026-59`. Shape: **repair** (reproduce, then fix). Use /worker. Harder row.

**Outcome.** A remote refused for slow disk is measured again on a bounded schedule and can recover. Status names when that check is and how to force it. An unlisted selection reads unknown, never empty.

**Read.** Issue #330 with its comments, `research/issue-330.md` and its probe `research/probes/issue-330/`, spec 026 D8.3, D11, D12, D14.5–D14.7, D15.3–D15.5, D17, 021 D13, and archived rows 026-31 and 026-58.

**First, reproduce** in a test: start from the probe's cached refusal across reconnects, then do the same for the empty selection while the remote is refused.

**Seam.** `src/core/runner-host/remote/machine-share.ts` `checkDisk`/`reachOnce`/`replace`. First edit: let a cached disk refusal expire after a recheck interval, so the next reach measures again. Then `lane.ts` (`down`/`report`), `daemon-lane.ts`, `summary.ts` (next-check time), `src/cli/remote-outage-text.ts`, `src/cli/named-path-lines.ts` and the `--json` selection/wait output.

**Rules.** `whenLost` stays as it is: nothing runs locally under `not-run`. Keep the replacement budget bounded and stated. Name the next disk check, not the connection backoff. Name the command that forces a check (`squeal remote sleep`, then wait again, or a new command you justify). Do not relax `lane-proof.ts`.

**Owns:** `src/core/runner-host/remote/**`, `src/cli/remote*.ts`, `src/cli/named-*.ts`, `src/core/status/**`, `src/cli/wait/**`, and their tests. Do not edit `docs/` or `plugins/*/dist`, and do not run `pnpm run build`. No key-format change. Give every direct `vitest` run explicit paths and a timeout.

**Done when** tests cover repeated refusal, a recovered disk, a healthy replacement, budget exhaustion, idle release and reclaim, verdicts after recovery, and unknown selection with its reason in text and JSON; under `not-run` unrun files stay unknown. Then lint, typecheck, `squeal status --wait 60000 <changed paths>`, the decisions the spec left open, and every exported name you added. Benchmark: the `@scheduler` cells if daemon start or the scheduler changes (the coordinator runs them).
