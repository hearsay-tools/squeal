# The store openers: two drifts and a lock, 2026-12-01

Lane H's second piece of the architecture recount (`specifications/011-core/research/architecture-recount-2026-12-01.md`, "SQLite openers"). The human's size: no shared opener; the two drifts closed in place; deleting a corrupt cache takes the recovery lock. ADR 0002 stays. Rows `021-42` to `021-45`, approved (the human, 2026-12-01, task 8e9f68fe: "Build as before"): none changes what a user or agent reads.

## Recount at `b4f1e640a4`

| | main `store/open.ts` | code `code/store/open.ts` | lint `lint/store/open.ts` |
|---|---|---|---|
| `journal_size_limit` (021 D4) | 144 | none | none |
| `CONNECTION_PRAGMAS` (025 D5: `cache_size = -16384`, `temp_store = MEMORY`) | 145 | 86 | none |
| corruption | moved aside under `locks/store-recovery.sqlite` (`recover`, 225) | reported; the code pass deletes and recounts (`code/pass/index.ts:143`), no lock | reported; the lint pass deletes and relints (`lint/pass/index.ts:63`), no lock |

Read in source, not inferred: the two drifts. `JOURNAL_SIZE_LIMIT_BYTES`' comment says "per connection, so every opener sets it"; two do not. Inferred, not run: the race below.

**The race (reproduced by row 021-42 before 021-45 is built).** Two daemons of one clone share `code.sqlite` and `lint.sqlite`. Daemon A finds the file corrupt and logs; daemon B, which also found it corrupt, deletes it, opens a fresh one and writes; A then deletes B's fresh file and opens its own. B's connection keeps writing to an unlinked file: its counts are lost until it reopens, and nothing says so. The window is the few milliseconds between A's corrupt open and A's delete. The pass's `log` call sits in that window, so a test can interleave the second pass there in one process, deterministically.

## What changes

1. **021-43, journal limit.** `openCodeStore` and `openLintStore` set `PRAGMA journal_size_limit = ${JOURNAL_SIZE_LIMIT_BYTES}` after `synchronous`, as the main store does. A per-connection pragma: no write, no lock.
2. **021-44, lint connection settings.** `openLintStore` runs `CONNECTION_PRAGMAS` after the limit, as the code store does. Per connection: no write, no lock. Up to 14 MiB more page cache per lint connection at its largest (`res.daemonRss.max` is the bench guard).
3. **021-45, the lock.** A corrupt code or lint cache is deleted only under the main store's recovery lock (`locks/store-recovery.sqlite`, `BEGIN EXCLUSIVE`, busy timeout at least 10 s), and the opener re-opens under it first: when the file opens now (another opener recovered it), it is used and nothing is deleted. One helper takes the lock, `withRecoveryLock(paths, busyMs, fn)` in `src/core/store/mark.ts` beside `RECOVERY_LOCK`; `recover` in `store/open.ts` calls it in place of its own lines, same order (mkdir, open, busy timeout, `BEGIN EXCLUSIVE`, `fn`, rollback, close). The log line keeps its text and stays before the lock.

Our own choice (no user sees it): one helper for the lock rather than a third copy, because the lock's busy timeout and order are one rule; the main store's `recover` already has tests that hold it (`test/store/open.test.ts`, `test/daemon/open-recovery.test.ts`, `test/daemon/store-fault.test.ts`).

## What stays

The three openers and their order of steps; the busy retry loops (`daemon/open.ts:333`, `status/open.ts:87`); the lazily created tables; the read-only openers (`readOnlyOrWhy`, `status/open.ts:171`, `ps/work.ts:113`) and `relay-thread.ts`'s `openHere`; "reported, never moved" for the caches (001 D12, row 011-391). A hook's open of a current file (`delivery/code-source.ts:68`, `lint/surface/source.ts:56`, `create: false`) writes nothing and takes no lock, before and after.

Not reached, on purpose: the store process holds its own connection to `code.sqlite`; when a pass deletes the file it stops at its next check (`store-process/server.ts:256`) and its writes until then are lost. The lock orders openers, not that connection. Closing that would widen the piece; it is named here for spec 021 D22.6.

## Rows

| Row | Shape | Done when |
|---|---|---|
| 021-42 pins and the race reproduced | pins, no product code | `test/store/opener-settings.test.ts`: per writable opener (main, code, lint) the values of `journal_size_limit`, `cache_size`, `temp_store`, `synchronous`, today's drifts asserted as today's; a `create: false` open of a current code and lint store leaves `PRAGMA data_version` seen by a second connection, the file's bytes and its `-wal` size unchanged, and a second connection can `BEGIN IMMEDIATE` while it is open. `test/code/pass/corrupt-race.test.ts` and `test/lint/pass/corrupt-race.test.ts`: two passes on one clone, the second run inside the first's `log` call; today the second pass's write is not in the file afterwards (asserted as today's loss). |
| 021-43 journal limit in the code and lint stores | fix | 021-42's journal pins flip to the main store's value; the `create: false` pins unchanged |
| 021-44 lint connection settings | fix | 021-42's lint `cache_size` and `temp_store` pins flip; the `create: false` pins unchanged |
| 021-45 the recovery lock around a cache delete | fix | 021-42's race tests flip: the second pass's write is in the file; a corrupt file still is deleted and recounted (`test/code/pass/lifecycle.test.ts` "deletes a corrupt code store"); main store recovery tests unchanged |

Counts: writable openers missing `journal_size_limit` 2 to 0; missing `CONNECTION_PRAGMAS` 1 to 0; cache deletes with no lock 2 to 0; lock sequences written out 1 to 1 (`withRecoveryLock`).

Guard: `docs/process.md` step 6c, store cells (`cmd.start.main`, `res.daemonRss.max`, the hook cells), on boat.dev.
