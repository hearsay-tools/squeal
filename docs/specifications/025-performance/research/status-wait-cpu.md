# Why a waiting `squeal status --wait <path>...` burns 30 to 50% of a core

Row 025-47, brief `status-wait-cpu-brief.md`. Researcher, 2026-12-06. Squeal 0.1.759, the committed
`plugins/claude-code/dist/cli/squeal.mjs` (last built in `bc47f8bf8d`), Node 26.13.0, a 16-vCPU host
under other agents' load (load average 2 to 14 during the runs). Probes: `probes/status-wait-cpu/`.

## Answer

Each one-second read of a named wait rebuilds the worktree's full status header once for every
named path that has a test file's name, only to ask whether that path is a test file Squeal does
not run (`selectNamedFiles` → `notRunTestFile` → `unkeyedPath` → `readHeader(store, id, undefined, keys)`).
The header reads every check state of the worktree (about 24,000 rows, joined to `checks` and
sorted through a temp B-tree that spills to disk) and counts them all. That is about 96 ms of SQL
and 175 ms of CPU per path per read. It is 61% of the waiter's busy CPU with 9 paths. For a path
that is already a listed test file, the answer is thrown away (`kindOf` returns `test-file` first).
Build option B below (read only the five listing facts `unkeyedPath` uses) with option A (skip the
question for a listed test file). Prototyped on a copy of the bundle, they bring a 5-test-file wait
from 56% to 2% of a core and a 9-path wait from 53% to 18%, with the same printed output. The
remaining cost of a source path is option C. Nothing a user reads changes except that reads come
about 1.0 s apart instead of 1.6 s, and the waiter's memory falls by half or more.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Where the CPU goes | `readHeader` inside `unkeyedPath`: 11.2 of 18.5 s read CPU (61%) in a 40 s, 9-path wait; 4 full-state reads per read, 95,632 rows, 337 ms SQL per read. No loop without its pause. Socket asks are negligible. | verified by experiment |
| 2 | What makes it heavy | Number of named test-file paths (1 header each; 2 for a new unlisted one) × the worktree's state count (linear, about 3.2 µs of SQL per state). Source paths add the selected files' states read (about 77 ms per read for 1,489 files). The edit wait (3%) and the snapshot (one read) are not the problem. | verified by experiment |
| 3 | Fix options | A, B, C below; B+A first. data_version keying rejected: it moved in 55 of 60 s. | verified by experiment (A, B), inferred (C) |
| 4 | One paragraph | "Answer" above. | |

## Q1. Where the CPU goes

**Live waits on this host (verified by experiment, `/proc` sampled for 3 s, no attach).** Two named
waits (8 and 9 paths, other agents' worktrees) ran at 52% and 49% CPU, RSS 0.67 and 1.08 GB. Each
read about 66 MB/s and wrote about 23 MB/s of file data, nearly all of it `cancelled_write_bytes`:
files written then deleted, SQLite's temp files.

**Reproduction (verified by experiment).** The shared store (1.9 GB) was copied in one backup step
into a scratch clone at a busy worktree's HEAD. That worktree's rows were moved to the clone's id,
with a fake heartbeat and a socket no daemon listens on (`probes/status-wait-cpu/README.md`). A 9-path
wait there (5 source paths, 4 test files; 1,489 test files selected, the files pending) used 63% CPU
over 41.8 s (22.7 s user, 3.7 s sys), max RSS 0.81 GB, and wrote 825 MB (21 MB/s).

CPU profile (`node --cpu-prof`, 40 s; main thread busy 20.6 s), inclusive time:

| Function | ms | Share of `read` |
|---|---|---|
| `read` (one poll, in its store transaction) | 18,481 | 100% |
| `selectNamedFiles` | 16,412 | 89% |
| `notRunTestFile` → `unkeyedPath` → `readHeader` | 11,207 | 61% |
| `readersOf` (stored closures and walks; most of it the first read) | 5,019 | 27% |
| `readSelected` (the selected files' states) | 1,726 | 9% |
| `buildSnapshotWithReads`, `unseenEdits`, `judgeWait`, `pauseOnlyIds`, `holdOfWait`, asks | < 300 together | < 2% |

Top self time: SQLite's `all` 11.3 s, GC 1.9 s, `countStates` 1.2 s (the header's counting).

SQL per read, from a copy of the bundle with `get`/`all` timed by statement (`patch-sql-timing.mjs`,
25 reads in 41 s):

| Calls/read | Rows/read | ms/read | Statement |
|---|---|---|---|
| 4.0 | 95,632 | 337 | `known_states JOIN checks WHERE worktree_id = ? ORDER BY c.project, c.test_path, c.kind, c.full_name` (whole worktree) |
| 1.0 | 11,891 | 50 | the same join for the selected files (`readSelected`) |
| 5.0 | 2,500 | 6 | `test_file_keys` by file chunks (`writerKeys`) |
| 1.1 | 2,966 | 4 | `test_file_keys WHERE worktree_id = ?` |
| once | 5,433 | 150 warm / 2,167 cold | `test_files` (the stored closures; again when the closure marker moves) |

A caller stack on the first statement (`SQL_STACK_MATCH`) gave one caller for all 20 sampled calls:
`readHeader < unkeyedPath < notRunTestFile < notRun < selectNamedFiles < read`. Its plan:
`SEARCH s USING INDEX sqlite_autoindex_known_states_1 (worktree_id=?) | SEARCH c USING INTEGER
PRIMARY KEY | USE TEMP B-TREE FOR ORDER BY`. The temp B-tree is the 21 MB/s of temp-file writes.

**The pause (verified by experiment).** Reads per wait matched wall time ÷ (read time + 1 s) in every
run: 25 reads in 41 s at about 0.6 to 0.9 s per read, 36 in 40 s once reads were cheap. No read ran
without its pause. In a worktree whose daemon never stored its pass (sync pending for all 40 s,
a real daemon), `askDaemon` took 7 ms in all, so the 250 ms `sync-status` polls cost nothing
measurable. **Disk per read (read in source code; cost verified):** `unseenEdits` hashes a named file
only when its stat differs from the recorded one, about 1 ms per read for 9 files. `readPolicy`
reads the config once per read (11 ms in 40 s).

## Q2. What makes it heavy

| Wait (30 to 40 s, scratch clone, files pending) | CPU | Reads | Header reads/read | Max RSS |
|---|---|---|---|---|
| 1 listed test file | 18% | 29 | 1 | 0.26 GB |
| 4 listed test files | 46% | 22 | 4 | 0.39 GB |
| 4 listed + 1 new unlisted test file | 56% | 19 | 6 | 0.39 GB |
| 9 paths (5 source, 4 test files) | 53% | 25 | 4 | 1.25 GB |
| 1 source path (1,482 files selected) | 22 to 25% | 29 | 0 | 0.56 GB |
| edit wait, no path | 3% | | 1 at start (kept by the states marker) | |
| snapshot, 9 paths (one read) | 3.3 to 3.5 s wall | 1 | 4 | 0.57 GB |
| own worktree, nothing listed, sync pending | 9% | | (0 states) | 0.54 GB |

All verified by experiment. A new test file costs two headers: `unlistedTestFile` and
`notRunTestFile` each call `unkeyedPath`.

**Store size (verified by experiment, `states-query-scaling.mjs` on the copy).** Only the waiting
worktree's own states count; the index finds them. Best of 3, the whole-worktree statement:
2,209 states 6.6 ms; 13,361 states 59.7 ms; 23,625 to 23,950 states 75 to 80 ms. Without the
`ORDER BY`: 4.9, 33.4 and 49 ms. `results` (1.88 M rows) and `file_hashes` (605 K) are not read per read.

**Wait state (read in source code).** `namedPoll` computes the selection before it judges readiness,
so the header cost is paid on every read in every state: sync pending, files pending, or settling.
Without the daemon's readers (sync pending or unsupported), a source path reads the stored closures.
Those are kept until the closure marker moves, which it did 5 times in 60 s on the shared store
under load (`marker-rate.mjs`, verified by experiment).

## Q3. Fix options

| Option | Change | CPU after (prototype) | What a user could notice |
|---|---|---|---|
| **A** | `selectNamedFiles` asks `notRun(rel)` only when `own.length === 0`. `kindOf` ignores it for a listed file, and `notRunTestFile` has no side effect. One line. | 1 test: 18% → 2%. 4 tests: 46% → 2%. 9 paths: 53% → 18%. RSS 1.25 → 0.54 GB. Temp writes 859 → 132 MB per 40 s. | Same output (diffed, times masked). Reads every 1.1 s, not every 1.6 s. A new test file still costs 2 headers per read. |
| **B** | `unkeyedPath` reads only what it uses, as `headerWith` reads it: `revisions.latest`, `readRefined`, `readInstallWait`, `checkpoints.lastCompletedFull`, `dormantField`, and `keys.length`. No states. | 4 listed + 1 new test file: 56% → 2%. RSS 0.39 → 0.15 GB. Temp writes 877 → 2.6 MB. | Same output, the new file's "not listed" clause included (diffed). Same read spacing gain. |
| **C** | Keep the selected files' states and keys across reads while the worktree's states marker stands (`statesMark`, the pattern `every-state.ts` uses for the edit wait). The header and the reading are still made every read. | Not prototyped. It would save about 50 ms SQL plus decoding per read for a 1,489-file selection, so a 1-source-path wait might fall from 22% to about 10% (inferred). The marker moved 4 times in 60 s on a busy worktree. | Nothing, while the marker triggers are armed. With no trusted marker it reads every time, as now. |
| D (rejected) | Key any of it on `PRAGMA data_version`. | | `data_version` moved in 55 of 60 one-second samples, from heartbeats and other daemons' writes. It would never hit. |
| E (weaker than B) | One header per read instead of one per path. | 4 headers → 1. | |

Lengthening `STATUS_POLL_MS` was not considered: it trades CPU for the wake latency the wait exists for.

**When each piece can be computed (read in source code, rates verified):**
- Once per wait: the named paths' resolution and the policy (now read every read), the stored walks
  (already kept).
- Once per marker move: the stored closures (already, by the closure marker); the selected states and
  keys, by the states marker (option C).
- Per read, cheap single rows: the daemon record, the revision, the refined revision, checkpoints,
  remote facts (option B's read), and `unseenEdits`' stats.

The same pattern sits outside the wait: `listingOutage` (`remote-outage-text.ts:194`, called by
`retry` and the proof) builds a full header for two fields. That is a one-shot command, not a
per-read cost. The header call option B replaces is `retry-unlisted.ts:116`.

## Tests that pin today's behaviour

- `test/verdict/read-moments.test.ts` cases (c), (d), (e) pin the named wait's exact store calls per
  read. Its fixture names `src/a.test.ts`, which `fakeRepo` never writes to disk, so `unkeyedPath`
  returns `missing` before the header (read in source code). That is why the pin never showed a
  `knownStates.list whole` per read. The fix row should add a case whose named test files exist on
  disk and pin that no read calls `knownStates.list whole`.
- The not-run and unlisted kinds and clauses: `test/cli/retry-unlisted.test.ts`,
  `named-unlisted-verdict.test.ts`, `named-pending-discovery.test.ts`, `dormant-unlisted.test.ts`,
  `lease-wait-unlisted.test.ts`, `container-blocked.test.ts`, `selection-paths.test.ts`,
  `status-at-unlisted.test.ts` (found by grep, not run).
- Option C: `test/cli/named-wait-closures.test.ts` and `stored-closures.test.ts` for the marker
  pattern.

## Open questions

- Whether the live waits had the daemon's readers (sync answered) or not. With readers, a source path
  skips the closures. The header cost is the same either way.
- C's real saving needs a prototype. A sustained before/after timing belongs on a boat.dev sandbox
  or the worker row; the numbers here are single runs beside other agents' load.
- The scratch copy left the source worktree's `meta` rows under the source id (refined revision,
  notes). The header cost does not depend on them, but the copy's header differs in those fields.

## Method and sources

- Source read at `7372fad163`: `src/cli/wait/wait.ts`, `wait/named.ts`, `named-selection.ts`,
  `retry-unlisted.ts`, `stored-closures.ts`, `status-stale.ts`, `status-sync.ts`,
  `core/state/header.ts`, `core/store/write-markers.ts`, `core/verdict/reads.ts`, `wait/every-state.ts`.
- Probes in `probes/status-wait-cpu/` (README there). Every run was one waiting CLI at a time against a
  scratch copy. No real daemon was started, stopped or asked, except by the first profile's own wait
  in this worktree. The scratch directory, with the 1.9 GB copy, was deleted after the runs.
