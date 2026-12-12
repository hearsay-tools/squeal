# Wave 159: 011-499 (#375)

Use /worker. Repair. Read 011 C4 step 5 and C15, 021 D18, 032 D12/D13. Start with a failing public scheduler test: promote enough known-duration files on a narrower remote than the local pool. Prove the remote grant determines selection and estimated end, no local lease, incremental completion and the half-timeout margin. Provide replayable input/output cases under `test/contracts/promoted-tier/` exercised by TypeScript for 032-43.

Own `src/core/scheduler/` (start at `tier-pick.ts` remoteAt and `tier-start.ts` startsRemote; trace actual routing), focused `test/scheduler/` tests and that contract only. In `promoted-tier.ts` use half a finite timeout, unbounded for null. Preserve first-round progress, local admission, mixed routes, edits, turns and fallback semantics. Check cold remote width. No #376/#377, wire, key, bundle or docs changes. Report blockers rather than widening. Commit tests and fix. Verify affected results, touched tests on Node 26.13 and 22.19, lint and typecheck. Coordinator compares `@scheduler` on boat.dev.

Review: use /reviewer on the supplied SHA. Check routing, grant, timing, fallback and D13. Commit only `reviews/wave-159.md` in this spec.
