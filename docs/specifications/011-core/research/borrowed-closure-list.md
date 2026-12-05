# A worktree keyed by another branch's closure list (row 011-487, wave 149 R1)

Brief: `tasks/wave-149.md`, R1. Researcher task 9aebf644, 2026-12-05, 09:28Z to 09:45Z. Squeal source at `0752807f0e` (this branch). Probes: `probes/borrowed-closure-list/` (README there).

## Verdict

**Proven, for one shape; not proven for the two shapes the brief named.**

- **Proven (verified by experiment).** When the borrowed list names a path that is absent in this worktree, the key leaves that path out. If a result is stored at that shorter key, the start's lookup hits it and never walks the file. In the probe, A's own earlier pass (stored while `src/x` had no file) was taken at start after `src/x.ts` existed. A's `test/t.test.ts` then stayed `pass`, current, at the same key, through an edit to `src/x.ts` that makes Vitest fail it. The same happens under a dormant start. With `src/x.ts` already failing at start, the hit is a false pass with no edit at all (case 3d).
- **Not proven (verified by experiment).** If B deletes the import (case 1), the file B's list covers differs here. If B moves it (case 2: `T` unchanged, `src/h.ts` changed), the same holds. Either way the key over B's list misses. A lookup-only start then walks the file in its recheck and keys it from its own list. A dormant start leaves the file unknown until a wake, and the wake's baseline walks it. The brief's own expectation does not happen: an edit to the deleted import's path makes the file stale and runs it.

This is not the approved neighbour `stale-closure-while-shut` (verified by experiment): the list the false pass rides on is the other worktree's (`test_files.updated_by` is B in every snapshot of cases 3 to 3d), not a pre-edit list of A's own.

## Questions

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Can a worktree that starts from another branch's list hold a file current while a path its imports read is edited? | Yes, when the borrowed list names a path absent here and a result sits at the shorter key (cases 3, 3d, dormant 2) | verified by experiment |
| 2 | B deletes an import of `T` | No: miss, walked at a lookup-only start; unknown until the wake under a dormant start | verified by experiment (cases 1, dormant 1) |
| 3 | B moves it, `T` unchanged | No: `src/h.ts` differs, so the key misses and `T` is walked | verified by experiment (case 2) |
| 4 | Where can a result at A's borrowed key come from? | Only from a key that omits the absent paths. Built: A's own run from before the target existed. Others below | experiment for one source, inferred for the rest |
| 5 | The window | From the start until something walks `T`; listed below | verified by experiment |
| 6 | What prevents it in cases 1 and 2 | The key covers every present path's bytes; any difference misses; a miss is walked | verified by experiment, read in source code |
| 7 | Where results at the 39 `server` keys came from | Not determined, because worktree row `a642c3a8b5295c19` holds no `test_file_keys` row now (09:34Z) | read in the Squawk store |

## Findings

### The mechanism (read in source code, `0752807f0e`)

1. **The start's keys.** `baseline` (`bootstrap.ts:158-161`) and `dormantLookup` (`bootstrap.ts:384-389`) key every listed file from `store.testFiles.get(ref)`: one row per project and path, written by whichever worktree walked last.
2. **The key leaves out absent paths.** Spec 011 C3 says "A path with no file stays in the closure and the reverse index and enters no key (task 011-158)". B's list `[src/x.js, test/t.test.ts, ...]` keyed in A, where `src/x.js` has no file, gives the key over `test/t.test.ts` alone. A's earlier walk with no `src/x` gave that same key. Its list held all 15 absent candidates (`src/x.ts`, `src/x.js`, ...), and none of them entered the key.
3. **A hit is never walked.** `bootstrap.ts:40-41` says "A hit is safe with another worktree's closure list: equal contents import the same files (B1)". Only misses are rechecked (`bootstrap.ts:202`, `unprovenWalks`). Row 023-46 found that an equal key proves only the list's present paths (`proven-walks.ts:19-34`, review wave-23-third B2) and applied that only to misses. A hit still trusts the borrowed list in full.
4. **An edit to a path no list names reaches nothing.** `src/x.ts` is in no closure here, so the reverse index returns no file. The stored-graph `affected` (spec 021 D21.3, `graphAffected`, `stored-affected.ts:136-168`) answers with no file and never asks the runner. It does so when every change is a content change, no environment input changed and every listed file has a closure; a borrowed closure counts. The probe recorded 0 `affected` calls to the runner (case 3). Under a dormant start the edit wakes the remote, because it is a code file outside every closure. The wake's baseline hits the same key again and walks nothing: the runner calls were `environment` and `testFiles` only (dormant 2).

### Experiment results

Command and output: `probes/borrowed-closure-list/result.txt` (8 of 8 passed, 9.5 s, load 1.2 on 16 CPUs). Records: `evidence.jsonl`, `evidence-dormant.jsonl`. Keys are shortened to 8 characters.

| case | A at start: key, state, walks of `T` | after the edit in A | Vitest on A's tree |
|---|---|---|---|
| 1 delete (B's `T` drops `import ../src/x.ts`) | `9c1321ce` (A's own earlier key), pass, current; 1 walk | `x = 2`: new key `7ff92ad2`, fail, current; ran | — |
| 2 move (`T` same; B's `h.ts` stops re-exporting `x.ts`) | `04ea24cb` (own), pass, current; 1 walk | new key `327b6ae6`, fail; ran | — |
| 3 absent (B has `src/x.js`, main later `src/x.ts`; `T` imports `../src/x` with a fallback) | `b4868d2c` = K0, A's run with no `src/x`; pass, current; 0 walks | `x = 2`: still K0, pass, current; 0 walks, 0 runner `affected`, 0 runs; a full-suite request after it runs nothing | **fails** (`expected 2 to be 1`) |
| 3b as 3, the same batch also adds `src/y.ts` | K0, pass, current; 0 walks | runner `affected` asked once; walked; new key `9158e59a`; fail | — |
| 3c as 3, static `import ../src/x` (A's earlier run failed to load) | K0 `e55c2d81`, file check fail, current; 0 walks | still K0, fail, current | **passes** (a false fail held) |
| 3d as 3, main's `src/x.ts` holds `x = 2` already | K0, pass, current; 0 walks | (no edit) | **fails** (a false pass at start) |
| dormant 1 delete | B's list, key `5dfcf6df`, unknown; no runner call | wake 1: `closure` 1, `affected` 1, `run` 1; own list, current | — |
| dormant 2 absent | K0 `5dfcf6df`, current; no runner call | wake 1: `environment` 1, `testFiles` 1, no `closure`, no `run`; still K0, current | — (fake runner) |

The dormant cases use the scheduler tests' fake runner. Its closures are the imports each side declares, and its runs pass whatever the bytes. Keying, the store and the scheduler are real. The ground truth for the absent shape comes from the real-Vitest cases.

### Q4. Sources of a result at the borrowed key

A key over B's list with A's bytes equals a key some walk stored only if that walk's present paths and bytes match the borrowed list's present paths here. When every path of B's list exists here, they match only if B's walk would equal A's own. Resolution inputs are in the list: candidates for unresolved imports, and since row 023-14 the manifests a resolution reads. So the gap needs a path that is absent here (inferred from C3 and `proven-walks.ts`; cases 1 and 2 agree).

- **This worktree's own earlier run while the target was absent**: built (cases 3, 3c, 3d). A test that passes without the file (an optional `import()` with a fallback) gives a false pass. One that fails without it gives a held false fail.
- **A third worktree in that state, inherited**: inferred, the same key. An inherited fail is unconfirmed and would be run locally, after the recheck walks it (C4 step 3). An inherited pass would be taken as in case 3.
- **The CI import**: inferred not a source. 0.1.754 (row 018-79) adopts only when the list it compares against holds every exported path. CI's list at A's commit holds `src/x.ts`; the borrowed list does not, so it is refused. `import-shared-closure-proof.md` setup 3 shows that refusal: 559 `server` files, "list lacks an exported input".
- **A remote lane run**: inferred the same as an own run. Results are stored at the key the file holds (`record-tier.ts`, `storeKey`), so a run at K0 stores at K0.
- **Observed entries** only add paths (merged, never pruned, C3). No run here ever loaded `src/x.ts`, so none was observed (inferred).

### Q5. The window

From the start (lookup-only or dormant) until one of these walks the file:

- an edit to a path in the borrowed list (the reverse index re-resolves, `refinement.ts:209`);
- a revision with an add, a delete, a `.snap` or an environment change, where the runner's `affected` reaches the file (case 3b);
- an edit to the file itself.

These do not end it (verified by experiment): an edit to the absent path's real counterpart, a full-suite request (case 3), a dormant wake by that edit (dormant 2). With no such event, the window has no end.

### Q7. The Squawk store (read only, 09:34Z to 09:39Z)

- Worktree `93a1b1e0` (row `a642c3a8b5295c19`) holds no `test_file_keys` row, so the 39 keys cannot be read again. `test_file_keys` keeps a key without the list it was computed from (`import-shared-closure` probe README). Whether those keys were borrowed-list hits or misses is not determined. `import-shared-closure-proof.md` shows the CI import refused files in that shape.
- **Live store, 40 worktrees** (`squawk-keys-2026-12-05T0935Z.json`):
  - 57,476 of 59,195 keys sit beside a shared row another worktree wrote. That counts rows rewritten after the key was computed; a running daemon keys from its own memory.
  - 50,859 of those keys have results. The worker that stored the first one was: a third worktree's run 36,905, an import 8,750, the worktree's own run 3,825, the list writer's run 1,379.
- **30 worktrees with a known HEAD** (`squawk-absent-2026-12-05T0936Z.json`): 40,332 of 49,661 keyed files have a shared list naming a path absent at that commit, other than the default snapshot. It counts committed files only, so it is an estimate. 36,432 of those have a result at the held key. The first precondition of the proven shape is therefore common. The second, a result stored while the target was absent, was not counted.

## Fix options

Measured costs used below. One walk per test file costs about 25 s of a 31 s start for 2,105 files on 4 vCPUs (`023-40-measure.md`, quoted in `../../023-results-at-commit/tasks/023-46-notes.md`). The first runner `affected` after a reopen takes 9 s on Squeal and 23 to 25 s on cezar (`stored-affected.ts` header, from `../../021-remote-store-and-execution/tasks/021-30-notes.md`). Squawk's store holds 3,429 lists, 82 MB, 23.9 KB on average (read 09:39Z).

| option | closes | runs | start time | CI-import reuse (server, setup 3: 927 of 1,489) | other cost |
|---|---|---|---|---|---|
| (a) key only from this worktree's own walk | all shapes | none added (inferred) | lookup-only: walks every file another worktree last wrote, about 96% in Squawk (47,838 of 49,661), so about the 25 s per start (inferred from 023-40); dormant: no key without a runner, so every such file stays unknown until the wake | up to 1,486 (setups 1 and 2, where the list was right; inferred) | dormant adoption at start lost (D28.3) |
| (a') as (a), with each worktree's own lists stored | all shapes for a worktree that walked before (case 3: A's own list names `src/x.ts`); a new worktree still borrows | none added | no walk for a known file | as (a) once walked | about 23.9 KB × 51,934 keyed files ≈ 1.2 GB in Squawk unless lists are shared by content (inferred) |
| (b) walk borrowed files at start | all shapes | none added | as (a) at a lookup-only start; a dormant start needs the runner host (23 to 25 s cold on cezar) | as (a) | contradicts the no-runner dormant start (026 D28.3) |
| (c) borrowed list provisional until walked: stored-graph `affected` refused while one exists, provisional files walked in the background | the edit window (case 3b shows the runner's `affected` ends it); not the hit at start (3d) until the background walk | none added | none at start; the background walk about 25 s CPU on Squawk's scale (inferred) | as (a) after the walk | every edit until then pays the runner's `affected` (9 s / 23 to 25 s cold), losing D21.3 |
| (d) found here: treat a hit as a miss when the borrowed list names a path absent here that the writer's walk resolved (a target in the walk stored at the writer's key, `test_file_imports`) | case 3 shape (B resolved `src/x.js`); cases 1 and 2 are already misses | none added | walks only such files at a lookup-only start; dormant: such files stay unknown until the wake | unchanged | count in Squawk not measured (needs decoding stored walks); applying 023-46's plain `unresolvedHere` to hits instead would walk about 81% of keyed files in Squawk (40,332 of 49,661), about (b)'s cost |

Recommendation for Squeal: (d), the narrow rule. It closes the shape that was proven, keeps the dormant start free of the runner, and walks only files whose borrowed list names a target this tree lacks. Its claim that no other shape remains is inferred, not proven. Option (c)'s refusal of the stored graph covers anything (d) misses, at D21.3's cost.

## Open questions

1. How often does Squawk hold a result at a key that leaves out a resolved target? It needs the writer's stored walk decoded per file; not done.
2. Does (d) leave a shape open? The argument that a hit with no absent resolved target is B1-safe relies on resolution inputs being in the list (row 023-14). Aliases, `tsconfig` paths and conditions outside the environment hash were not tested.
3. Should the delivery lines (C5 `closureTrust`) and `squeal why` say "closure not walked here" for a file keyed from a borrowed list? In case 3, `closureTrust` already refuses B's list, because B's key differs; read, not tested.

## Sources

- Source at `0752807f0e`: `src/core/scheduler/bootstrap.ts`, `refinement.ts`, `proven-walks.ts`, `stored-affected.ts`, `record-tier.ts`, `revision.ts`; `src/core/delivery/closure.ts`.
- Spec 011 C3 (closure, keys), C5 (closure trust); ADR 0002 ("compute keys from stored closure lists, look them up"); spec 021 D21.3; spec 026 D28.3.
- `../../018-ci-and-shared-results/research/import-shared-closure.md` (Adjacent finding, Q2), `import-shared-closure-proof.md` (setup 3, "What limits the result" 3); `../../023-results-at-commit/tasks/023-46-notes.md`.
- Probes: `probes/borrowed-closure-list/` (README, `result.txt`, `evidence*.jsonl`, `squawk-*.json`).
