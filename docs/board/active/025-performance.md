# Open rows: Feature 025: performance

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/025-performance.md`.

## Feature 025: performance

Spec folder `specifications/025-performance/` (stage: reopened 2026-12-11 for Wave 15; Waves 1 to 14 shipped, their rows in `archived/025-performance.md`). Coordinator `8cbd81f3` (Wave 15).

### Wave 15: a daemon restart repeats no work the store already holds (findings `specifications/025-performance/research/restart-profile.md`; rows drafted by task 70bcd4e5 and decided by the human 2026-12-11; spec D13 to D16; brief `specifications/025-performance/tasks/wave-15.md`; coordinator `8cbd81f3`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 025-52 serve before the dormant listing's lookup finishes | planned; held: re-measure first (the human, 2026-12-11: decide after 025-49 to 025-51 land and a new restart measurement; do not build now) | D16. In 8 of 9 (b1) restarts `serving` came 38 to 55 ms after `dormantLookup` committed (findings Q1, inferred scheduler lock); the one that did not wait served at 3.7 s. Related: approved gh-291 (requests held behind startup). | The human decides from the restart probe (b1) measured on boat.dev after 025-49 to 025-51 land. |

### Wave 16: an idle daemon keeps less memory (findings `specifications/025-performance/research/idle-daemon-ram.md`, task 898b8236; started by the human 2026-12-11, task acd4db1a, Phase 0 of the Rust evaluation; spec D17 to D20; brief `specifications/025-performance/tasks/wave-16.md`; coordinator `acd4db1a`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 025-54 the store-relay thread is collected at the idle GC | running: worker 462c3e11 (claude opus high); was: planned | D17. `IdleGc` collects only the main thread; the `store-relay.mjs` thread kept 151.5 MiB of garbage after a start (PSS 349.9 to 169.4 MiB after one GC in it). Collect it through `IdleGcOptions.release`, between batches, without exposing `gc` to Vitest's threads (row 011-69). | An idle GC makes the relay thread collect once, after any batch in flight; batches during it are written once, in order; a test shows its heap in use drop. |
| 025-55 shared observed paths keep no text and one copy of each path | running: worker b30f5aca (claude opus high); was: planned | D18. `SharedPaths.#read` keeps the whole stored `meta` text (about 41 MiB) and `Feed.passPaths` the joined pass paths (4.3 MiB) only to compare; `#sets` hold 0.9 to 1.35 million path strings over 4,000 to 8,000 distinct paths. | `refresh`/`see`/`write` and `passSame` behave as today (tests, including another worktree's write between refreshes); no retained string the size of the stored value; key-format and validity tests pass with no version raise. |
| 025-56 fewer, smaller and shrunk SQLite connections | running: worker 4acd76e4 (claude opus high); was: planned | D19. A warmed daemon holds 5 to 6 connections at a 16 MiB `cache_size` each (`lint.sqlite` once per lint pass) and never runs `PRAGMA shrink_memory`. Survey, then share `lint.sqlite`, reuse duplicates, size small stores down, shrink at the idle release. | Two lint tools open `lint.sqlite` once; an idle release shrinks every held connection; `store.sqlite` writers keep 16 MiB; `test/harness/work-per-call.test.ts` passes; notes list every connection. |
| 025-57 one-byte bundle source; arena cap decided | running: worker 2690fcc1 (claude opus medium); was: planned | D20. `squeal.mjs` holds 54 non-ASCII bytes, so V8 keeps its 6 MB source as a two-byte string (11.9 MiB). `MALLOC_ARENA_MAX=2` for the daemon alone, only if no child inherits it. | A test fails on a non-ASCII byte in a daemon bundle (temporary build); the arena decision is in `tasks/025-57-notes.md` with evidence. |
