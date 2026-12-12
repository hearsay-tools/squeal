# endpoints-child-epipe `ci record`'s end-hash child reports a second, uncaught EPIPE when its program cannot start

## Triage

| Task | Status | Scope | Done when |
|---|---|---|---|
| endpoints-child-epipe when the end-hash child cannot start, `ci record` rejects with ENOENT and then a second EPIPE error arrives with no listener | proposed (review `018-ci-and-shared-results/reviews/0.1.803-r4.md` N6, coordinator ee5e5c6c, 2026-12-12; human decision needed) | Proven by the reviewer's probe on Node 22 and 26: in `src/core/ci/endpoints-child.ts` the child's error listener is one-shot and the first `child.send(work)` has no callback, so with a missing relaunch executable the call rejects with ENOENT, then EPIPE is emitted after the listener is gone; without an `uncaughtException` handler the process exits 1 on that second error. The same sequence is on main before 0.1.803 (read in source). Rare in practice (the relaunch executable is the running Node), but the exit hides the first, real error. Not a frozen surface of spec 032. Owner: spec 018 (D30). | A test with a missing relaunch executable sees one ENOENT rejection and no uncaught error on Node 22.19 and 26; reviewed in a candidate. |
