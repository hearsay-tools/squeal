# Wave 149: a worktree keys a test file by another branch's closure list until it walks the file (row 011-487)

Coordinator `ac734b45`. Approved by the human 2026-12-05 (task `8803279f`: "Start a coordinator (or multiple) for those"); was Triage row `start-borrowed-closure-list`. Reproduce first; the human chooses the fix before any product code.

## R1: reproduce the borrowed list (research)

Use `/researcher`. Shape: **research** (reproduction).

**Outcome.** A yes-or-no answer, from an experiment, to: can a worktree that starts from another branch's stored closure list hold a test file current while a path its own imports read is edited (a false pass)? If no, which walk or key difference prevents it, and when.

**Read.** Spec 011 C3 (closure, keys) and the closure-trust sentence in C5 ("The closure is the stored one only when this worktree wrote it..."); ADR 0002; spec 026 D1.2; `specifications/018-ci-and-shared-results/research/import-shared-closure.md` ("Adjacent finding" under Q1, Q2 "Why it would not have helped") and `import-shared-closure-proof.md` ("What limits the result", 3); the approved neighbour `docs/board/approved/stale-closure-while-shut.md` (a pre-edit closure written as this worktree's own: not this row; say if your result is that case).

**Seam.** `src/core/scheduler/bootstrap.ts` (`setClosure` from `store.testFiles.get(ref)` at lines ~160, ~344, ~389, ~452: lookup-only start, `dormantLookup`), `refinement.ts` (~345: only a walk replaces a row), `src/core/delivery/closure.ts` `closureTrust`. Existing two-worktree fixtures to start from: `test/scheduler/proven-walks.test.ts`, `listed-before-recheck*.test.ts`.

**Experiment.** Two worktrees, one store, in a fixture under `$TMPDIR` (the real scheduler or daemon, not mocks of the keying). B's branch changes what a test file `T` imports (one variant deletes an import, one moves it so `T` itself is unchanged) and walks `T`, so the shared `test_files` row holds B's list. A at main then starts lookup-only, and separately dormant; edit in A the path B's list lacks. Record A's key, state and status for `T` before and after the edit, and whether anything walks `T` first. Note for the analysis: a key over B's list with A's contents differs from every key B stores whenever a file in B's list differs between the trees, so name where a result at A's borrowed key could come from (A's own earlier run, a run whose stored key was not refined such as a remote lane or a cache-served walk, an inherited one, observed entries) and build the case that gives one. The Squawk store (`~/projects/cezar/.git/squeal`) may be read read-only (`?mode=ro`) to say where results at the 39 `server` keys came from; never write there, stop its daemons, or run anything in its worktrees.

**Writes.** `specifications/011-core/research/borrowed-closure-list.md` (every finding tagged), probes under `research/probes/borrowed-closure-list/`, including the reproduction as a Vitest test file the fix row can move under `test/`. No `src/` or `test/` edit. No full suite; `--maxWorkers=2` for probe runs, each with a timeout.

**Done when.** The file states proven / not proven with the commands and output, the window (from start until which event), and for each fix option (key from this worktree's own walk only; walk such files at start; mark a borrowed list provisional until walked; any better one you find) its cost in runs, start time and CI-import reuse (the 927 of 1,489 cap), measured or tagged inferred.

## W1: one trust rule for a borrowed closure list at start (slice)

Use `/worker`. Shape: **slice**. The human chose option A as one rule (2026-12-05, task `ac734b45`).

**Outcome.** A start trusts a stored closure list another worktree wrote, for a lookup hit and a miss alike, only when every path the writing walk resolved an import to exists here; otherwise the file is walked (`lookup-only`) or stays unknown until the wake's baseline walks it (dormant).

**Read.** Spec 011 C3, the paragraph "Amended 2026-12-05 ... row 011-487"; `research/borrowed-closure-list.md` (option d, open question 2); `proven-walks.ts` header (row 023-46, review wave-23-third B2).

**Seam.** `src/core/scheduler/proven-walks.ts` becomes the one owner: replace `unresolvedHere` (any absent listed path) with "a resolved target of the writing walk is absent here" (resolved targets from the stored walk in `test_file_imports`; a list whose walk cannot be found is unproven), and expose one function `bootstrap.ts` asks for its hits (`baseline` lookup, `dormantLookup`) and its misses (`unprovenWalks`). Keep the snapshot-path exception and the miss path's walk-at-key test. No key, `KEY_FORMAT_VERSION` or store-schema change.

**Ownership.** `src/core/scheduler/proven-walks.ts`, `bootstrap.ts`, their tests, and a new `test/scheduler/borrowed-list.test.ts` moved from `research/probes/borrowed-closure-list/` (both probe files may merge into it). Coordinator 3de607ac's row 018-80 also edits `bootstrap.ts` (`dormantLookup`, keying when an import adds observed entries) and lands first: keep your diff there to the trust calls.

**Done when.** Tests first, failing on main: cases 3, 3c, 3d and dormant 2 of the probe now walk (or stay unknown until the wake) and end with Vitest's verdict; cases 1, 2, 3b unchanged; one table test of the rule over hit and miss (resolved target absent, candidate absent, snapshot path, no stored walk); one path-alias case (Vite `resolve.alias` or `tsconfig` paths) shows the rule holds or names the gap. Report the files a lookup-only start walks before and after on the probe fixture, and, read-only on the Squawk store (`?mode=ro`, never write or run anything there), how many keyed files the new rule would walk against today's. Lint, typecheck, `squeal status --wait 60000 <changed paths>`, touched tests on Node 22.19 too; no build, no full suite. Benchmark (process step 6c): name the start cells to compare; the coordinator runs them.
