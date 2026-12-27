# A large, long-used store: the Rust core beside stable (032-1031, 032-1037)

Measured on 2026-12-27, on GitHub's `ubuntu-24.04` machines with 7.8 GB for the
cell, by `bench/run-all.mjs` with temporary log lines. One run for each figure.
The project: 2,550 Vitest files with 45,900 checks. The store: 91 worktrees,
5 GB, filled by the stable release, then given a history by `used-store.mjs`.
The goal is at most 1.1 times stable.

The harness marks both legs of the large cells as failed, because their control
with plain Vitest is missing. No result was wrong or late on either side.

## Figures

Medians of 18 edits (result) and 8 edits (message), in seconds, result / message.
"Listing repair" is ba6e08b64c. Rust stands before stable of the same run.

| Case | without 1031 (52046376058) | with 1031 (52052152958) | with the listing repair (52076056406) |
|---|---|---|---|
| large, one worktree | 5.55 / 4.02, stable 4.88 / 3.16 | 4.34 / 3.25, stable 3.75 / 2.29 | 3.82 / 3.22, stable 4.50 / 2.85 |
| large and young, one | 5.94 / 3.87, stable 4.96 / 2.23 | not run | not run |
| large, two: first | cut off by the job limit | 7.46 / 3.59, stable 5.85 / 3.03 | 10.66 / 4.89, stable 6.52 / 3.32 |
| large, two: second | cut off by the job limit | 9.42 / 4.46, stable 5.68 / 3.17 | 8.97 / 4.29, stable 6.15 / 3.42 |
| small, first | 1.10 / 1.06, stable 1.61 / 1.20 | 1.14 / 1.10, stable 1.68 / 1.23 | 1.09 / 1.06, stable 1.61 / 1.19 |
| small, second | 1.24 / 1.13, stable 1.70 / 1.23 | 1.50 / 1.23, stable 2.26 / 1.32 | 1.23 / 1.13, stable 1.67 / 1.22 |

All 18 edits together, large store, one worktree: 168 s against 98 s (1.71), then
120 against 80 (1.50), then 97 against 84 (1.15). Stable's own median moved by
20 % between runs, so the sum says more than the median.

Two worktrees, all 18 edits: with 1031 199 s against 116 (1.72) and 225 against
125 (1.80); with the listing repair 208 against 143 (1.45) and, without one edit
that waited 110 s for a lock of stable, 250 against 162 (1.54).

## Causes

| Cause | What it cost | State | Danger for a wrong "current" |
|---|---|---|---|
| After a new read, each save compared all files | see 1031's commits | repaired, 50a4ce02d5 | a file that moved is left out; pinned by tests |
| A whole new listing after each group of tests | about 0.8 s for each group; 6 s of 14 s in an edit of 25 tests | repaired, ba6e08b64c | a read that is new is taken as known; pinned by tests |
| New reads of the other worktree list everything again here | 15 of 36 edits: 1.90 times stable; the other 21: 1.14 | cause known, not built | see below |
| Each edit withdraws all keys and writes them back, 145,000 rows for each save | about 0.2 s and 0.34 s before the first test starts | built, e0b3d516dc; figures on the large store follow | an edit that does not find a test leaves its old pass; pinned by tests |
| New keys for each edit | 0.33 s | not examined | high: this makes the keys |
| Results are saved for one group after the other | 0.05 to 0.3 s each | not examined | not known yet |

### The listing after each group

The engine listed and keyed everything again if the record of a test's reads had
grown and one read was not in the walk. The key is made of both. Stable leaves
out of its record what the walk names. So the first run of each test on a store
of stable grew the record by names that its key had already.

Count on the large store: 52 such listings (38 in 18 single edits, 14 in the
broad one), and 0 after the repair. In the edits that break a test there was
none before either: each case failed before it read its data files.

Proof on a real project of 30 Vitest files: after three edits without a listing,
a new daemon that lists everything made the same 30 keys and ran nothing.

A read that is really new still asks for a listing: at the first run of a test
in a store without records, and for a folder or a file that was only read before
and is loaded now.

### New reads of the other worktree

Two worktrees share the record of what tests read. When a run in one of them
adds names, the other one (`merge_shared`) lists and keys everything again and
saves the list, also when its own walks have those names already. The save of
that run has also withdrawn the key of the test in the other worktree, so that
one has to write it back. In the run above this came 52 times inside 15 of the
36 single edits, up to 8 times in one edit. Reading the record alone took 44 s
of their 278 s (0.6 to 1.1 s each time). It is a comparison of edits, not a
proof with the cause removed: some of the 15 are slow for other reasons too.
By the code it ends for a test after its first run on the store; the measurement
follows. Row 032-1050, after stable (decision of 2026-12-27).

Proposal, in two parts:

1. Engine: a name that this worktree's own walk of the test has, or that was
   recorded before, is not new, as `walked` in `learn.rs` says already for the
   worktree's own runs. Anything else asks for a listing as before: a folder, a
   module from outside, a startup read, a file that was only read and is loaded
   now, a test without an import graph.
2. Store: the save of a run also withdraws the key of the same test in the other
   worktrees, and today the new listing there writes it back. Without a listing
   the other worktree writes back the key it has, for these tests only, after
   the check of part 1. The withdrawal and the format stay as they are. After a
   stop between the two the key is missing and is made again.

Part 2 touches what makes an old pass current in another worktree. Forced tests
before the build: another branch in the second worktree, where the name is not
in its walk; an edit there meanwhile; a stop between the withdrawal and the
write-back; each compared with the plain runner.

## Repairs that are told late (window of 1031)

A repaired failure is held back until the store has the test's new key. 2,000
Vitest files, a second worktree that runs its whole suite with new reads, run
52073752875: held back 16 times with 1031 and 23 times without. The longest
time that a finished repair was not told: 13.8 s with, 16.9 s without. A new
failure: 8.2 s with, 4.5 s without. Each message came. Test:
`a_repair_that_waits_for_a_new_key_is_told_afterwards` (8b273c4744).

Notes for the next one who measures this:

- node:test records only the modules that a test loads, not the files that it
  reads with `fs`. A project of node:test files shows no growth. Use Vitest.
- An `import()` with a computed name in a node:test file leaves its walk without
  an import graph. Then each growth asks for a listing, also with the repair.

## The first start after the switch (032-1037)

Same store, run 52072078064, without a profiler. "Cold": nothing of the store is
in the memory of the machine.

| Part of the start | cold | warm |
|---|---|---|
| All, until the first message | 12.9 s | 5.2 to 5.3 s |
| Copy of stable's proofs | 7.95 s (1.8 s CPU, 228 MB read) | 1.04 s |
| - of it: the rows of the checks | 7.2 s | 0.27 s |
| - of it: the records of the whole worktree | 0.17 s | 0.14 s |
| Reading what was recorded | 1.2 s | 0.6 s |
| Engine | 1.25 s (0.19 s CPU) | not split |
| Rest | about 2.5 s | about 2.3 s |

A second worktree: 2.4 to 2.5 s, of it 1.4 s engine and 0.6 s reading.

- The records of the whole worktree are not the cause: reading them once would
  save less than 0.2 s.
- The cold start waits about 6 s for the disk. Four threads that read the pages
  before the copy would save about that much (an estimate, not built), once for
  each store and only on a cold disk. Decision of 2026-12-27: after stable.
- Part B (cd4f3e917b) says before the copy: "squeal: taking over the results of
  the stable release for <worktree>, once for this worktree; this can take some
  seconds". `squeal start` then waits as long as the copy moves.
- Its tests, in `squeal-cli/tests/lifecycle/slow_copy.rs`:
  `a_start_says_that_it_copies_and_waits_as_long_as_the_copy_moves`,
  `the_line_comes_before_the_copy_and_only_once_for_a_worktree`,
  `a_first_start_without_the_stable_release_says_nothing_of_a_copy`.
