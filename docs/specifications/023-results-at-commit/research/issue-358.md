# Issue 358: proof returns before remote capacity becomes available

Recommendation: propose a proof-specific wait policy for human approval, preserving configured placement and honest incomplete results.

Investigated 2026-12-04. Report: [#358](https://github.com/hearsay-tools/squeal/issues/358), Squeal **0.1.744**, `not comparable`, 0 runs, 7.3 s of a 600 s budget, with one remote pool at 4/4 and the second unreachable. Current source: **0.1.749**, `91aed0b8c24b7a21c75802ef12aa1c106202dafc`; reported release tag: `squeal--v0.1.744`, `3b508b06dbdb32661470dc138b224909bd649b62`. Installed CLI observed by `squeal checks`: 0.1.748. Do not conflate these versions.

**Verdict:** the early-return mechanism is reproduced synthetically on both source versions. The original end-to-end remote-pool failure was **not reproduced because** it would require the original environment or deliberately occupying real capacity; that is unnecessary for this bounded documentation triage. The observed behavior matches an explicit existing test and the current listing/wake policy. The requested waiting behavior is a policy extension, not a proven violation of a promise to spend the entire budget.

## Questions answered

| Question | Answer and evidence tag |
| --- | --- |
| Can proof stop with almost all its budget unused? | **Verified by experiment, 0.1.744 and 0.1.749:** its actual listing/wake functions return an empty incomplete listing after one completed wake, with 600,000 ms remaining in the scripted clock. |
| Why does that yield zero runs? | **Read in source code, both versions:** `proof.ts` returns before red work or `open.admit` when the green listing contains no keyed named file. `withGreenDaemon` then fills the missing file's diagnostic. |
| Is 600 s the proof default? | **Read in source code, both versions:** `PROOF_TIMEOUT_SECONDS = 600` in `proof-args.ts`. Spec 023 D4's historical 300 s in-call status budget is a different command/path. |
| Is early return an accidental regression since the report? | **Read in source code, both versions:** the relevant functions and the existing lease-wait test are unchanged between the release and the examined current commit. The test deliberately expects a retry to return in under 20 s despite a 120 s timeout. |
| Should a full pool silently cause local execution? | **Read in source code/spec, 0.1.749:** 026 D21.1 assigns local fallback to `whenFull: "local"`; D21.2 and D21.3 separately define `"not-run"` and `"wait"`. **Inferred:** a proof-specific wait should preserve this distinction. The report does not include the full pool configuration. |

## Mechanism and experiment

**Read in source code, 0.1.744 and 0.1.749.** `src/cli/proof-green-steps.ts:wokenListing` reads the named listing, issues one `wakeCommit` if the listing is incomplete, and rereads it once after that wake completes. It does not keep waiting for the listing to become complete. `src/cli/wait/commit-decide.ts:decideWake` treats `wakesEnded >= wake` as success; that confirms the wake finished, not that it acquired a lease. An incomplete listing can therefore survive a successful wake acknowledgement. `src/cli/proof.ts:prove` then exits its callback before either side runs when no keyed file exists. `src/cli/proof-green.ts:fillBlocked`, `src/core/commit-side/daemon-store.ts:unlistedOf` and `src/cli/proof-side-words.ts` supply the dormant/lease diagnostic and retry text.

**Verified by experiment, both versions.** [The throwaway probe](probes/issue-358/README.md) executes those production listing/wake bodies with a stub daemon and store, and a scripted clock. Each invocation exited 0 in less than one second wall time; these are synthetic milliseconds, not a 600 s real wait:

| Stubbed state after wake | Virtual elapsed / budget | Wake calls | Daemon reads | Listing reads | Result |
| --- | --- | --- | --- | --- | --- |
| Wake completed, no lease, listing empty | 0 / 600,000 ms | 1 | 1 | 2 | Returns incomplete, zero keyed files |
| Wake completed and listed the file | 0 / 600,000 ms | 1 | 1 | 2 | Returns complete, one keyed file |
| Wake remains in progress | 600,000 / 600,000 ms | 1 | 2,401 | 1 | Deadline ends wait, zero keyed files |

The identical outputs are preserved in [reported.jsonl](probes/issue-358/reported.jsonl) and [current.jsonl](probes/issue-358/current.jsonl). This isolates the distinction: the caller waits for wake completion, but not for capacity after a completed unsuccessful wake. It does not verify lease release, provider connectivity, exact CLI wall time or background recovery.

**Read in source code, both versions; not run.** `test/cli/proof-dormant-wake.test.ts`, first case, already pins the reported behavior with a fake remote: while `control.lease = true`, it expects exit 3 and the lease diagnostic; the next call with `timeoutSeconds: 120` must finish in under 20,000 ms. After `control.lease = false`, a later invocation proves the regression. The test is evidence that early return is deliberate, not fresh execution evidence.

## Contract and decision

**Read in source/spec, 0.1.749.** Spec **023 D7.2** explicitly permits an incomplete commit listing to report why it is dormant or waiting for a lease and to name the same command as the retry. **D7.6** places the ordinary green side on that daemon. **D5.5–6** require an honest `not comparable`/exit 3 when evidence is unavailable; **D5.7** holds the proof order. Spec **026 D21.3** explicitly says a full-pool listing wait settles at once and no scheduler wake waits for capacity, while a background timer retries; **D21.4** names immediate answers for run/status/Stop, without explicitly naming proof. **026 D20.8 / D21.1–3** separate capacity policy from outage/local fallback.

**Inferred from that contract and the experiment:** propose extending proof's caller-level wait under `whenFull: "wait"`, bounded by its existing overall deadline, with a precise diagnostic when it expires. Do not redefine a completed wake as successful capacity acquisition, run a side before D5.2 admits it, or bypass `"not-run"`/local placement policy. The deciding tradeoff is retaining an interactive proof until transient capacity recovers versus returning quickly with an honest diagnostic. The human must choose that behavior before implementation. This investigation changes no spec or product code.

## Commands, environment and limits

Commands run from the repository root:

```sh
gh issue view 358 --json number,title,body,url,createdAt,comments
git rev-parse HEAD
git rev-parse squeal--v0.1.744
node -p 'require("./package.json").version'
node --version
uptime
nproc
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
node --disable-warning=ExperimentalWarning docs/specifications/023-results-at-commit/research/probes/issue-358/probe.mjs squeal--v0.1.744
node --disable-warning=ExperimentalWarning docs/specifications/023-results-at-commit/research/probes/issue-358/probe.mjs HEAD
git diff squeal--v0.1.744 HEAD -- src/cli/proof-green.ts src/cli/proof-green-steps.ts src/cli/commit-daemon/ask.ts src/core/commit-side/daemon-proof.ts src/core/commit-side/daemon-store.ts
git diff squeal--v0.1.744 HEAD -- src/cli/wait/commit.ts src/cli/wait/commit-decide.ts src/cli/wait/commit-table.ts test/cli/proof-dormant-wake.test.ts
```

**Verified by experiment, environment observation:** Node v26.13.0; 16 CPUs; one-minute load 7.31 at 17:38 and 10.32 at 17:39 Europe/Warsaw, both below the CPU count. Squeal listed zero test files initially because dependencies were absent; the coordinator subsequently installed dependencies. No product tests, full suite, benchmark, remote lease claims or heavy host work were run for this investigation. Only the dependency-free synthetic probe ran. The pinned Squeal skill was read before verification.

Open: the report's complete pool policy and prior daemon state are unavailable; real automatic recovery after a lease release during the same proof call is unverified. Neither a newer end-to-end run nor the existing product test was executed. Passing focused unit tests in the user's working tree do not establish the red side at the base commit.
