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
