# Wave 11: the daemon's closure cache keeps no import lists (row 025-42)

Approved 2026-12-02 (orchestrator 8e9f68fe in the human's name, "Build as before"). Coordinator `05f096d2`. Its own candidate, review and landing turn. Read `research/daemon-alloc.md` sections 2.5 and 3 (option "lean") and the `lean` layer in `research/probes/daemon-alloc/options.mjs` (a guide against the 0.1.735 bundle, not product code). Nothing a user or agent can observe may change; if something would, stop and tell the coordinator.

## 025-42: `CompositeGate` caches each closure without `imports` (slice)

Owns `src/core/daemon/composite-gate.ts` and a new `test/daemon/composite-gate-closures.test.ts`; `test/scheduler/import-rewalk.test.ts` for the re-walk case. First edit: in `closure()`, after `await adapter.closure(testFile)`, store the closure without `imports` (reuse `kept` / `KeptClosure` from `scheduler/keying.ts` if exporting it stays a pure move) and return the runner's full closure to the caller as today. No new `await` and no new state read before the `closures.set`.

First, map and put in the final message: every read of `closures`, every consumer of a `RunnerClosure` that reaches it through `composite-runner.ts` `closure` while a runner is shut (`scheduler/runner-work.ts`, `scheduler/import-rewalk.ts`, `code/gate/*`, `reach/*`, `runner-host/remote/lane*.ts`, any other), and what each reads. Any reader of `imports` on that path other than `import-rewalk.ts:108`, or any case where the cached `imports` were the only copy of a walk (no row stored at the key), is a stop: report it, do not patch around it.

Done when, named tests: "the cache holds no imports after a fetch" and "a shut runner answers closure() with today's paths, packages and hashes"; "a re-walk served from the cache leaves the walk stored at the first fetch byte-equal at its key" with `stored-affected.ts` selection unchanged; "two requests for one test file's closure at once", "an invalidation between the runner's answer and the cache write", "a runner that shuts between two fetches of one closure", each asserting what today's code leaves; `test/harness/work-per-call.test.ts` and `test/verdict/read-moments*.test.ts` pass unchanged; on Node 26 and 22.19. Final message also says what bounds the cache's size today (no change to it).

Rules: no `pnpm run build`, no edit to `docs/board*` or `squeal.config.json`, no start, stop or signal to a daemon outside your worktree. Direct runs as `timeout 300 pnpm exec vitest run <paths> --maxWorkers=2`, then `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`. Read `squeal status --wait 60000 <changed paths>` before finishing. Final message: decisions not settled here, evidence per done-when, every state read or yield added with the test that pins it.

Use /worker.
