# The fresh-clone first start, before and after row 018-80 (0.1.754 and 0.1.755)

Brief: `tasks/wave-27.md`, "018-80 proof". Researcher task 2845bc61, 2026-12-05, 10:55Z to 11:20Z. Squeal pinned by the released plugin bundles at `squeal--v0.1.754` and `squeal--v0.1.755` (`plugins/claude-code` taken with `git archive` from each tag). The setup repeats `import-shared-closure-proof.md` (row 018-79). Squawk's checkout was only read: its git objects, to clone them. Probes: `probes/import-first-start-proof/`.

## Result

A worktree A at Squawk main commit `cbeda929`, dormant, imports CI's export of that commit into a fresh store. Writer B's lists are already in that store; B's branch deletes the two `*-proof.md` fixtures. The table counts the test files current from the import, per project, out of the files the export holds. "First start" is A's first dormant start, counted once 3 status reads 10 s apart are equal. "After restart" is A stopped and started once more, counted the same way.

| Squeal | setup | read | e2e (114) | server (1,489) | web (460) | contract (39) | root:test:unit (148) | test:unit (8) | api-client (1) | all (2,259) |
|---|---|---|---|---|---|---|---|---|---|---|
| 0.1.754 | 2. `.ai/qa/test-env.json` in A | first start | 0 | 0 | 0 | 39 | 128 | 6 | 1 | **174** |
| | | after restart | 114 | 1,486 | 460 | 39 | 148 | 8 | 1 | 2,256 |
| 0.1.755 | 2. `.ai/qa/test-env.json` in A | first start | 114 | 1,486 | 460 | 39 | 148 | 8 | 1 | **2,256** |
| | | after restart | 114 | 1,486 | 460 | 39 | 148 | 8 | 1 | 2,256 |
| 0.1.755 | 1. no `.ai/qa/test-env.json` in A | first start | 0 | 1,486 | 460 | 39 | 148 | 8 | 1 | **2,142** |
| | | after restart | 0 | 1,486 | 460 | 39 | 148 | 8 | 1 | 2,142 |

Verified by experiment, every cell. Each total equals the `currentFiles` that `squeal status --full --json` gave for the import (`results/*-first.json`, `*-restart.json` hold both).

### Findings

1. **0.1.755 closes the first-start gap** (verified by experiment, 0.1.754 and 0.1.755). On 0.1.754 the first start makes 174 of 2,259 files current, and the restart makes 2,256. The 1,968 others read "content differs", and the 117 `e2e` and `server` files read "closure list differs". This matches the 018-79 proof: 174 at the first start, 2,256 after the restart. On 0.1.755 the first start already reaches 2,256, and the restart changes nothing. The 3 files left are the `server` files whose closure holds `.git` (row 018-75).
2. **How 0.1.755 gets there** (verified by experiment, daemon log `results/s2-0.1.755-daemon-lines.txt`). The dormant listing took 1.1 s. The import landed 12 s later (`imported 39553 results`). 7.9 s after that, the daemon logged `keyed 2092 files with the import's observed entries, 2082 current`. 2,082 plus the 174 keyed before the import gives 2,256. The status read 21 s after start still showed 0 current; the read at 31 s showed 2,256. The log does not say when the re-key began, so 7.9 s is an upper bound on its wall time, not its cost. The worker's measured cost (0.38 to 0.50 s for 2,000 files, `status.md` 2026-12-05) was not re-measured here.
3. **On 0.1.754, `e2e` holds no key at the first start even with the runtime file present** (verified by experiment, `results/s2-0.1.754-first.json`: `e2e` keyed 0 of 121). Status names those 114 files "closure list differs", not a missing key. That is the misnaming row 018-81 fixed. On 0.1.755 all 114 are keyed and current at the first start. This fits the row's note that the import's re-key retries the runtime-file-selected files the start left unkeyed (`status.md` 2026-12-05; inferred, that path was not read).
4. **Without `.ai/qa/test-env.json`, the browser specs stay unkeyed in both reads** (setup 1, verified by experiment). That is 0 of 114. Everything else matches setup 2: 2,142 at the first start and after the restart. This is limit 1 of the 018-79 proof, unchanged, as the spec intends (026 D28.3).
5. **Nothing ran** (verified by experiment, `results/ran.txt`). Each of the three stores holds 39,553 results, all written by the import (`results.worktree_id = import:…`), and an empty `runs` table. A stayed `remoteState: "dormant"`, with 0 running at every read.
6. **During a restart, status briefly reads 0 current** (verified by experiment, both versions, `results/poll-*.log`). About 10 to 20 s after `squeal start`, one read showed `currentFiles: 0`: `noKey` was 2,140 on 0.1.754 and 2,259 on 0.1.755. That read falls between the dormant listing and the lookup that follows it. The next read was back at the final count. This was not asked; it is a side observation for D5.

## The 0.1.755 status lines, setup 1 (no `.ai/qa/test-env.json`)

`squeal status --full`, A's first start, once the counts held (`results/s1-0.1.755-status-full.txt`):

```text
Imported: 2142 of 2259 test files current from CI run 47440609716 on hearsay-tools/squawk at cbeda929 (38533 current results)
  Not current: 3 closure list differs, 114 no local key yet
  Imported files have no coverage record until they run here
```

The same output prints one line per browser spec, 121 of them, such as:

```text
Runtime files: pending policy; classification is unverified
Runtime file conflict: .ai/qa/test-env.json (runner closure is unverified) [e2e:packages/web/e2e/activity.e2e.ts]
```

The plain `squeal status` has no import line (`results/s1-0.1.755-status.txt`), as the human chose ("Plain status: No line").

7. **The browser specs read "no local key yet", but the missing file is not named** (verified by experiment). The brief expected `114 no local key yet (.ai/qa/test-env.json missing)`; the line reads `114 no local key yet`. `--json` carries no `noKeyInputs` field for the import (`results/s1-0.1.755-first.json` and the status JSON).
8. **Why: the daemon never records `missing` for this case** (read in source code at `squeal--v0.1.755`; the stored record verified by experiment):
   - 018-81's status names a path only when this worktree's applied runtime-file record lists a conflict with the reason `missing` or `not a regular file` (`src/core/status/import-missing.ts`, `UNKEYING`).
   - The daemon writes that record from `KeyingState.runtimeApplication` (`src/core/scheduler/keying.ts`). That method calls `classify` with `regularOnly` set only for a file that holds a tentative key. `regularFileReason`, which gives `missing`, runs only under `regularOnly` (`src/core/keys/runtime-files.ts`).
   - A browser spec whose runtime file is absent never gets a tentative key, so its reason falls through to `runner closure is unverified`.
   - The store holds that reason for all 121 `e2e` files in setup 1. In setup 2 it holds it for the 7 listed files the export lacks (`results/ran.txt`).
   - The 018-81 test (`test/status/import-missing-key.test.ts`, "names each missing runtime file once per import") writes a record with `reason: "missing"` itself, so it does not exercise the daemon's writer.
   - The `missing` path is reachable only when a file held a tentative key and then lost its runtime file (row 018-80 repair R1's case).

## What limits the result

- The setups, the plugin source, the pool and the one importer order are the 018-79 proof's (its limits 3 and 4). Only setups 1 and 2 were run, not setup 3 (the older base, C).
- Since 018-79, Squawk's `origin/main` on GitHub moved to `0e9fec79`. A and B were made from `cbeda929` as before, and the import id is the same (`2f1b05aa66f82b8f`), so the export is the same.
- The count is taken when 3 reads 10 s apart are equal. A change slower than that would be missed. None was seen in the 30 s past each count.
- The load was 5.4 to 12.5 on 16 CPUs, read before each step (`results/poll-*.log`).

## Open questions

1. Should the daemon record `missing` for a runtime-file-selected file whose runtime file is absent and which has no key, so that 018-81's status names `.ai/qa/test-env.json`? Today `regularFileReason` runs only for a tentative key. Not determined: whether `runner closure is unverified` is the intended reason there is a 026 D28.3 question. This proof did not decide it.
2. The momentary 0 during a restart (finding 6): status reads a dormant worktree's files as having no key until the lookup lands. Whether D5 should mark that window (as "keys pending") is open.

## Sources

- Squeal at `squeal--v0.1.754` and `squeal--v0.1.755`: `src/core/status/import-missing.ts`, `src/core/status/import-lines.ts`, `src/core/scheduler/keying.ts` (`runtimeApplication`, `writeRuntimeApplications`), `src/core/keys/runtime-files.ts` (`classify`, `regularFileReason`), `test/status/import-missing-key.test.ts`.
- `research/import-shared-closure-proof.md` and `probes/import-shared-closure-proof/`; `status.md` 2026-12-05 lines; `tasks/wave-27.md`.
- Squawk export `refs/squeal/cbeda929d7d4138c12a8f7408503abcbcc47d866` on `https://github.com/hearsay-tools/squawk`, CI run 47440609716.
- Probes: `probes/import-first-start-proof/` (`env.sh`, `cycle.sh`, `count.mjs`, `store.mjs`, `ran.mjs`, `results/`).
