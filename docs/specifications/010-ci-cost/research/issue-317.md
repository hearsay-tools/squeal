# Issue 317: board size and terminal-row concentration

Verdict: the oversized board and concentration of terminal rows are reproduced.
The historical session truncations and merge conflicts are not replayed.
Recommendation: retain this as a substantiated documentation-layout problem;
this research does not approve or design a migration.

Examined 2026-11-28 at `origin/main` commit
`3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee`; repository package and installed
Squeal CLI both `0.1.668`. The probe ran at 21:28:13 UTC, with load averages
3.6792 / 2.2236 / 2.0288 on 16 available and 16 logical CPUs. The one-minute
load was below the CPU count. No product tests or heavy work ran.

| Question | Tagged answer at the examined commit |
|---|---|
| Is the board oversized? | **verified by experiment**: 2,154,895 UTF-8 bytes, 3,249 lines, over 21 times the issue's 100,000-byte target. |
| Do terminal rows dominate? | **verified by experiment**: 1,641 of 2,006 status-table rows (81.80%) begin `done`, `dropped`, or `released`; their complete lines account for 1,609,359 bytes (74.68% of the file). |
| Is there archive precedent? | **read in source code** (repository documentation): the Feature 001 archive states that closed rows moved verbatim on 2026-10-17, with row IDs retained and open rows moved to their owning specs. **verified by experiment**: that archive contains 390 rows, 512 lines and 260,243 bytes. |
| Are the historical failures reproduced? | Not determined: the five session truncations, four merge conflicts and 1,413 touches in 30 days reported by #317 were not replayed or recounted. |

## Counts and classification

**verified by experiment**, same commit and versions: initial `done` appears on
1,600 rows, `dropped` on 19, and `released` on 22. Thus `done` plus `dropped`
exactly reproduces the issue's 1,619 count. The current snapshot has 3,249 lines
against the issue's 3,229. Its remaining 365 rows are not asserted to be all
active: 289 begin approved, planned, proposed or running; 76 have nonstandard
initial phrases, such as held, repair, research or landed. `repair released`
stays nonterminal under this deliberately narrow rule. The issue's 285 active
or triage count is not reproduced by this census; its original counting method
and source commit are not supplied in the issue body.

The reproducible method is in [the probe README](probes/issue-317/README.md),
[script](probes/issue-317/count-board.py), and [raw result](probes/issue-317/result.json).
Counts concern physical table rows, not unique task IDs. Headers and separators
are excluded. The status column stays selected across blank lines: resetting it
there would omit rows from tables that resume without repeating their header.

**verified by experiment**, same commit: subtracting only the 1,641 terminal
row lines leaves 545,536 bytes. **inferred**, from that arithmetic: moving those
lines alone cannot meet #317's under-100-KB criterion. This is a scope constraint,
not a proposed layout. The deciding tradeoff is reducing routine coordination
context while preserving searchable history and the meaning of nonstandard
statuses; a lexical count alone cannot decide which of those rows is closed.

## Existing precedent and process context

**read in source code**, same commit: `docs/board.md:466` links
`docs/specifications/001-core-loop/board-archive.md` and calls its 390 rows
closed. The archive's opening paragraph says they moved verbatim, wave by wave,
and that a `001-NNN` number is permanent. This establishes a repository precedent
for preserving history outside the active board, not evidence that the proposed
new archive layout has already been approved.

**read in source code**, same commit: spec 010 D6 concerns the coordinator's CI
confirmation process; D12 concerns issue intake and its handoff to triage.
`status.md` records D12's approval and subsequent intake decisions. Neither
section supplies a board-size limit or a board-layout migration decision.
`docs/process.md`, Issue triage, currently directs triage to one row in the
shared board. That source establishes the shared path, not a measured conflict
rate or a guarantee that a different layout eliminates all conflicts.

## Commands and limits

The following read-only commands supplied the source and environment evidence:

```sh
git rev-parse origin/main
git show 3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee:package.json
cat /proc/loadavg
nproc
"$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal" --version
gh issue view 317 --repo hearsay-tools/squeal --json number,title,body,url,createdAt
python3 docs/specifications/010-ci-cost/research/probes/issue-317/count-board.py 3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee
```

The initial load check read `2.49 1.61 1.82`, `nproc` returned `16`, and CLI
version returned `0.1.668`; the probe records its own later load above. The issue
read succeeded and returned the claims summarized here. The script internally
uses `git show <commit>:<path>` for the board, archive and package version.
No historical Squawk transcripts were accessed. No rebase or merge was tried.
Consequently this report proves size and row concentration only, not the
reported historical failures or their cause. The probe does not measure token
counts, harness truncation thresholds, or a conflict-rate improvement.

Sources: [issue #317](https://github.com/hearsay-tools/squeal/issues/317),
[`docs/board.md` at the measured commit](https://github.com/hearsay-tools/squeal/blob/3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee/docs/board.md),
[`board-archive.md`](../../../board/archived/001-core-loop.md) (moved to `docs/board/archived/001-core-loop.md` by row 010-40),
[spec 010 D6 and D12](../spec.md), [status and amendments](../status.md),
[`docs/process.md`](../../../process.md).

## Coordinator landing observation

**verified by experiment** (ordinary landing, after the researcher finished):
`git fetch origin` followed by `git rebase origin/main` replayed this triage's
commit `624699600f` onto `a3f3f19814` and stopped with
`CONFLICT (content): Merge conflict in docs/board.md`. The conflict was between
this session's `gh-317` insertion and concurrent `gh-319` / `gh-320` insertions
at the same Triage-table boundary. Resolution retained all three rows. This is
one new direct observation of shared-board contention, not a replay of the four
historical sessions or a measurement of conflict frequency.
