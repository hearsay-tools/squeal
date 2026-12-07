# Wave 14 (Spec 021): remote-bound background tiers skip local host CPU pool

Approved by the human 2026-12-07 (task `d3f0cb7a`: "Approve 4b + Fix 3 (last remote grant) (Recommended)").

## Row

- **`021-46`** (worker `9887313a`, `claude/opus/high`):
  - Reverse `v0.1.448` Decision A so background tiers routed to a remote host do not wait on or consume local `PermitPool` permits:
    - Add additive `RunnerTraits` members `backgroundRunsRemotely?(ref): boolean` and `remoteGrant?(ref): number | null` (in `src/core/types/runner-traits.ts`), implemented on `RemoteLane`, `CompositeRunner`, and `RunnerAdapter` defaults.
    - In `src/core/scheduler/tier-step.ts` (`act()`): when every file in the tier runs remotely, skip `context.capacity.take()` and start with an already-away `TierPermits` handle (zero local permits held, no local pool wait published).
    - Keep local-fallback safety: when a tier starts locally or falls back locally via `runDirect()` (`src/core/runner-host/remote/lane.ts`), call `permits.back()` so local execution still acquires local permits under `PermitPool` / D18 background ceiling (and re-checks on reload/connect transitions).
    - Add optional `runsRemotely?(ref)` and `remoteGrant?(ref)` to `QueueView` (`src/core/scheduler/tier-plan.ts`, wired in `src/core/scheduler/tier-live.ts`) so `tier-pick.ts` sizes remote-bound backlog tiers from the remote's last grant rather than the local host offer.
  - Owned files: `src/core/types/runner-traits.ts`, `src/core/runner-host/remote/lane.ts`, `src/core/runner-host/composite.ts` (or composite traits file), `src/core/scheduler/{tier-step,tier-pick,tier-plan,tier-live,permits}.ts`, and tests under `test/scheduler/` and `test/runner-host/`.
