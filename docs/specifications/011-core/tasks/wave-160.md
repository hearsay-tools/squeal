# Wave 160: 011-304, join the hook's successor

Use /worker. Repair. Read 011 C9 (011-110, 011-111, 011-434), 032 D13, `../010-ci-cost/research/011-304.md` relative to the spec directory. A predecessor's live handoff does not identify the daemon answering on its old path. Join a starting successor without stopping it or claiming from it, even across registration. Pin a proven predecessor before sending stop. Preserve actual stopping, the explicit short-handoff path, the free-lock fallback, claim expiry and registration wait.

Own `src/cli/start.ts`, focused tests under `test/cli/` or `test/daemon/`, and `test/contracts/start-handoff/` (replayable cases exercised by TypeScript for 032-57). Start with a failing regression. Exercise pre-registration, registration between reads and socket replacement after ping. Assert no wrong stop, no second lock waiter and the serving identity. Keep `handover-tier.test.ts` intact. No new lifecycle owner, protocol, schema, version, bundle or docs changes. Verify affected checks, both Node versions, original test under repeat load on boat.dev, lint and typecheck. Coordinator compares `@quick` for start.

Review: use /reviewer on the supplied SHA, commit only `reviews/wave-160.md` in this spec.
