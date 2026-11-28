# Issue 318: oversized modules and parser gaps

2026-11-28. Recommendation: propose cohesive core refactoring for human approval, with the parser defect owned separately by 015 D3. Correct the size premise and complexity scope before setting acceptance criteria. This research authorizes no implementation.

## Scope and evidence

[Issue 318](https://github.com/hearsay-tools/squeal/issues/318) is an agent-readiness audit task. Source examined: `3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee`, package version **0.1.668**. Installed Codex runtime manifest: **0.1.668**; its release tag resolves to `ee8a0fecb38895d8bd7324e31b834b16022bf084`. The manifest supplies no source commit, so that tag is release provenance, not an independently extracted installed commit. Installed CLI SHA-256: `d0cb68d008a49a155132c7fbee5710f308c41765f82c8566ddcf79756fb5da6d`. Source counter has no diff against the release tag. Both source and installed TSX grammar hashes are `79e5da75ea62855a0cd67177685f0164eac87d5f630b3cbe1e0a099751ad30f8`.

Host: AMD Ryzen 9 5950X 16-Core Processor, `availableParallelism()` **16**, Node **26.13.0**. Initial load **3.94 / 2.00 / 1.95**; final source probe load **3.31 / 2.44 / 2.12**. The one-minute load did not exceed the CPU count. Only cheap file reads and a bounded source counter/parser probe ran locally. No full `squeal code`, test, coverage, lint, typecheck or build run was requested; heavy work belongs on boat.dev. This is **source/component reproduction**, not an end-to-end CLI reproduction. The session's existing background Squeal did independently announce “72 functions over 20” at revision 5; its repository-wide set was not enumerated here.

| Question | Answer and evidence tag, at 0.1.668 |
| --- | --- |
| Do the six sizes and two churn counts hold? | Yes, exact sizes below; `git log --since=2026-05-28` gives 233 scheduler commits and 199 daemon commits. **verified by experiment** |
| Do 189/1,430 exceed 300 and 31 exceed 500? | Numerators hold for `.ts` only; its denominator is 1,427. All files and all JS/TS files give different totals. **verified by experiment** |
| Do the named functions exceed CC 40? | All five do. Five more JS/TS functions also exceed 40. **verified by experiment** |
| Are the three parse failures source syntax errors? | All three are accepted by esbuild 0.28.2; Squeal's TSX grammar rejects the same `< unique.length` shape in each. Minimal rename control isolates the grammar limitation. **verified by experiment** |
| Is 300 a hard limit? | No. The styleguide says “A file over ~300 lines is a signal to split.” The issue's under-500 acceptance is a proposed task bound, not existing policy. **read in source code** (repository documentation) |

## Size and complexity

**Verified by experiment, source 0.1.668.** Newline counts use `wc -l` semantics, including comments and blank lines:

| File under `src/core/` | Lines |
| --- | ---: |
| `scheduler/scheduler.ts` | 1,980 |
| `daemon/daemon.ts` | 1,942 |
| `types/status.ts` | 1,674 |
| `runner-host/remote/lane.ts` | 1,390 |
| `scheduler/keying.ts` | 1,148 |
| `scheduler/ledger.ts` | 1,110 |

`rg --files src` finds **1,459 files**, including binary grammars and documentation. Of **1,427 `.ts` files**, **189 exceed 300**, **31 exceed 500**. Of **1,453 JS/TS files**, **196 exceed 300**, **32 exceed 500**. The issue's denominator 1,430 was not reproduced; it provides no original counting command. Calling every `src/` file a source module would include binary newline counts and is misleading.

The direct source counter (`COUNTER_VERSION = 5`, tree-sitter-tsx 0.23.2) counted **50 JS/TS functions strictly above 20**, **78 at least 20**, and **10 strictly above 40**. This does not contradict the observed background total of 72: configured complexity includes paths outside `src/` and Python (`squeal.config.json`, `src/core/types/policy.ts`), while this probe is limited to JS/TS under `src/`. Exact reconciliation of the other 22 is **not determined**, because the live stored list was not requested. Unknown ranges can hide functions, so these counts are not a guarantee about every function in the three rejected ranges.

| Function | CC |
| --- | ---: |
| `src/core/daemon/handlers.ts:332` `createHandlers.<anonymous>` | 53 |
| `src/core/daemon/protocol.ts:42` `parseRequest` | 53 |
| `src/core/ps/measure.ts:62` `measure` | 49 |
| `src/core/daemon/front-desk.ts:182` `receive` | 48 |
| `src/core/delivery/delivery.ts:297` `createDelivery.deliver.<transaction>` | 47 |
| `src/cli/setup/questions.ts:60` `answerPlan` | 41 |
| `src/core/scheduler/bootstrap.ts:124` `baseline` | 54 |
| `src/core/scheduler/tier-pick.ts:84` `pickFiles` | 50 |
| `src/core/status/standing.ts:194` `standingsOf.<anonymous>.<map>` | 52 |
| `src/runners/observe/preloads.cjs:170` `shellCommands` | 59 |

**Inferred:** fixing only the issue's five named functions cannot meet its “no function under `src/` exceeds 40” criterion. The human must choose the five named functions or the wider measured set; no wider implementation is approved by this finding.

## The parser failures

**Verified by experiment, source 0.1.668, esbuild 0.28.2.** `countFile()` reports these ranges, each over the `unique.` token sequence:

| File | Error location | Construct |
| --- | --- | --- |
| `src/core/runner-host/remote/blob-cache.ts` | 115:23–30 | `while (next < unique.length)` |
| `src/core/state/sink.ts` | 43:17–24 | `while (size < unique.length)` |
| `src/core/store/repos/results.ts` | 137:27–34 | `for (let i = 0; i < unique.length; …)` |

All three entire files transform successfully with esbuild's TypeScript parser. The minimal input `function f(size, unique) { while (size < unique.length) size *= 2; }` reproduces Squeal's error at 1:42–49. Replacing both occurrences of `unique` with `values` gives no error, and esbuild accepts both forms. This proves a Squeal parser limitation for valid comparison syntax involving the contextual keyword `unique`; it does not establish full type correctness, runtime behavior, or an upstream fix.

**Read in source code, 0.1.668.** `src/core/code/count/parser.ts`, `typescript.ts` and `README.md` already compensate for other grammar gaps: type-only re-exports, raw NUL, type imports and tagged-template escapes. The current `grammarGap` rule recognizes only the type-only re-export shape. Prior rows 015-23/25/29 and 020-12/14 address those other shapes, not this comparison. Under 015 D3 an error range leaves affected functions unknown. A repair that changes parsing/counting meaning must account for `COUNTER_VERSION` and stored-count provenance; merely hiding arbitrary error nodes would not satisfy the contract.

## Ownership and decision

**Read in source code, repository specs at the examined commit.** Primary owner: **011 C3/C4/C5/C6/C9/C10/C13** (keys, scheduling, state/delivery, status, lifecycle, capacity, errors). Remote-lane work must preserve **021 D10–D14** synchronization, proof, environment, routing, loss and runtime contracts. Parser work belongs to **015 D3**. Preserve typed public exports and versioned payloads, the source of each recorded fact, key/result validity, remote refusal and unknown semantics. The existing styleguide requires spec approval for interface changes; an internal split is no authorization to change them.

**Inferred recommendation:** assess cohesive responsibilities rather than mechanically cutting at line 500. Retain under 500 as a task-specific proposed bound only if the human accepts it. Treat parser support as a separately owned repair and decide whether the complexity goal includes the five additional functions. A CI size/complexity ratchet is outside #318 and separately requested by [#321](https://github.com/hearsay-tools/squeal/issues/321). Existing holds remain in force, including `gh-236` directory-linked code counting, `gh-231` code-gate retention reporting, and the held core scheduling/selection rows; this refactor must not absorb or unlock them. Candidate review and key-format verification remain required for any later product changes. No code, board, spec, status or skill was changed here.

## Reproduction and sources

Raw source-probe output: [count-output.jsonl](probes/issue-318/count-output.jsonl); runnable throwaway probe: [README](probes/issue-318/README.md), [count.ts](probes/issue-318/count.ts). Exact substantive commands, from repository root:

```sh
gh issue view 318 --repo hearsay-tools/squeal --json title,body,url,createdAt
git rev-parse HEAD
git rev-parse squeal--v0.1.668^{}
git diff squeal--v0.1.668 HEAD -- src/core/code/count
node -p 'JSON.stringify({version:require("./package.json").version,load:require("os").loadavg(),cpus:require("os").availableParallelism(),cpuModel:require("os").cpus()[0].model})'
wc -l src/core/scheduler/scheduler.ts src/core/daemon/daemon.ts src/core/types/status.ts src/core/runner-host/remote/lane.ts src/core/scheduler/keying.ts src/core/scheduler/ledger.ts
git log --since=2026-05-28 --format=%H -- src/core/scheduler/scheduler.ts | wc -l
git log --since=2026-05-28 --format=%H -- src/core/daemon/daemon.ts | wc -l
timeout 60s pnpm exec tsx docs/specifications/011-core/research/probes/issue-318/count.ts > docs/specifications/011-core/research/probes/issue-318/count-output.jsonl
sha256sum src/core/code/count/tree-sitter-tsx.wasm ~/.codex/plugins/data/squeal-hearsay/versions/0.1.668/dist/code/tree-sitter-tsx.wasm
sha256sum ~/.codex/plugins/data/squeal-hearsay/versions/0.1.668/dist/cli/squeal.mjs
```

The final probe exited **0**. An earlier version tried the removed TypeScript 7.0.2 compiler API and exited **1** at `ScriptTarget.Latest`; this was a probe failure, not a source diagnostic. The probe was corrected to use esbuild's independent parser. An attempted checksum comparison against `plugins/codex/dist/cli/squeal.mjs` found no such source-tree file; no installed/source CLI identity is claimed. Open questions: the issue's original file denominator, exact repository-wide CC reconciliation, the desired refactor boundaries and scope, and the appropriate parser repair. No full-suite or gate pass is claimed.
