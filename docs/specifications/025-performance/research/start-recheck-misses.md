# Start recheck misses: why the same 211 test files miss the first lookup at every start

Research for spec 025, row 025-53, 2026-12-11. Brief: `start-recheck-misses-brief.md`. Prior findings: `restart-profile.md` (Q1, candidate 7).

**Answer in one line:** all 211 misses have one cause. A closure taken from the store carries no packages, so its key takes the whole-install segment (`whole:<fingerprint>`). The full run stored their results under the file's own packages segment, so the first lookup misses. The recheck walks each file, the walk returns the packages, and the key then equals the stored one. This is the cause row 026-69 names. Emulating 026-69 (stored closures keyed with their walk's packages) leaves 0 rechecks, takes start-to-`serving` from 11.52 s to 10.48 s (median of 3), and turns the dormant start's 211 unknown files current. No provenance risk was found.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Which files, and why they miss | The same 211 at every restart after the first (`probes/start-recheck-misses/raw/the-211.txt`). One reason for all 211: the key's packages segment is `whole` from the stored closure. The walked key is `scoped`. Environment, runtime segment, list, path order and every path's hash are equal. No `listTrust` failure (all proven), no absent path, no runtime file. | verified by experiment |
| 2 | Why the recheck hits | `unprovenWalks` finds no walk at the first-lookup key (`walkAtK1=false` for all 211), so it walks all 211. The runner's closure carries `packages`, `#dependencySegment` gives the scoped segment, and the key equals the key in `test_file_keys` from the last daemon, where the results are. Not a re-key from another input, not the stat cache, not runtime reconciliation. | verified by experiment, read in source code |
| 3 | Provenance | No result reads current that a walk would make stale. The first-lookup key is stricter than the walked one (the whole install, not the file's packages). The recheck hit comes from a fresh walk. An edit to one of the 211 made it stale and its readers miss, both as shipped and under the emulated fix. Reverting the edit made it current again at its original key. | verified by experiment (one file); inferred beyond it |
| 4 | Overlaps | 211 of 211 are row 026-69's cause. None are row 025-49's: all 211 lists are proven, and 025-49's 53 files are the separate `unresolved` group. After both rows: 0 rechecks; one first-lookup miss stays (`test/checkout/left-under.test.ts`, which has no result at any key because the full run left it unknown). After 025-49 alone: 212 rechecks (the 211 plus the one scoped file among the 53). | verified by experiment (026-69 emulated); inferred for 025-49 |
| 5 | Fix options | Store the walk's packages with the closure (row 026-69). The emulation saved about 0.9 s of baseline work and 1.0 s to `serving` per normal start, and made 211 dormant-start files current. Build that. Alternatives below. | verified by experiment (emulation) |

## Setup

| | |
|---|---|
| Machine | boat.dev sandbox `bx_zaj3eac9`, `default` (4 vCPU, 8 GB), BogoMIPS 6290.54 (family 26, model 2), the same class as `restart-profile.md`. 4 KiB `dd oflag=dsync`, 200 writes in 0.078 s. Quiet: only the probe ran. |
| Squeal | `e5e779a433` (0.1.784; since 0.1.783 only `ci publish` changed in `src/`), the Claude Code bundle built on the sandbox with the probe's dump (`probes/start-recheck-misses/instrument.py`, `miss-dump.ts`; never in `src/`) |
| Project | Squeal's own repository at the same commit, as a fresh one-commit git repository (origin `https://example.invalid/squeal-probe.git`), `pnpm install --frozen-lockfile`, Node 26.13.0, shipped `squeal.config.json` (`baseline.onStart: lookup-only`) |
| Store | one `squeal run --all --wait`: 2,697 s, 9 known failures, 1 unknown file, 2,734 test files |
| Restarts | `restart.sh`, as in `restart-profile`: `squeal stop`, then `node <cli> daemon <root>` detached from the store directory; time to `serving` |

The dump (`SQUEAL_MISS_DUMP`) writes one line per first-lookup miss, giving the key's parts (environment, packages segment and its kind, runtime segment, the list with each path's segment) and whether results and a stored walk exist at that key and at the file's stored key. After the recheck it writes a second line with the parts again and a field-by-field diff. In the dormant lookup it writes one line per miss. Raw groups: `raw/groups.txt`, `raw/runs.txt`.

## Q1, Q2: the 211

Restarts 2 and 3 of series (a) and all three of series (d), no change between restarts (`raw/groups.txt`):

| First-lookup misses | n | Stored list | Packages segment | Results at the first key / the stored key | Walk stored at the first key / the stored key |
|---|---:|---|---|---|---|
| from the store | 211 | proven (`listTrust` `null`) | `whole` | none / yes | no / yes |
| walked before the lookup (row 025-49's group) | 1 | `no-writer-walk` | `whole` | none / none | yes / yes |

| Recheck of the 211 | n |
|---|---:|
| walked (`unprovenWalks`) | 211 |
| hit after the walk | 211 |
| key parts that differ: packages `whole -> scoped` | 211 |
| environment, runtime segment, paths added, removed or rehashed, path order | 0 |
| new key equals the key `test_file_keys` held | 211 |

- **Stable set.** The 211 paths are identical in restarts a-2, a-3 and b-1 to b-3. The first restart after the full run rechecked 209: the other 2 were among its 710 `unresolved` files, walked before the lookup.
- **Which files.** 211 of the 2,734 keyed files. These are the ones whose walk reports packages with no opaque builtin or package, so 001 D3 as amended by 001-105 keys them per file. The other 2,521 key by the whole fingerprint even when walked, so the stored closure gives the same key and they hit. One more scoped file is among the 53 walked files. The 211 spread over `test/scheduler` 30, `test/daemon` 28, `test/runners` 27, `test/code` 17, `test/policy` 13, `test/keys` 12, and 26 more folders; lists hold 2 to 3,405 paths (median 9).
- **Source.** `bootstrap.ts` `baseline` keys a proven stored list with `keys.setClosure({ testFile, paths }, true)`, with no `packages` field. `keying.ts` `#dependencySegment` passes `runner.packages` (undefined) to `DependencyKeys.of`, and `dependencies.ts` returns `whole:${fingerprint}` for `packages === undefined`. `storeClosures` (`revision.ts`) writes only the paths to `test_files`, so the next start is the same.

**Dormant start (b1 shape: fake `.invalid` stack, no machine contacted, three restarts).** `dormantLookup` keys the same stored lists the same way. 211 misses, the same paths, all `whole`, each left `unknown`. 2,470 files are current, and the 53 lists row 025-49 covers stay unindexed and unknown. The dormant lookup never rechecks, so these 211 stay unknown until the wake runs a baseline.

## Q3: provenance

- **Static.** The first-lookup key (`whole:<fingerprint>`) changes when any locked package changes; the scoped key only when the file's own packages' lockfile closure does. A hit at the first key is never looser than a walk's. The recheck's hit is at the key of a walk done in this start. (read in source code, `dependencies.ts`)
- **Edit test, as shipped** (`provenance.sh`, `raw/provenance.txt`). A comment appended to `test/runners/run-summary.test.ts` (one of the 211) with no daemon running, then one restart. The first lookup missed it, the recheck walked it and missed again (no result at the new key), and `squeal status` showed it `Stale ... last passed at other inputs`. After the edit was reverted, the recheck hit at the original key and it read `Current: pass`.
- **Edit test, emulated fix** (`provenance-fix.sh`). The same edit made 4 first-lookup misses. They were the edited file and the 2 test files whose closures read it (`test/ci-shard.test.ts`, `test/version-sensitive.test.ts`), each correctly missing, plus `left-under`. The edited file read stale. After the revert: one miss (`left-under`), no recheck, and the file read current.
- No wrong verdict was found, so nothing was reported as a defect.

## Q4: overlaps

- **Row 026-69 (a stored closure without its packages):** every one of the 211. Its board text counted 53 of 803 misses on 2026-11-30, when other causes were also present; here it is the only cause left.
- **Row 025-49 (lists with runtime-only absent paths):** none of the 211. Its 53 files are walked before the lookup (`unresolved=53`), and one of them keys scoped. If 025-49 lands first, that file keys from its stored list as `whole`, misses, and the recheck walks it: 212 rechecks until 026-69 lands.
- **After both rows:** no recheck walk at a no-change start. The one remaining first-lookup miss, `test/checkout/left-under.test.ts`, has no result at any key because the full run left it unknown, so it is a real miss.

## Q5: fix options

Sandbox medians, 3 restarts each (`raw/runs.txt`):

| Series | Rechecked | Start to `serving` | First lookup to the end of the baseline's lookup work |
|---|---:|---|---|
| (d) as shipped | 211 | 11.52 s (11.23 to 11.64) | 1.41 to 1.54 s |
| (e) emulated 026-69 | 0 | 10.48 s (10.39 to 10.62) | 0.50 to 0.53 s |
| (b) dormant as shipped | | 13.21 s (12.62 to 13.68); 211 misses left unknown | |
| (f) dormant, emulated 026-69 | | 13.08 and 13.28 s; 0 misses, 211 more files current | |

The emulation (`miss-dump.ts` `packagesOf`/`savePackages`) writes, at the end of each baseline, every walked file's `packages` to a side file. With `SQUEAL_PKG_USE=1`, `baseline` and `dormantLookup` add them to the stored closure they key. It stands in for a `test_files` column and is not a design.

| # | Option | Saving here | Risk |
|---|---|---|---|
| A | **Store the walk's `packages` with the list in `test_files`** (row 026-69); key a stored closure with them, and with `whole` when a row has none (rows from before the change) | 0.9 to 1.0 s of the baseline per normal start (the 211 walks and the first of two commits), 211 `test_files` and 211 list-walk rows not rewritten per start; dormant start: 211 files current instead of unknown | The packages must be written by the walk that wrote the list (the same row, the same transaction), or the 011-489 writer rule breaks. `PackageImport` holds a start directory and a package name; the key resolves them through this worktree's lockfile graph (`graph.identities`), so a lockfile change still re-keys (read in source code). Size: 90,461 bytes of JSON for 264 files, about 340 bytes a file. `key-format.test.ts` and the store schema need checking. |
| B | Store the computed packages segment (a hash) instead of the packages | the same | Rejected: the segment hashes identities resolved at the walk, so a later lockfile change to a per-file package would leave a stored segment unchanged, and the key would read current. That is a false pass (inferred from `dependencies.ts`). |
| C | Derive the packages at start from the stored walk (`test_file_imports`) | the same, with no new column | Not possible as stored. A walk entry (`WalkEntry`, `stored-affected.ts`) is a file and its resolved worktree-relative targets. It holds no package names and no builtins, and opacity needs the builtins (read in source code). |
| D | Keep the recheck | none | 1 s per start; 211 unknown after every dormant start |

**Build A (row 026-69).** Land it with or right after 025-49, since 025-49 alone adds one recheck.

## Open questions

- The name of the one scoped file among 025-49's 53. The dump counted it but did not name it.
- The emulation reused packages from this worktree's own walks only. Packages borrowed from another worktree's list are covered by the provenance argument above, not by a run.

## Sources and data

- Code read at `e5e779a433`: `src/core/scheduler/bootstrap.ts` (`baseline`, `dormantLookup`, `deferredStart`), `src/core/scheduler/proven-walks.ts` (`listTrust`, `unprovenWalks`, `storedWalks`), `src/core/scheduler/revision.ts` (`resolveClosures`, `storeClosures`), `src/core/scheduler/keying.ts` (`setClosure`, `#assemble`, `#dependencySegment`), `src/core/keys/key-index.ts` (`setClosure`, `keyOf`), `src/core/keys/dependencies.ts` (`dependencyKeys`), `src/core/types/runner.ts` (`RunnerPackages`, `PackageImport`), `src/core/scheduler/stored-affected.ts` (`WalkEntry`).
- Probes and raw data: `probes/start-recheck-misses/` (README lists each file).
- Sandbox `bx_zaj3eac9`, 03:47 to 05:00 UTC: 73 min of `default`, $0.044 by `boat usage`. Deleted.
