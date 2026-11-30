# Spec 026 Wave 25: dormant repairs and the listing probe (rows `026-61`, `026-62`, `026-63`)

Approved by the human on 2026-11-30 (session `1f47b4e0`). The two repairs are live defects of Slice 1 (D14) and ship alone. The probe sizes Part 5's local listing before wave 26 is briefed. W1 and W2 both edit `src/core/scheduler/scheduler.ts`, in different methods; each leaves the other's methods alone.

Rules for W1 and W2: do not edit `docs/`. Do not run `pnpm run build` or commit `plugins/*/dist`. No key-format change. A direct `vitest` run gets explicit paths and a timeout (`timeout 600 pnpm exec vitest run <paths>`). Finish with lint, typecheck and `squeal status --wait 60000 <changed paths>`, and list the decisions the spec did not settle and every exported name you added.

## W1: row `026-61`. Shape: **repair** (failing test first). Use /worker.

**Outcome.** A CI import in a worktree whose remote is dormant adopts the imported results and wakes nothing.

**Read.** Spec 026 D14.3 and D14.5 (the 2026-11-30 amendment on CI imports), D1's testing line ("0 runner-host processes ... after CI import"), rows 018-20 and 018-28 in the archive.

**Seam.** `src/core/shared/reader.ts` calls `this.o.imported()` after an import (about lines 338 and 349). `src/core/daemon/daemon.ts` wires it to `#requestRetries` (about 1438), which calls `scheduler.requestImports(...)` and `scheduler.requestRetries()`. Both go through `#afterWake` in `scheduler.ts` (about 917), which wakes whenever the remote is dormant. First edit: give the import its own path, so that while runner work is deferred (`#runnerDeferred()`) the imported results are adopted at the next pass and `#afterWake` is entered only when the store holds a retry request that may run now. An explicit `squeal retry` keeps waking.

**Owns:** `src/core/shared/reader.ts`, the `imported` wiring and `#requestRetries` in `src/core/daemon/daemon.ts`, `requestRetries`, `requestImports` and a new import entry in `scheduler.ts`, their tests (`test/scheduler/dormant-remote.test.ts` or a new file beside it, `test/daemon/import-through-daemon.test.ts`). Leave `wake-hint.ts`, `#pass`, `#owedAtStart` and `#wakeHint` to W2.

**Done when** tests show: a dormant remote and a CI import give 0 provider calls (`acquire`, `wake`), 0 `connect()` and no local runner host, and the imported results show after the next pass for files this worktree has keyed; a retry request queued in the store beside the import still wakes; `squeal retry` still wakes. Check the same import under D1 (a policy with no test group at `edit` or `pause`, no remote): if it opens a runner, fix it in the same seam; report what you found either way.

## W2: row `026-62`. Shape: **repair** (failing test first). Use /worker.

**Outcome.** A new code or test file, and an edit to a setup or environment file, wake a dormant remote also when this worktree already lists tests.

**Read.** Spec 026 D14.3, D14.4 (the 2026-11-30 amendment), D14.5; `test/scheduler/wake-hint.test.ts`.

**Seam.** `src/core/scheduler/wake-hint.ts` `anyTestRelevant`: the code-extension and `include` fallback runs only while `!sources.hasClosureIndex`, and `scheduler.ts` `#wakeHint` sets `hasClosureIndex` to `ledger.files.size > 0`. First edit: pass the added paths beside `paths` (in `#pass`, the changes with `oldHash === null`; at start, the untracked and added entries of `dirtyPaths`, which today drops the status letters), and apply the fallback to added paths whatever `hasClosureIndex` says. Add `keys.isEnvironmentInput(path)` (`src/core/keys/keying.ts`, about 543) to the quick test through a new `WakeHintSources` member.

**Owns:** `src/core/scheduler/wake-hint.ts`, `#wakeHint`, `#dormantWakes`, `#owedAtStart` and the wake-hint call sites in `scheduler.ts`, `test/scheduler/wake-hint.test.ts` and the dormant tests that cover these paths. Leave `requestRetries`, `requestImports`, `#afterWake`, `reader.ts` and `daemon.ts` to W1.

**Done when** tests show, for a dormant worktree with a stored listing: a new `src/x.ts`, a new `test/x.test.ts`, a new path a `nodeTest` `include` glob names, and an edited setup file (`isEnvironmentInput`) each wake; `docs/foo.md`, and an edit to an existing code file outside every closure, wake nothing; the same holds for paths dirty at start.

## W3: row `026-63`. Shape: **research** (no product code). Use /researcher.

**Outcome.** `research/dormant-local-listing.md` says what the local listing of Part 5 costs on two real repositories.

**Topic and questions:** `research/README.md`, topic `dormant-local-listing`. Probes go under `research/probes/dormant-local-listing/`.
