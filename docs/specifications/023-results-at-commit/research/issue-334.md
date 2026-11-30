# Issue 334: repeated retained-checkout warning during proof

Recommendation: propose bounded, actionable reporting for retained checkouts while preserving the ownership refusal.

Research date: 2026-11-30. Examined Squeal **0.1.673**, HEAD
`e476884759b9c553ffbf79ac47b5cca6abe23f6b`. Documentation-only triage;
no product, spec, status, skill or board edits. Existing holds stand.

## Questions and verdict

| Question | Answer and evidence |
|---|---|
| Can one unchanged folder produce repeated warnings in one process? | **Verified by experiment, 0.1.673:** three calls to the actual sweep emitted the same warning three times; one callback, one process, one unchanged fixture. Source-seam reproduction, not a complete proof run. |
| Why can a proof encounter it repeatedly? | **Read in source code, 0.1.673:** each temporary side checkout calls the repository-wide sweep. A conditioned proof uses temporary green and red sides, and can open an unconditioned control side. The note callback forwards every message without deduplication. |
| Is this a reason to delete the leftover automatically? | **Read in source code, 0.1.673:** no. Identity checks require the expected name/location, reciprocal git worktree links and the `squeal` lock. A marker alone is not ownership evidence. Existing tests deliberately preserve unlocked and partially removed trees. |
| Does “unrelated” mean another repository? | **Verified by experiment, 0.1.673:** a different-repository marker is skipped. **Read in source code:** the sweep is not limited to the proof's commits, so an unrelated commit of the same repository can warn. The real reported folder's origin is **not determined**, because it was not inspected. |
| Is the current warning actionable? | **Read in source code, 0.1.673:** it names the folder and says “check it and remove it by hand”, but supplies no inspection/removal commands and no specific failed identity predicate. |

## Reproduction

The issue reports a caller running
`scripts/regression-proof.mjs --patch <file> --test <file> --timeout 900`,
which invokes `squeal proof <test> --base <break> --case source --env SQUAWK_REGRESSION_PROOF=1`.
That wrapper is not in this Squeal checkout. It and the complete proof were not run.

Commands run from this repository:

```sh
git rev-parse HEAD
node -p 'JSON.stringify({version:require("./package.json").version,load:require("os").loadavg(),cpus:require("os").cpus().length})'
node docs/specifications/023-results-at-commit/research/probes/issue-334/reproduce.mjs
```

The first inspection reported version `0.1.673`, load `[0.45,0.19,0.12]`
and 16 CPUs. The probe rechecked the one-minute load before proceeding:

```text
{"node":"v26.13.0","load":0.4,"cpuCount":16}
{"warningsPerSweep":[1,1,1],"total":3,"unique":1,"foreignRepositoryWarnings":0,"retainedFilesUnchanged":true}
squeal: kept <fixture>/cache/squeal/checkouts/<key>/commit-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-bbbbbbbbbbbbbbbb: its tree is not a commit worktree Squeal made; check it and remove it by hand
REPRODUCED at the source seam: repeated unchanged warning in one process
```

Exit 0. The temporary repository key is normalized to `<key>` above.
The probe imports the actual `sweep.ts`, `commit-identity.ts`, marker and
owner-checking code using Node's TypeScript support. It replaces the checkout
lock with an immediate callback, and cleanup/process-stopping entry points
with throwing guards. Its dead-owner fixture has a correctly named commit
folder, retained user data and a tree without `.git`, representing a
partially removed tree. It calls the sweep three times and checks the retained
bytes and the different-repository skip. The fixture is removed at exit.

No real cache was inspected or changed. No tests, full suite, proof, installs,
daemons or benchmark were run by this researcher. This probe establishes
warning repetition at the source seam; it does not establish real CLI timing,
lock behavior, or the cause of the user's leftover folder.

## Source findings

**Read in source code, 0.1.673.** `sweepCheckouts` explicitly documents
reporting an identity failure “on every sweep”. Its dead-owner branch calls
`identityFailedNote` and leaves the folder whole, without remembering a prior
report (`src/core/checkout/sweep.ts:73-104`). The source test
`test/checkout/commit-identity-failed.test.ts` expects two successive sweeps
to each emit the same line. This behavior predates the new issue; the tests
were read, not executed.

**Read in source code, 0.1.673.** `withCheckout` sweeps both checkout locations
before creating each temporary checkout (`src/core/commit/at-keys-walk.ts:185-188`).
Proof's chain is `withSide` → `sideKeys` → `inCheckout` → `withCheckout`.
`--env` makes `hasConditions` true, bypassing the green commit daemon
(`src/cli/proof.ts:62-71`). The proof can create green, red, and then control
checkouts when red evidence allows it (`src/cli/proof.ts:159-223`). All share
the unfiltered note callback. Thus repeated warnings within the reported
conditioned proof are explained by the call graph, but their exact number in
that invocation was not measured.

**Read in source code, 0.1.673.** The generic message is
`src/core/checkout/commit-identity.ts:173-179`. The identity check at lines
50-79 collapses missing `.git`, wrong backlink, absent lock and other failures
to `null`. A missing tree can instead pass `treelessCommitFolder` and receive
restricted cleanup; a present tree that fails identity is retained.

## Recommendation and remaining uncertainty

**Inferred from the experiment and source, 0.1.673:** the narrow issue is
reporting scope and recovery guidance. A proposed row should require at most
one unchanged retained-folder warning per proof invocation, with actionable
inspection and conditional removal guidance. Preserve the ownership checks
and user files. Automatic deletion is justified only when ownership is
independently established; a matching marker or cache-shaped path is not
enough. The human must approve that scope before implementation.

Owning spec sections: **D6** cleanup/visibility, **D7.1-D7.2** commit worktree
identity/lifecycle, **D7.6** conditioned proof routing, **D4.2/D4.8** checkout
location/removal and **D5.1-D5.3** proof-side checkouts/conditions. The report
does not amend their requirements. A full proof reproduction and inspection
of the original leftover remain open, neither required for this bounded
triage verdict.

Sources: [issue #334](https://github.com/hearsay-tools/squeal/issues/334),
the source paths above at the named HEAD, this spec's `spec.md` and `status.md`,
and [the throwaway probe](probes/issue-334/README.md).
