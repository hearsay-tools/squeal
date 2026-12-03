# Wave 37 notes: row 026-101 (worker 613eaaa6)

## What changed

- `KeyIndex.setClosure` takes an optional `pin`: the only key the file may hold. `recompute` leaves a pinned file unkeyed whenever the computed key differs, so every re-key path of the index (`rekey`, `setEnvironment`, `setInstalled`, the stale shared path of another `setClosure`) keeps the pinned key or drops it. Additive: the parameter defaults to none.
- `WorktreeKeys` (`keying.ts`):
  - `#tentative: Map<id, CheckKey | null>`: `null` while the dormant lookup runs, the adopted key after it. It is always a subset of `#saved`.
  - `keyTentatively(runner)`: sets the stored closure saved and tentative. A tentative file is keyable only when its application has no conflict.
  - `settleTentative(hit)`: pins each keyed tentative file `hit` accepts; every other one is put back to its plain saved closure, unkeyed, and returned.
  - The public `setClosure` ends a tentative key. Internal re-keys (`setEnvironments`, `#reobserve`, `setPolicy`, `addObserved`, `regrowObserved`, `#selectDeclared`) go through `#again`, which keeps saved and tentative state as it was.
  - `runtimeApplication` classifies a tentative file as a verified walk would, with the stored paths as the runner's paths in the protection check, and returns `verified: false`.
  - `removeTestFile` forgets the tentative state.
- `dormantLookup` (`bootstrap.ts`): a runtime-selected file with a stored closure goes through `keyTentatively`. After the single `ledger.settle`, `settleTentative` keeps the files whose ledger state is `current` (`classify`). A second `ledger.settle` over the files put back runs no probe: their key is `null`, so it only moves the ledger's key to `null` before `commitInSlices`. Those files are left out of the returned `misses`, so under `lookup-then-run-missing` a runtime miss wakes nothing, as before the row.

## Decisions the spec did not settle

1. **What counts as a hit:** `classify(file) === "current"` after the lookup. A held inherited failure at the tentative key is a miss for `settle`, so the file is put back unkeyed. `heldFails` was filled already, so the remote still wakes (D28.4). The woken baseline walks the file and finds the held failure at the verified key.
2. **The adopted reader's entry** in the runtime-applications meta: the tentative application, `paths` applied, `conflicts: []`, `key` the adopted key, `verified: false`. `runtimeFilesStatus` therefore reads `pending` and `squeal status --full` prints `Runtime files: pending policy; classification is unverified` and `Last applied runtime file: …`, never `Runtime file: …`. No status text changed.
3. **A conflict on a pinned file later** (say the runtime path becomes a directory) leaves it unkeyed: `tentative` needs zero conflicts at every assembly.
4. **`unverifyRuntime` ends tentative state for good:** it calls the public `setClosure(runner, true)`. A failed discovery drops an adopted file to unknown until a walk.

## Why `baseline()`, `runtimeUnresolved()`, `unverifyRuntime()` and `reconcileRuntime()` stay airtight

- `baseline()` sets every runtime-selected file's stored closure through the public `setClosure(…, true)`, which ends the tentative key before `resolveClosures` walks it. The walk's `setClosure(closure)` is not saved, so the verified application replaces the tentative one. Test: `ends at a caller's saved closure` in `runtime-files-tentative.test.ts`, and `the woken baseline walks the adopted file` in `dormant-listing-runtime.test.ts`.
- `runtimeUnresolved()` reads `#saved`, and a tentative file stays saved. It still counts as unresolved: refinement still picks it for a walk, and `#release` keeps runtime candidates inherited while it waits.
- `unverifyRuntime()` uses the public `setClosure`: tentative ends, so the file is unkeyed.
- `reconcileRuntime()` re-keys through `index.rekey`, where the pin holds. Inside the lookup the pin is still `null`, so the key is computed at the reconciled revision before the settle.

## Tests

- `test/scheduler/dormant-listing-runtime.test.ts` (scheduler, fake dormant remote): hit adopts; miss; changed rule paths; stored closure holds the runtime file; held fail wakes; woken baseline walks and reads verified; status `--full` pending. Without the `bootstrap.ts` change, three fail (hit, conflict reason, held-fail wake). With the hit predicate forced to `true`, the miss and changed-rule tests fail.
- `test/scheduler/runtime-files-tentative.test.ts` (`WorktreeKeys`): a tentative key equals the verified walk's key for the same closure; each conflict kind (directory, declared input, `package.json`, `squeal.config.json`, environment file, installed dependency, observed module load, path in the stored closure) leaves it unkeyed; pinned re-keys keep the key or drop it. Without the pin, three fail.

The brief points at `test/daemon/dormant-listing.test.ts`. That file tests the listing call. The apply turn is tested under `test/scheduler/dormant-listing*.test.ts`, so the new scheduler test sits there.

## Not affected

- No new store call on a hook path. The lookup is the background listing's apply turn, and `settleTentative` reads no store. `work-per-call.test.ts` was not run.
- Benchmark: none. This only changes the dormant start's listing apply.

## Key validity case (commit 641decde76, widening agreed by the coordinator)

`test/keys/key-format.test.ts` failed at first: `keyTentatively`, `settleTentative` and `#again` (keying.ts) sit on the key validity path, and no case ran them. The new case `test/keys/validity/cases/assemble/tentative.ts`, driven by a `runtime.tentative` input in `harness/assemble.ts`, keys each stored list tentatively, settles one hit (A) and one miss (C), and then walks each file. No stage reads a tentative key, so both trees record the same keys: the release tree has no `keyTentatively` and keeps the saved list unkeyed. Existing case outputs are unchanged and `KEY_FORMAT_VERSION` is not raised. The alarm passes against the last release.

The four bundle tests under `test/harness/` fail on drift only. The brief forbids `pnpm run build`; the coordinator builds at integration.

## Wave 37.5 repair: review 0.1.742 B1 (worker 776a86b8)

**Seam.** `WorktreeKeys.rejudgeTentative(paths)` (`keying.ts`), called by `rekeyContent` (`revision.ts`) right after `index.rekey`; its `KeyChange`s join `touched`, so the same `ledger.settle` moves the ledger key and the commit writes `test_file_keys` and the runtime-applications meta together. It returns at once with no tentative reader. For each pinned reader (pin not `null`) with a selected runtime path at, under or above a changed path, it calls `#again`: the zero-conflict guard and the pin give the same key or `null`. No wake, no walk; `rekeyed` (refinement's pick, `previous`) is left as before, as the policy and declared-input changes are.

**Decisions.**
1. A path matches a runtime path when equal, below it (`data.json/x` once a directory) or above it (`.runtime` for `.runtime/port.json`). A watch batch can report either side of a file-to-directory turn.
2. A pinned reader that went unkeyed keeps its pin. If the directory turns back into a file, the next content pass over that path keys it at the pinned key again: the same closure, the same application, the key the hit read. The test asserts it (`rejudgeTentative` in `runtime-files-tentative.test.ts`).
3. Deleting the runtime file (no directory) is not a conflict in `RuntimeFiles.classify`, so it keeps the key, as a bytes-only edit does.
4. The validity case gains `runtime.tentative.rejudged` (additive field in `test/keys/validity/case.ts`): `key-format.test.ts` named the new lines unexercised. The case judges `data` and an unselected source path again before the walk; no stage reads a key, so both trees agree and `KEY_FORMAT_VERSION` stays. As N1 says, this case only covers the lines; the scheduler regression is the proof.

**Tests.** `dormant-listing-runtime.test.ts`: the reviewer's reproduction (adopted hit, `data.json` made a directory, watch batch) leaves B not current, key `null`, the meta reader `key: null, paths: [], conflicts: [directory], verified: false`, no wake, no runner call; a bytes-only edit keeps B current at `stored` (passes without the repair too: a guard). N2: the woken-baseline and status tests first assert B adopted at `stored`. `runtime-files-tentative.test.ts`: the directory turn drops the pin's key and a file there takes it back; a bytes-only edit, an unselected path and an unpinned reader return no change. Red before the repair: the reproduction (`expected true to be false`) and both unit tests.

## Wave 37.6 repair: review 0.1.742-r2 B1 (worker b42bcb36)

**Seam.** `WorktreeKeys.runtimeApplication` (`keying.ts`): for a tentative file, the protection callback returns `"missing"` when the selected path does not exist under the worktree root (`existsSync`, the same root `RuntimeFiles.classify` stats). It runs after the other protection reasons, so an import, environment file, installed dependency or observed load keeps its own reason. `classify` still stats after the callback: a directory reads `directory`, a path it cannot inspect `path cannot be inspected`. Verified and plain saved classification are unchanged: a verified walk applies a missing runtime file as before (unit test). `runtime-files.ts` is untouched.

**Why it closes the split batch.** Deleting the file is a content change (hash to `null`), so the content pass's `rejudgeTentative` reassembles the pinned reader, which now conflicts and is unkeyed, with the ledger key and runtime meta in the same commit. A directory in a later batch also hashes as absent, so it makes no revision, but the reader is already unkeyed. The file coming back is a content change again, and the reader is keyed at the pinned key.

**Decisions.**
1. Existence check by `existsSync` rather than a `statSync` helper with a `catch`. A path that cannot be inspected reads as missing in the callback, but `classify`'s own stat then overrides it with `path cannot be inspected`, so the reason is the same. A broken symlink reads `missing`. The first version had a helper whose `catch` lines no validity case ran, and `key-format.test.ts` named them. With `existsSync` the alarm passes with no case change and `KEY_FORMAT_VERSION` unchanged: no stage reads a tentative key.
2. Missing at listing: `keyTentatively` assembles with a conflict, so the file is unkeyed, the lookup misses, and `settleTentative` puts it back. Its meta reader then reads the plain saved reason, `runner closure is unverified`, not `missing`.
3. After the directory batch (no revision), the meta still names the conflict from the deletion pass (`missing`), not `directory`. The test asserts key `null` and a conflict at `data.json`, not the reason.

**Tests.** `dormant-listing-runtime.test.ts`: r2's split batch (delete: B not current, key `null`, meta `conflicts: [missing]`, `status --full` prints `Runtime file conflict: data.json (missing) [:test/b.test.ts]` under the unverified line; mkdir in the next batch: still not current, key `null`, conflict at `data.json`; no wake, no walk); delete then restore as a file (current again at `stored`); missing at listing (unknown, no key, no wake). `runtime-files-tentative.test.ts`: missing at the lookup leaves the tentative key unkeyed and is put back; a pinned key drops on deletion, stays unkeyed as a directory, takes the key back as a file; a verified walk still applies a missing file. Red before the repair: all five new tests except the verified-walk guard.

## Review 0.1.742-r3 B1 (coordinator 33aa2760, own hands)

A symlinked runtime file kept the pin: `existsSync` follows the link, and the hasher hashes a link by its target's name, so the target deleted or made a directory reached no reader. The rule moved into `RuntimeFiles.classify` as a fourth argument, `regularOnly`, which `runtimeApplication` passes for tentative files only: `lstat` of the path itself, `missing` when absent, `not a regular file` for a symlink, directory or other entry, inside the existing `try` so an unreadable path is `path cannot be inspected`. Every transition into or out of a regular file changes the path's hash (bytes, link-target name, or absent), so a content pass reaches the reader. Verified classification is unchanged. Tests: the reviewer's two symlink variants in `dormant-listing-runtime.test.ts`, red before the change.

**Correction (review 0.1.742-r4).** The premise above, that every transition into or out of a regular file changes the path's hash, is false: a regular file whose bytes equal a symlink's target string hashes the same as that symlink. The human accepted this as a known limitation (spec D28.3, last sentence); proposed Triage row `file-symlink-blob` owns it for every input.
