# Spec 026 Wave 31: card 1, slices 5 and 6 as cut down (rows `026-86`, `026-87`)

Card 1 of the architecture review of 2026-11-30 (`specifications/011-core/research/architecture-review-2026-11-30.md`). Approved: the human, 2026-11-30, task 8e9f68fe (implement all Strong cards). The contract is `research/run-placement.md`, slices 5 and 6 as cut down: read both, with their reasons, before any edit. Coordinator b5be8b17. One worker does both rows, one commit each; one candidate holds both. They are the card's last rows.

Rules:

- You are new to this repository. Read `CLAUDE.md`, `docs/styleguide.md` and the design file's two slices first, then the files your rows name.
- No output difference of any kind: no sentence, log line, report, permit count or promise order changes. No `await`, `async` or `.then` is added or removed.
- Change no existing test assertion, delete no existing test, and edit no existing test file.
- Do not edit `docs/`. Do not run `pnpm run build` and do not commit `plugins/*/dist` (the committed bundles will not match your source; the bundle tests fail in your tree for that reason alone). Key-format stays green without a raise (`timeout 300 pnpm exec vitest run test/keys/key-format.test.ts`); if it fails, stop and tell the coordinator which line it names.
- Never run the full suite; a direct run gets explicit paths and a timeout (`timeout 900 pnpm exec vitest run <paths>`). Before you finish, read `squeal status --wait 60000 <changed paths>` once and report what is still pending as pending.
- Finish with `pnpm run lint` and `pnpm run typecheck` clean, and commit on your branch. Your last message lists the commits, the commands with their results, and the counts your rows name with the `grep` you used.

## Row `026-86`: one sizing formula. Shape: **slice** (small).

**Today.** `src/core/scheduler/tier-width.ts` has `widest(traits, picked)` and `fewest(traits, picked)`: `Math.min(n, Math.max(1, ...widths))` over `traits.tierWidth(ref, grant)` at a grant of `n` and of 1. `admitRun` in `src/core/runner-host/remote/admission.ts` (about `:262-281`) repeats the formula over test file refs as a local `widthAt(grant)` using `wait.tierWidth(file, grant)`.

**Seam.** `tier-width.ts` gains one exported function over refs, for example `widthOver(tierWidth: (ref: TestFileRef, grant: number) => number, refs: readonly TestFileRef[], grant: number): number`, holding the formula once; `widest` and `fewest` call it with their picked files' refs, and `admitRun` calls it for `want` (grant = the file count) and `least` (grant = 1). `admitRun`'s signature, its `wait.tierWidth` option and the order of its statements stay (`run.permits?.away()` first, as today). First edit: cases for `widthOver` in a new `test/scheduler/tier-width-over.test.ts` (an empty list, one file, widths below and above the file count), failing because the function does not exist.

**Done when** `grep -c 'Math.max(1, \.\.\.' src/core/runner-host/remote/admission.ts` is 0 and `grep -c 'Math.max(1, \.\.\.' src/core/scheduler/tier-width.ts` is 1; `test/runner-host/remote/admission.test.ts` (it asks `want: 4, least: 1`), `test/scheduler/local-permits.test.ts` and the tests that pin `widest` and `fewest` pass unchanged (find them with a search for `widest(` and `fewest(` under `test/`); if `admission.ts` importing from `scheduler/tier-width.ts` breaks an import-boundary test, stop and say so (it already imports `scheduler/capacity.js`).

## Row `026-87`: the pool router's async member list is checked by the compiler. Shape: **slice** (small).

**Today.** `src/core/runner-host/remote/pool-router.ts` (about `:139-152`): `const ASYNC = new Set<PropertyKey>(["invalidate", "recheck", "affected", "closure", "enumerate", "testFiles", "globalSetups", "environment", "run", "releaseLane", "close"])`, kept by hand; the `Proxy` in `wrap` asks `ASYNC.has(name)` to decide whether a call waits for the pool walk. `RunnerAdapter` is in `src/core/types/runner.ts`.

**Seam.** A type of the members of `RunnerAdapter` whose value, when present, is a function answering a promise (optional members included: use `Required<RunnerAdapter>`), an object literal with one `true` per such member that `satisfies Record<ThatType, true>`, and `ASYNC` built from the object's keys. The set holds the same eleven names. If a member of `RunnerAdapter` answers a promise only sometimes (a union with a plain value) or is synchronous, say in your notes how the type treats it and why the list still equals today's. First edit: a type test (a `.test-d.ts` or a test file with `// @ts-expect-error`, whichever this repository already uses: search `test/` for `ts-expect-error` and follow that form) showing that an object missing one member does not satisfy the record and that one with a member that is not async does not either; it fails typecheck until the type exists.

**Done when** `ASYNC` is no longer a hand-written array (`grep -c '"invalidate",' src/core/runner-host/remote/pool-router.ts` is 0); a runtime test asserts the set's eleven names sorted; the negative type cases are checked by `pnpm run typecheck`; the `Proxy` and every other line of `pool-router.ts` are unchanged (`git diff --stat` and the diff show only the list's definition); `timeout 900 pnpm exec vitest run test/runner-host/remote` passes unchanged.

## Candidate and review

One candidate for both rows, cut after the candidate of slices 3 and 4 has landed. Reviewer: `--backend codex --model gpt-6.1-sol --effort high`, pinned to the candidate's SHA, told to check that both rows change no behaviour (the formula's values for every input, the set's eleven names), that no existing test file changed, and that the negative type cases really fail without their `@ts-expect-error`. No benchmark: neither row changes what runs.
