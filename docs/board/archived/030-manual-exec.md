# Archived rows: Feature 030: manual command execution (`squeal exec`)

Finished rows moved verbatim from `docs/board/active/030-manual-exec.md`.

## Feature 030: manual command execution (`squeal exec`)

### Wave 1: capacity permits and remote dirty tree (`specifications/030-manual-exec/spec.md` D4, D5; `tasks/wave-1.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 030-01 external local capacity permits and burst core control | done (`0.1.775`, `7ed3098a5a` + repair `9111b25594`, review `0.1.775-r2.md` PASS, CI `47834821047`) | Add external CLI permit acquisition over `LockFilePool` (`src/core/capacity/`): separate `pool.mark.exec.<sha256(token)[:16]>` mark files that never overwrite daemon marks, initial assumed cores `Math.max(1, Math.floor(hostSlots / 2))` before first `TreeCpu.read()`, strict `cores < hostSlots` burst gate serialized against simultaneous starts, bounded `120 s` wait with status reporting and blocking-holder summary, `TreeCpu` refresh, and clean release on exit/signal/`SIGKILL`. | Unit tests in `test/capacity/` pass on Node 26 and Node 22.19 floor: external mark leaves daemon mark intact, 8 concurrent starts are throttled by initial assumed cores, real `TreeCpu` readings take over on refresh, `120 s` wait timeout reports blockers and clears mark, and `SIGKILL` frees the SQLite permit lock. |
| 030-02 remote `owner.json` `dirty` mark and crash-safe exec sweep | done (`0.1.775`, `77466c1c39` + repair `9111b25594`, review `0.1.775-r2.md` PASS, CI `47834821047`) | Extend `src/core/runner-host/remote/tree-owner.ts` and `tree-host.ts` with `dirty?: true` on `owner.json` (ignored by `holds()`), pre-run `markDirty()`, eager `sweepDirty()` (sweeps untracked paths keeping `.git`/`node_modules`, empties `tmp/` keeping `KEPT_TMP`, reconciles `files.json`, preserves `installed.json`, clears `dirty`), same-worktree `dirty` crash recovery inside `handOverInTurn` preserving `installed.json`, and `envPath()` exposure on `TreeHost`. | Unit tests in `test/runner-host/remote/` pass on Node 26 and Node 22.19 floor: `dirty: true` keeps `holds()` true, normal `sweepDirty()` removes extras and clears `dirty` while keeping `installed.json`, simulated crash recovery on next `tree()` attach sweeps extras, reconciles `files.json`, and preserves `installed.json`. |
