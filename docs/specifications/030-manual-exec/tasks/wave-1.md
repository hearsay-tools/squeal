# Wave 1 (Spec 030): external capacity permits and remote dirty tree

Spec: `docs/specifications/030-manual-exec/spec.md` (approved 2026-12-07). Both rows are disjoint core seams and run in parallel.

## Row 030-01: external local capacity permits and burst core control

- **Outcome:** Add a reusable external CLI permit acquirer over `LockFilePool` so local `squeal exec` and `squeal hold` take 1 host permit with separate mark files, initial assumed cores for burst control, bounded 120 s waiting, and live `TreeCpu` refreshes.
- **Spec sections:** `docs/specifications/030-manual-exec/spec.md` D5 (and D6 permit-index metadata for `squeal ps`). Also read `docs/vision.md`, `docs/styleguide.md`.
- **Shape:** slice.
- **Starting seam:** `src/core/capacity/marks.ts` (add separate exec mark path `pool.mark.exec.<sha256(token)[:16]>` with distinct `id` so `readMarks` sees it for daemons and sibling `exec`s without overwriting `pool.mark.<sha(worktreeId)>`; keep wire format backward-compatible with older daemons and optionally carry `kind: "exec"`, `pid`, `permitIndex`, `worktreeId`, `command` for `squeal ps`), then new `src/core/capacity/exec-permit.ts`.
- **Key contracts:**
  - Shares `capacity.hostSlots` (`defaultHostSlots()` default). No new config key.
  - Initial assumed cores before first `TreeCpu.read()`: `Math.max(1, Math.floor(hostSlots / 2))`.
  - Gate check for `exec`/`hold` must use `gatedPermits` **without** the `grants < hostSlots / 2` bypass (i.e. strict `markedCores < hostSlots`, e.g. `{ busy: null, ceiling: hostSlots }`), serialized across concurrent local starts via a short-lived gate lock in `dir` so 8 simultaneous starts cannot race `readMarks` -> `writeMark`.
  - While waiting, write a waiter mark (`want: 1, grant: 0, since`, `cores: 0, background: 0`) so daemons yield fair share, poll at pool cadence up to `120_000` ms (`EXEC_PERMIT_WAIT_MS`, injectable for tests), invoke a wait-status callback immediately and at most every 15 s, and on timeout clear the mark and return a refusal with the blocking permit holders (`heldPermits` / marks).
  - Once granted, hold 1 `pool.<i>.lock` (`takePermit`), record `permitIndex`, refresh mark with `TreeCpu.read()` on `MARK_REFRESH_MS` (measured cores replace initial assumption once available; `background: 0`), and provide idempotent `release()` (also clean up on `AbortSignal`).
- **Ownership:** `src/core/capacity/{marks,exec-permit,cores,pool}.ts` (keep `pool.ts`/`cores.ts` edits minimal; do not alter existing daemon pool behavior) and `test/capacity/` (new `exec-permit.test.ts` plus mark tests). Leave `src/core/runner-host/` and `src/cli/` alone.
- **Done when:** `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed-paths>` (or targeted `pnpm exec vitest run test/capacity/...`), and Node 22.19 floor test pass (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run test/capacity/exec-permit.test.ts`). Tests prove: daemon mark untouched, 8 concurrent starts throttled by `floor(hostSlots / 2)`, real `TreeCpu` replaces initial cores, 120 s timeout clears mark and names blockers, `SIGKILL` of a child holder frees the SQLite permit lock.
- **Role:** Use `/worker`.

## Row 030-02: remote `owner.json` `dirty` mark and crash-safe exec sweep

- **Outcome:** Add a crash-safe `dirty` mark and eager/recovery exec sweep to `tree-owner.ts` and `tree-host.ts` so remote `squeal exec` leftovers are always cleaned while keeping `holds()` valid and preserving `installed.json`.
- **Spec sections:** `docs/specifications/030-manual-exec/spec.md` D4 (and D3.4 `envPath` from `TreeHost`). Also read `docs/vision.md`, `docs/styleguide.md`.
- **Shape:** slice.
- **Starting seam:** `src/core/runner-host/remote/tree-owner.ts` (`OwnerRecord` gains optional `dirty?: true`; `holds()` ignores `dirty`; add `markDirty(root, hold)` and `sweepDirty(root, hold, given)` under `owner.lock`; extend `handOverInTurn` so same-worktree attach with `before.dirty === true` runs `sweep(root, given)`, empties `tmp/` keeping `KEPT_TMP`, clears `dirty` while keeping `mark`, and reports `{ switched: false, cleaned: true, deleted, hold }`), then `src/core/runner-host/remote/tree-host.ts`.
- **Key contracts:**
  - `holds(root, hold)` stays `true` when `dirty: true` is set for the same `worktreeId` and `mark`.
  - `TreeHost` gains `markDirty(): Promise<void>`, `sweepDirty(): Promise<{ readonly deleted: number }>`, and `envPath(): string` (returns `env.PATH ?? ""`, updated by `install()`'s `onPath`).
  - `markDirty()` checks `requireHeld()` and sets `dirty: true` under `owner.lock` (throwing `treeTakenError(root)` if `hold` was lost).
  - `sweepDirty()` checks `requireHeld()`, sweeps untracked files against the synced `files` record (keeping `.git` and `node_modules`), empties `tmp/` (keeping `KEPT_TMP`), reconciles `files` against disk blobs (`blobOf`) and saves `files.json`, preserves `installed.json`, and clears `dirty` under `owner.lock` (only if `hold` still matches, else throws `treeTakenError(root)`).
  - Same-worktree `tree(entries, owner)` crash fallback when `handed.cleaned === true` and `!handed.switched` reconciles `files.json` against disk and saves it (so modified/deleted tracked files appear in `missing` and get re-sent), while **preserving `installed.json`** (unlike `handed.switched && handed.deleted > 0`, which still removes `installed.json`).
- **Ownership:** `src/core/runner-host/remote/tree-owner.ts`, `src/core/runner-host/remote/tree-host.ts`, and `test/runner-host/remote/` (extend `tree-owner.test.ts` / `tree-host*.test.ts` or add `tree-dirty.test.ts`). Leave `src/core/capacity/`, `src/core/runner-host/{protocol,host,proxy}.ts`, and `src/cli/` alone (protocol wiring belongs to Wave 2).
- **Done when:** `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed-paths>` (or targeted `pnpm exec vitest run test/runner-host/remote/tree-*.test.ts`), and Node 22.19 floor test pass (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run test/runner-host/remote/tree-owner.test.ts test/runner-host/remote/tree-host.test.ts test/runner-host/remote/tree-host-handover.test.ts test/runner-host/remote/tree-host-hold.test.ts` plus any new test file). Tests prove: `dirty: true` keeps `holds()` true, `sweepDirty()` cleans untracked files and clears `dirty` while preserving `installed.json` and detecting modified tracked files, and simulated `SIGKILL` crash recovery on next `tree()` attach sweeps extras, reconciles `files.json`, and keeps `installed.json`.
- **Role:** Use `/worker`.
