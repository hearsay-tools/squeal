# Where an idle daemon's memory goes (0.1.783 / 0.1.784)

Source: task 898b8236 ("investigating idle daemon ram", 2026-12-11), copied here by coordinator acd4db1a because the task left its findings only in its final message. Method: `squeal ps` and `/proc/<pid>/smaps` of live daemons on the developer host, the real `store.sqlite` `meta` values loaded into `SharedPaths`'s structure, earlier heap research (`021-remote-store-and-execution/research/daemon-heap.md`, `research/closure-cache-heap.md`), and an isolated 0.1.784 daemon probe with a GC and a heap snapshot per thread. Tags as `docs/process.md` asks: **measured** (verified by experiment), **read** (read in source code), **inferred**.

## Totals

- Settled idle daemons: 151 to 212 MiB PSS on dormant `squeal` worktrees, 400 to 556 MiB PSS on warmed `cezar` worktrees (measured). About 55 MiB of RSS on top is the shared `node` binary, about 3 MiB of PSS.
- Split: native C++ and SQLite memory about 45 to 55%, live JS heap of keying, observed and watcher state about 30 to 40%, fixed Node, bundle and worker-thread overhead about 15 to 20% (inferred from the parts below).

## 1. The store-relay thread's heap is never collected by Squeal (150 to 180 MiB, transient)

- `src/core/daemon/idle-gc.ts` runs `gc({ flavor: "last-resort" })` on the main thread only. The `store-relay.mjs` worker thread (`src/core/store-process/relay.ts`, `relay-thread.ts`) has its own V8 isolate and is never collected by it (read).
- Isolated 0.1.784 daemon after the start's complexity batches: main thread after a last-resort GC 41.1 MiB used / 43.3 MiB total, yet the process held 220.4 MiB of V8 pages (PSS 345.9 MiB). The relay thread held 151.5 MiB used / 190.2 MiB total; one last-resort GC inside it took it to 7.7 / 9.5 MiB and the daemon's PSS from 349.9 to 169.4 MiB (-180.5 MiB) (measured).
- A live idle daemon fell 486 to 344 MiB at Squeal's 60 s idle GC, then 344 to 198 MiB about 80 s later when V8's own memory reducer ran in the relay thread (measured).
- The front-desk worker thread (`src/core/daemon/desk.ts`) is the other isolate; about 11 MiB idle (measured). Not shown to hold garbage.

## 2. Large strings kept only for an equality test (about 46 MiB)

- `SharedPaths.#read` (`src/core/keys/observed.ts`) keeps the whole stored `meta` JSON text for `raw === this.#read` (read). On `cezar`, `observedModules.server` is 26.3 MiB and `observed.server` 8.6 MiB, both visible as large-object mappings in live daemons; on `squeal`, `observedModules.` 20.7 MiB and `observed.*` 21.4 MiB more (measured). About 41 to 42 MiB per daemon.
- `Feed.passPaths` (`src/core/watcher/change-feed.ts`) keeps the joined candidate paths of the last pass (4.3 MiB in `t5c-snap-end.txt`) for `found === this.passPaths` (read, measured).

## 3. Path strings repeated across about 6,000 sets (30 to 40 MiB)

- `SharedPaths.#sets` is a `Map<entry, Set<path>>`: about 6,000 sets with 0.9 to 1.35 million members over only 4,000 to 8,000 distinct paths, not interned (measured). The main source of the 77.6 MiB of `Set` tables in `research/probes/closure-cache-heap/out/snap/t5c-snap-end.txt`.
- Next after it, not in Wave 16: `WorktreeKeys` / `KeyIndex` / `ReverseIndex` and `CompositeGate`'s closure path arrays, 25 to 40 MiB; CRAP `StepCache` / `LoaderMap` about 9 MiB; check and ledger metadata 10 to 15 MiB.

## 4. Native memory: SQLite and glibc (about 90 to 250 MiB)

- glibc main arena: 23 to 72 MiB on `squeal`, 135 to 179 MiB on `cezar`, 48 MiB on an empty repository (measured). Loading `squeal.mjs` alone takes it from 2.2 to 13.8 MiB (measured).
- Each connection sets `PRAGMA cache_size = -16384` (16 MiB ceiling) and `temp_store = MEMORY` (`src/core/store/open.ts` `CONNECTION_PRAGMAS`, and the code and lint store opens) and never runs `PRAGMA shrink_memory` (read). A warmed `cezar` daemon holds 5 to 6 connections: `store.sqlite` twice, `code.sqlite` once, `lint.sqlite` two or three times (one per lint pass, `src/core/lint/pass/index.ts`), plus `locks/*.sqlite` (measured). Scanning `store.sqlite` alone adds 16.5 MiB to the glibc heap (measured).
- Four to five per-thread malloc arenas stay resident at 5 to 14 MiB each: 9 to 15 MiB on `squeal`, 27 to 44 MiB on `cezar` (measured). `MALLOC_ARENA_MAX=2` or an idle `malloc_trim` would cap or return them (inferred, not tried).
- `web-tree-sitter`'s WebAssembly memory, 3.6 to 32 MiB, kept for the daemon's life after the first complexity count (`src/core/code/count/parser.ts`) (measured). Not in Wave 16.

## 5. Fixed overhead

- Bare Node 26 plus two worker-thread isolates: about 38 MiB (measured).
- `squeal.mjs` (6.0 MB) holds a few non-ASCII characters, so V8 keeps its source as a two-byte string: one 11.9 MiB mapping in every daemon, plus 18 to 20 MiB of bytecode and shapes (measured). A one-byte source would be about 6 MiB (inferred). On main at 0.1.785 the bundle has 54 non-ASCII bytes (coordinator, `plugins/claude-code/dist/cli/squeal.mjs`).

## Levers, as Wave 16 takes them

| Lever | Expected | Row |
| --- | --- | --- |
| Last-resort GC in the relay thread at idle | -150 to -180 MiB after starts and bursts | 025-54 |
| Hash instead of `#read` and `passPaths` text; intern `#sets` paths | -46 MiB, -30 to -40 MiB | 025-55 |
| Fewer SQLite connections, smaller cache for small stores, idle `shrink_memory` | part of 50 to 150 MiB native on `cezar` | 025-56 |
| One-byte bundle source; `MALLOC_ARENA_MAX` | -6 MiB; up to -30 MiB arenas | 025-57 |
