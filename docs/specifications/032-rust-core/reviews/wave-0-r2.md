PASS d3d04dc81736791216d478bdd939824ef303268e

Narrow re-review of B1 from `wave-0.md`. One blocker resolved, zero remaining blockers, no new notes. Reviewed repair `82c9ff1979a77cd8e2686399b2b0f83260006fd7` at candidate `cand/0.1.801-032w0`, exactly `d3d04dc81736791216d478bdd939824ef303268e`. No product code changed during review.

## Verification

All local checks below ran at the exact candidate, with a clean tracked tree before adding this report.

| Command | Actual result |
|---|---|
| `git fetch origin cand/0.1.801-032w0`; `git rev-parse HEAD`; `git status --short` | Checked out `d3d04dc81736791216d478bdd939824ef303268e` on a new review branch; empty status |
| `git diff cf5caf6cde..d3d04dc817 --stat` | Product/test delta is only `test/contracts/store/rows.ts` and `rows.jsonl`; other changes are the status note and first review |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; pnpm 12.15.0 |
| `pnpm exec vitest run test/contracts/store/store.test.ts test/contracts/keys/keys.test.ts --maxWorkers=2` | Node 26.13.0: 2 files, 8 tests passed; 1.75 s |
| Same command prefixed with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Node 22.19.0: 2 files, 8 tests passed; 2.44 s; SQLite experimental warnings |
| `pnpm exec biome check test/contracts/store/rows.ts` | Exit 0; one file checked, no fixes |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit` |
| `git diff --check`; `git status --short` after the probe | No whitespace errors; clean tree |

The eight tests include schema and row drift, generation twice with identical bytes, every required lazy table/index/trigger, load-back equality, key-vector drift, listed key kinds and Node's stat-time formula. These are targeted checks; no full suite or build ran. Unchanged runtime behaviour and Rust scaffold checks remain covered by the first review and were not re-prosecuted.

The session-named absolute Squeal launcher was used for `status --wait 60000 test/contracts/store/store.test.ts test/contracts/keys/keys.test.ts`. It exited 0 at revision 3 (`d3d04dc8 + 0`): `2 test files, each with a current result, after 0.9 s`, no known failures. Squeal then reported: `All 29 test files your edits affect have run at revision 3, with no new failure.` This does not claim a current full-suite pass.

### CI evidence and limits

At 2026-12-11 18:00 Europe/Warsaw, `gh run list --commit d3d04dc81736791216d478bdd939824ef303268e --json databaseId,name,status,conclusion,headSha,url` returned only [Private material, 48831116497](https://github.com/hearsay-tools/squeal/actions/runs/48831116497), completed successfully.

`gh run list --branch cand/0.1.801-032w0 --limit 8 --json databaseId,name,status,conclusion,headSha` also showed [Rust, 48830853799](https://github.com/hearsay-tools/squeal/actions/runs/48830853799) successful and [CI, 48830853750](https://github.com/hearsay-tools/squeal/actions/runs/48830853750) still running, both at repair commit `82c9ff1979`. They are different-commit evidence. Full-suite, bundle-build and Rust CI results for the exact reviewed SHA are **unverified**, not findings or blockers. Release still requires the repository's exact-release-commit CI evidence.

## B1 resolved, proven

`test/contracts/store/rows.ts:207` now constructs `ObservedSets`, calls `see()` and `mark()` with nonempty evidence, then calls `write()`. It constructs `ModuleSets`, calls `mark()` and `write()`, and constructs `GlobListings`, calling `see()` with a recursive directory and `below` callback before `write()`. All four frozen meta families therefore reach the actual `SharedPaths.write()`/`formatEntries()` encoder. The inputs exercise path ordering and deduplication; recursive globs generate listing paths rather than a hand-written glob string. `rows.jsonl` changes only the four corresponding meta rows.

I independently reran the original scratch esbuild encoder probe against this candidate. As before, only the throwaway bundle's map expression in `formatEntries()` was changed to `{ v: 2, entries: ... }`; each source module retained its original `import.meta.url`. The repository source and committed fixtures were never modified. The probe regenerated all three contract files and compared their full text with the committed files:

```text
BASELINE 0 {"productionMap":"{\"test/a.test.ts\":[\"src/ledger.ts\"]}","schemaMatches":true,"rowsMatch":true,"keysMatch":true,"changedMetaKeys":[]}
MUTATED 0 {"productionMap":"{\"v\":2,\"entries\":{\"test/a.test.ts\":[\"src/ledger.ts\"]}}","schemaMatches":true,"rowsMatch":false,"keysMatch":true,"changedMetaKeys":["globListings.","observed.","observedDirect.","observedModules."]}
```

The probe itself exits 0 to report its measurements. `rowsMatch:false` is the inequality checked by `store.test.ts`'s `rows.jsonl is what the real repositories write with the pinned clock` assertion. That assertion now detects the exact encoding change that escaped in the first review. The schema and key contracts remain equal, so the result discriminates for B1 rather than an unrelated failure. Scratch files were deleted.

This restores the D3 frozen-meta-encoding guarantee for the four families in B1 and D5's use of the real writers. The unmutated store contracts regenerate identically and load back on both Node versions. No repair to product source, schema or key format was needed.

## Blockers, should-fix and nits

None. The first review's other conclusions and roadmap inputs stand. This re-review adds no new scope.

## Inputs for the next wave

Use the repaired `rows.jsonl` as the Rust reader/decoder contract, including all four production-generated meta values. Follow the first review's section/row loading order, typed values, deflate decoding, read-only rules, tolerance cases and busy budget. Add no independent serializer for these families to future fixture generation. The coordinator owns CI completion and the landing decision.
