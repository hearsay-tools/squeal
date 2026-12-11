# Wave 16: an idle daemon keeps less memory (rows 025-54 to 025-57)

Findings: `research/idle-daemon-ram.md` (read all of it). Spec 025 D17 to D20. Started by the human 2026-12-11 (task acd4db1a: Phase 0 of the Rust evaluation, a tuned TypeScript memory baseline). The four rows run in parallel, one worker each, on disjoint files. Contract already on the branch (commit `cbb5b19591`): `IdleGcOptions.release?: () => void` in `src/core/daemon/idle-gc.ts` runs once after each idle last-resort GC that ran, never after a busy one; a throw is one log line. 025-54 and 025-56 each add their call to the `release` option where `daemon.ts` builds `IdleGc` (about line 375); the coordinator joins the two.

## For every worker row

- Read `docs/vision.md`, `docs/styleguide.md`, spec 025 D17 to D20 and the findings first. Test first.
- No user-visible change other than memory: same verdicts, same status text, same keys, same store schema (no `SCHEMA_VERSION`, `KEY_FORMAT_VERSION` or `RECORDER_VERSION` raise). A key-relevant file you touch must keep `test/keys/key-format.test.ts` and the validity cases under `test/keys/validity/` passing; if the pinned hash moves while meaning does not, say so in your final message, do not raise the version.
- Name concurrent cases as tests where you add shared state: a hook write or a tier starting while the idle release runs; two worktrees' daemons writing the same `meta` key.
- Do not measure on this host and do not use boat.dev; the coordinator measures the candidate. Show the effect in a test (heap in use, bytes kept, connections open, `cache_size` read back) or a short probe under `research/probes/idle-daemon-ram/` run on a temporary store.
- Never `pnpm run build` in your worktree. Verify with `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed paths>`, `pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts`, and your touched tests on Node 22.19 too (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <paths>`). No full suite. Give each direct vitest run a `timeout 600` and kill any you started before finishing.
- If you need a file another row owns, stop and ask the coordinator; do not edit it.
- Final message: commits, tests added, memory effect shown, decisions the spec did not settle, any type change.

## 025-54 (shape: slice; opus high): the store-relay thread is collected at idle

Outcome: the relay thread's garbage (150 to 180 MiB after a start or burst) is given back at the daemon's idle GC instead of minutes later.

- Seam: `CodeRelay` in `src/core/store-process/relay.ts` (the main side, `#port`) and `serve` in `relay-thread.ts` (the `RelayMessage` union). Lead: a `{ collect: true }` message the thread answers by running a last-resort GC between batches, never during one, and logging what it took as the main GC does; `CodeRelay.collect()` posts it; `daemon.ts` passes `release: () => this.#relay?.collect()`.
- Getting `gc` in the thread: `exposeGc` flips `--expose-gc` process-wide for a moment so Vitest's threads never see `gc` (row 011-69). Keep that guarantee: look it up once in the thread at its start, or show why another way is safe. Consider also a GC after the queue drains following a large burst, bounded like the busy GC (spec 021 D21.2); only with a test.
- Check the front-desk thread (`src/core/daemon/desk.ts`) the same way with a probe; add the same message only if it holds more than 10 MiB of garbage.
- Owns: `relay.ts`, `relay-thread.ts`, `desk.ts` and `src/core/daemon/front-desk*.ts` if needed, the `release` line in `daemon.ts`, their tests. Leave `idle-gc.ts` (done), store opens and lint files (025-56) alone.
- Done when (tests): an idle GC makes the relay thread collect once, after any batch in flight settles; a batch posted during the collect is written exactly once and in order; a relay thread that is closing or gone is not an error; a test shows the thread's heap in use drop after a large allocation is freed.

## 025-55 (shape: slice; opus high): shared observed paths keep no text and one copy of each path

Outcome: `SharedPaths` and `Feed` keep no large string for an equality test, and each distinct path is held once across all of a daemon's observed sets.

- Seam: `SharedPaths` (`#read`, `#sets`, `#unwritten`, `merge`) in `src/core/keys/observed.ts`; `Feed.passPaths` in `src/core/watcher/change-feed.ts` (about line 409).
- Lead for `#read`: keep a digest of the stored text, not the text. Hashing 26 MiB per `refresh` costs CPU; first count how often `refresh` runs per edit and per idle minute, and prefer a cheap check that avoids reading the value at all when it is unchanged (a row version or length read in SQL) if the store already offers one; never a check that can call two different values equal without a full compare. Same for `passPaths`.
- Lead for `#sets`: one path table per daemon (string to small integer, or a shared intern map) used by every `SharedPaths` view; `of()` still returns sorted `RelativePath[]`, `see()` and `refresh()` still return exactly the new paths.
- Owns: `observed.ts` (the `SharedPaths` part), `change-feed.ts`, the `SharedPaths` users `src/core/keys/modules.ts`, `glob-listings.ts`, `startup.ts` if their calls change, and their tests. Leave `isObservedToolArtifact` as 025-50 left it.
- Done when (tests): `refresh` reports the same grown entries as today for the same sequence of stored values (including another worktree's write between two refreshes, and a value that changes and changes back); `write` merges exactly as today; a test shows no retained string the size of the stored value after `refresh`; a pass with the same candidate paths is still `passSame`, a changed one is not; keys and closures equal today's (key-format and validity tests).

## 025-56 (shape: survey then slice; opus high): fewer, smaller and shrunk SQLite connections

Outcome: a daemon opens each store file as few times as its threads need, small stores get a smaller page cache, and every connection the daemon holds gives its cache back at the idle GC.

- First, list in the notes every connection a running daemon holds (file, opener, thread, `cache_size`), from code and one probe daemon on a temporary repository with lint on for two tools. Then fix what the list shows: lint passes share one `lint.sqlite` connection (`createLintPass`'s `open`, `src/core/lint/pass/index.ts`), a second `store.sqlite` connection on the main thread is reused if it is a duplicate.
- `cache_size`: keep 16 MiB for `store.sqlite` writers (spec 024 D5: no spill under the write lock); size `lint.sqlite` and, if the list supports it, `code.sqlite` down with a reason in a comment.
- Idle: `PRAGMA shrink_memory` on each connection the daemon holds, through `release` in `daemon.ts` (the coordinator joins your line with 025-54's). Skip a connection inside a transaction.
- Consider `malloc_trim` only as a decision line in your notes (Node offers no call for it).
- Owns: `src/core/store/open.ts`, `src/core/lint/store/open.ts`, `src/core/lint/pass/index.ts`, `src/core/code/store/open.ts`, `src/core/code/pass/index.ts`, the lint and code wiring and the `release` line in `daemon.ts`, their tests; notes `tasks/025-56-notes.md`. Leave relay and desk files (025-54) alone.
- Done when (tests): two lint tools in one daemon open `lint.sqlite` once; closing one pass leaves the other working; an idle release runs `shrink_memory` on each held connection and lowers the memory the connections hold (node:sqlite exposes no `sqlite3_memory_used`: show it with a probe of private memory before and after on a store warmed by a scan, and say plainly what was measured); `test/harness/work-per-call.test.ts` still passes.

## 025-57 (shape: slice; opus medium): one-byte bundle source; arena cap decided

Outcome: `squeal.mjs` and the other daemon bundles hold only ASCII, so V8 keeps their source at one byte per character; `MALLOC_ARENA_MAX` is either set for the daemon process alone or recorded as not safe.

- Seam: the shared esbuild options in `src/harness/build.ts`. Find the 54 non-ASCII bytes in `plugins/claude-code/dist/cli/squeal.mjs` and why esbuild's default `charset: "ascii"` leaves them (template literals, regular expressions, comments). Fix at the build (option or escaped source), never by hand-editing `dist`. Add a test that fails when a daemon bundle holds a byte above 127. Do not run `pnpm run build` in your worktree; build into a temporary directory to check.
- `MALLOC_ARENA_MAX=2`: where the daemon is spawned (`src/core/daemon/ensure.ts`). It must not reach any test runner, lint or code child (their environment is part of the key, spec 011 keys). Set it only if a test proves children do not inherit it; otherwise write the decision with its reason in `tasks/025-57-notes.md` and change nothing.
- Owns: `src/harness/build.ts`, the harness build files if needed, `ensure.ts` (spawn env only), their tests, notes `tasks/025-57-notes.md`. Leave every file of the other rows alone.
- Done when (tests): the bundle test passes on a temporary build; the arena decision is written with evidence.

Use /worker.
