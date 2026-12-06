# lint-finished-first-hang-vacuous a hanging-config lint test can pass before the config runs

## Triage

| Task | Status | Scope | Done when |
|---|---|---|---|
| lint-finished-first-hang-vacuous a hanging-config lint test can pass before the config runs | proposed (found 2026-12-06 by review `specifications/011-core/reviews/0.1.769-lint-test.md`, coordinator 14e13252; human decision needed) | `test/lint/provider/finished-first.test.ts:73-89`, "a config whose load hangs rejects each open as a timeout (for the pass's retry) and never turns ESLint off", sets `loadGuardMs: 500` and accepts any timeout from `open()`. Worker start or ESLint's own load can use up that budget before the hanging config runs, so the test can pass without exercising the hang it names (plausible, review 0.1.769-lint-test). Same exposure as `program-build.test.ts`, which failed main CI 47637959486 in shard 3/6 and was repaired by raising its budget (row 011-493 follow-up `9c9ed3646c`). Spec 017 D3 and row 017-41; owner spec 017. Test only; no product change. | The test observes that the hanging config was entered before the timeout it accepts (for example a marker file the config writes), so it fails when only start-up consumed the budget; it passes on Node 22.19 and 26 under CI load. |
