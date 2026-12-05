# Row 011-487 W1 notes: what the trust rule costs at start, and the deferred runner

Worker c582570b, 2026-12-05. Code: `9b49d28540` (the rule), `8d0f07a559`, `61e33ac79c` (deferred test). Spec 011 C3 as amended 2026-12-05; `../wave-149.md` W1.

## 1. Walks at a lookup-only start, today and under the rule (Squawk, read-only)

### Method (`squawk-hits.ts`, output `squawk-hits-2026-12-05T1056Z.json`)

Read only: Squawk's store with `node:sqlite` `readOnly: true`, each worktree's `squeal.config.json`, `stat()` of paths in each worktree root, and git objects (`git worktree list`, `ls-tree`). Nothing ran in a worktree; no daemon was started or stopped.

For every keyed file (`test_file_keys.key` not null) of every worktree with a HEAD:

1. **The key the start computes today.** Squeal's own `assembleClosure` (the shared `test_files` list, the worktree's declared `inputs` over its stat-cache paths, the shared `observed.<project>` entries) and `keyOver` (`transfer-rekey.ts`), with the worktree's environment hash (`worktree_environment_hashes`) and its stat-cache hashes (`file_hashes`, through `commitSegments`), dependency and runtime segments empty (`NO_PARTS`).
2. **Validation.** The same computation over a list the worktree wrote itself must give the key it holds: **2,191 of 2,321 (94.4 %)** reproduce. The 130 that do not are a dependency or runtime segment, observed modules or glob listings the probe leaves out; for borrowed lists the same error rate is assumed.
3. **Hit today:** the store holds a result at that key (`results.key`).
4. **Absent:** no file on disk in that worktree (stat-cache path or `stat()`), not "not in the HEAD tree". Of 1,998,328 listed-path occurrences absent from the HEAD tree, **4,325 (0.2 %)** exist on disk (ignored or untracked) and are counted present.
5. **Walked today** (row 023-46): a miss with an absent listed path (snapshot path aside), or a miss with no walk stored at its key. A hit is never walked.
6. **Walked under the rule:** a list the rule does not prove (an absent listed path and the writer's walk names an absent target, or no writer walk found), hit or miss; and a proven miss with no walk at its key.

12 worktrees (9,869 keyed files, 1,949 to 1,990 commits behind main) hold no `worktree_environment_hashes` row, so no start key can be computed: left out. 25 worktrees, 55,962 keyed files are counted.

### How the first report's numbers were counted, and why they were wrong

"4,921 today" and "19,921 under the new rule" (`squawk-rule.mjs`, not kept) used the key each worktree **holds** (`test_file_keys`) as the start key, and "absent" = not in the HEAD tree. The held key is the daemon's own walk's key in most files, not the key over the borrowed list, so a hit there is not a hit at start: today's misses were undercounted (4,921 against 16,201) and every unproven file was counted as added. Superseded by the table below.

### The split (25 worktrees, 55,962 keyed files)

| class (the rule's verdict) | hit at start today | miss at start today |
|---|---|---|
| proven | 38,646 not walked, both rules | 5,685 walked both; **826 walked today, not under the rule** (writer's walk proves the list, a walk sits at the key); 198 walked neither |
| Vitest, resolved target absent | **447 refused hits: walked, new** | 8,904 walked both |
| Vitest, no writer walk | **54 refused hits: walked, new** | 745 walked both |
| node:test, no writer walk | **416 refused hits: walked, new** | 41 walked both |
| written by an import | 0 | 0 |

- Walks at the next lookup-only start, summed over the 25 worktrees: **16,201 today, 16,292 under the rule (+91)** = 917 refused hits − 826 proven misses no longer walked.
- A miss adds nothing, as expected: every unproven miss is walked today too.
- The 917 refused hits are the exposure: a hit whose list the rule cannot prove. 447 have a resolved target absent here (the reproduced false-pass shape); 470 have no writer walk (node:test stores none; 54 Vitest lists whose writer's key moved without a walk).
- node:test: a walked node:test file's list is its own after the walk but still names absent candidates and has no walk, so its 14 to 21 files per worktree are walked at **every** lookup-only start (option A, decided 2026-12-05).

### Per start

Walk time assumed: **about 12 ms of wall time per file on 4 vCPUs** (`../../../023-results-at-commit/tasks/023-46-notes.md`: 25 s for 2,105 files, `023-40-measure.md`). Reading the writers' walks adds about 0.16 ms per list naming an absent path (6.2 s for 38,735 decodes in the first count).

| worktree | commits behind main | walked today | under the rule | added | refused hits by class |
|---|---|---|---|---|---|
| `897dda7e` (at main `0e9fec79d4`) | 0 | 154 | 181 | **+27, about 0.3 s** | node:test 16, Vitest target absent 10, Vitest no walk 1 |
| `c097bb38` | 23 | 930 | 1,016 | **+86, about 1.0 s** | Vitest target absent 63, node:test 21, Vitest no walk 2 |
| `b7555ac0` | 1 | 1,361 | 1,393 | +32 (40 refused, 8 no longer walked) | Vitest no walk 19, node:test 14, Vitest target absent 7 |
| `14d4e178` (at main, stale lists) | 0 | 967 | 185 | **−782** (801 proven misses no longer walked) | 19 |

Nine worktrees at main add 26 to 29 walks each (`14d4e178` aside); four 1 to 3 behind add 12 to 32; nine 9 to 41 behind add 38 to 86; the two 889 behind add 11.

## 2. Files a deferred runner's start keeps (`keepDeferred`)

They are keyed through the walk, not through the rule, and need no fix. `keepDeferred` (`bootstrap.ts`) keeps a deferred runner's stored files with their stored lists and **no key**. The runner opens at an explicit request: the composite's start-time `environment` and `testFiles` calls missed the shut member (`composite-gate.ts`, `RunnerGate.missed`), so its projects come back `recreated` from the recheck (`CompositeGate.recheck`), and `fetchRunnerPart` (`refinement.ts`, the pick of every ledger file of a recreated project) walks every such file whatever closure it holds, before any key from the stored list. `test/scheduler/borrowed-list-deferred.test.ts` pins it: A's stored list is replaced by one another worktree wrote, naming a path absent here; at the restart A is unkeyed and not current; the Vitest request walks A and B, and A's list becomes this worktree's without the absent path.

A later change that stops walking kept files at the open must apply `listTrust` there; that test then fails on its `[A, B]` walk count first.

## Benchmark (process step 6c), 2026-12-05

`bench/boat-run.sh --ref squeal--v0.1.755 --ref . --cells @worktrees` on one boat.dev sandbox (AMD EPYC, 4 vCPU, Node v24.22.1), three runs of each version, cells alternated: `bench/results/2026-12-05-0.1.755-vs-0.1.756-default-AMD-EPYC/`. The newer side is the first candidate (`e0f560cd07`, working label 0.1.756, built before 0.1.756 was taken by row 011-488); the B1 repair since then adds only one `stat` for a listed path the stat cache has not hashed.

- Correctness PASS in every cell. Scores: `ref` 93 → 94, `wt-3` 85 → 84, `wt-6` 80 → 80, every change marked noise (ranges overlap). No cell 15 points lower, so no pair re-run.
- Other worktrees' start on the shared store (`phases.startOthers[].settle`, summed per run): `wt-3` 2.6, 3.7, 3.7 s against 3.8, 3.7, 3.7 s; `wt-6` 5.8, 5.4, 5.3 s against 5.3, 6.5, 5.4 s. The settle times step with the bench's ~1.1 s polls, and each version has one run with a 4-poll first start. `cmd.start.others.max`: 263 to 278 ms (`wt-3`) and 296 to 377 ms (`wt-6`) on both. As expected, every bench worktree sits at one commit, so no list names an absent path and the rule reads no walk: the bench cannot show the Squawk walks (+27 to +86 per start); that cost is the read-only count above.
