# Wave 152: direct readers of an edited source file (row 011-491, gh-353)

Coordinator 6123f1d3, 2026-12-05. Row `011-491` in `docs/board/active/011-core.md`. The human approved a narrower scope on 2026-12-02: a bounded diagnosis first, then a repair or a status line that names the blocker and the narrow run command. Any change to scheduling priority or to lookup-only source-path waits goes back to the human before code.

## W0: diagnosis (research)

**Outcome.** One findings file, `docs/specifications/011-core/research/issue-353-recurrence.md`, that names, per slice of the 2026-12-04 recurrence on #353, which rule of 011 C4 or C9/C15 left the direct readers without a result when the gate asked, with every finding tagged as `docs/process.md` requires.

**Read.** `research/issue-353.md` (the 0.1.741 probe and its limits); 011 C4 step 4 and step 5 (edit cut, the 10-keyed-path catch-up threshold, catch-up ordering by fail then duration with no direct/transitive split, the catch-up quiet wait), C9 (start, lookup-only baseline), C15 (named waits; source selections stay lookup-only). Code: `src/core/scheduler/edit-cut.ts`, `revision.ts` (`isCatchUp`), `queue.ts` (groups, `ordered`), `quiet.ts` (`CATCHUP_QUIET_MS`), `bootstrap.ts:245-330`, `src/cli/status-wait-ask.ts`, `src/core/status/next-step.ts`.

**Evidence to use.** The #353 recurrence comment (S1, S2, S6, S7; Squeal 0.1.748 to 0.1.751). The Squawk repository is the local checkout `~/projects/cezar`; its gate is `scripts/prepr.mjs` (it calls `squeal status --wait <ms> --json <paths>` on edited tests and direct readers). Its Squeal store is `<git-common-dir>/squeal/store.sqlite`: open a copy read-only with `node:sqlite` (`runs` keeps worktree, revision, test files and times; `log_dir/report.json` has file durations). Find the E5 slices' worktrees by PR (`hearsay-tools/squawk#4845`, `#4901`, `#4903`) and date.

**Questions, each answered with numbers.**
1. S1/S2 (live edits): was the revision an edit or catch-up; which readers were edit work (namesakes, the K shortest) and which catch-up; how long catch-up waited for quiet and what ran ahead of the direct readers (the "slow parity tests" of S2: known durations or none).
2. S7 (doc-only commit, then a restart): which bootstrap branch left the 194 readers unqueued, and whether any exception (predecessor work, resumed rest, held failure) should have applied.
3. S6: why the transitive reader stayed pending at the gate.
4. What `squeal status --wait` on those paths printed: did it name the blocker and a `squeal retry`/`squeal run tests` command, and did the gate keep it.
5. A fix inside the approved scope (status line, a defect where a rule did not apply as written), and separately the policy options that need the human (direct readers ahead of transitive within catch-up; shorter or no quiet wait for an edit's catch-up; source-path waits that queue readers), each with its measured cost on these slices.

**Limits.** No product code, no board edits. Read stores from a copy; never run a script or probe against the real HOME (`~`); a reproduction runs on boat.dev (`~/projects/notes/topics/boat-dev.md`), at most one sandbox, deleted afterwards. About two hours; stop and report what is not determined rather than widen. Commit the findings file and any probe under `research/probes/issue-353-recurrence/` on your branch; no absolute home paths in committed files.

Use /researcher.

## Decisions (the human, 2026-12-06, card 2bef61a4 of coordinator 6123f1d3)

W0's findings: `research/issue-353-recurrence.md`. The human chose: both in-scope repairs now (W1); direct readers before transitive ones within catch-up (W2, row 011-492, an amendment to 011 C4 step 4); no change to the catch-up quiet wait or to source-path waits (they stay lookup-only); the Squawk-side points go to an issue on `hearsay-tools/squawk`, and daemons that die with the service that started them become a proposed row.

## W1 + W2: one worker, two rows, separate commits (slice)

One worker in the coordinator's worktree (one shared slot), W1 first. Test first in both: the failing test is the reproduction.

**W1, row 011-491: a dormant start keeps a killed daemon's queued files.** Research S7 and "What fits the approved scope" 1 and 2. (a) `deferredStart` commits every row with a null key, so `ledger.ts` `#write` writes `pending` null and the wake's handover (011 C4, task 011-33: "a predecessor's queued work is handed over whatever the policy") finds nothing. Seams: `src/core/daemon/runner-wake-open.ts:166-174`, `src/core/scheduler/bootstrap.ts:239-346`, `src/core/scheduler/ledger.ts` `#write`. Keep the predecessor's queued rows (or their ids) through any number of dormant starts until a wake hands them over, and a dormant start with such rows counts as work owed (it wakes). Test: a daemon killed with files queued; a dormant start stopped unwoken; a second start that wakes: the files are queued at their current keys. Also an unkilled clean stop with nothing queued still starts dormant. (b) `src/cli/wait/promotion.ts` `directPromotion` counts direct importers that are already current against `cap` (50); take only selected files still without a current result. Test: 60 direct importers, 55 current, 5 queued: all 5 promoted.

**W2, row 011-492: direct readers ahead of transitive ones in catch-up.** `src/core/scheduler/queue.ts` `sorted`: catch-up's class today is failing or not (`Number(entry.priority !== Priority.failing)`). Make it failing, then edited and direct as one class, then transitive, then never-run (coordinator, 2026-12-06, on the worker's request: keeps 011-22 done-when 7, a slow edited file does not delay light direct readers), keeping catch-up's unknown durations last within a class. Check the backlog tier's selection (C4 step 5) takes files in this order too. Tests: a catch-up of direct and transitive files where the transitive ones are shorter runs the direct ones first; failing still first; the first group and the turn rule unchanged.

**Owns:** the files above and their tests. Leave `docs/board/`, `spec.md` and `status.md` to the coordinator. No `pnpm run build`. **Done when:** both tests fail before and pass after; lint and typecheck clean; `squeal status --wait 60000 <changed paths>` read and reported; `test/harness/work-per-call.test.ts` if a hook path gains store calls. Final message: the commits, decisions the spec did not settle, any type change.

Use /worker.

## R1: repair after review FAIL (`reviews/wave-152.md`, candidate `8f1d8f12dd`)

One worker in the coordinator's worktree, on `cez/6123f1d3` (the review commit `ea3df590a3` on top). Read the review in full first: B1, B2 and S1 carry their reproduction recipes; turn each into a repository test that fails before the fix. Separate commits for B1, B2 and S1.

**B1 (proven).** `Ledger.keepPredecessorRows` writes the predecessor's whole row, key included, so a stored result at that key reads `current` while the dormant daemon has keyed nothing (status `knownFailureCounts.current` 1 after an offline source edit). Keep the obligation (which files were queued, and what the handover needs across two or more unwoken starts) without a key this start did not compute: a kept file reads stale or unknown with its pending mark, never current. Lead: write the kept row with a null key and `pending: "queued"`, and check what `handover`/`storeOwesAtStart` (`runner-wake-open.ts` ~166, D14.3) need from the old key; if the handover truly needs it across restarts, keep it outside the row that validity reads. No store schema change without asking me first. Test both an old pass and an old failure, a second unwoken restart and an edit while dormant, asserting the snapshot and header, not only rows.

**B2 (proven).** `baseline` starts `reach.direct` empty and `handover` returns group membership only, so a handed-over catch-up (and a large revision handled at baseline) queues direct readers as transitive. Supply the edited/direct classes from the runner's graph and the observed direct marks before `priorityOf`, for owed work only: classifying must not queue unowed lookup-only misses. Seams: `bootstrap.ts` (~254, 274, 322 `reachOf`), `handover.ts`. Test the review's stopped-predecessor interleaving (six 5 s direct, six 100 ms transitive: direct first).

**S1.** `dormant-remote.test.ts` runs `RUN_MISSING` through `groupPolicy`: make the W1 case lookup-only with an unowed file whose source changes too, asserting only the owed file runs.

Unchanged: the combined edited/direct class, failing first, unknown durations last, the four-tier turn, the quiet wait, 011-22 done-when 7, source-path waits. Owns `src/core/scheduler/{ledger,bootstrap,handover,runner-wake-open}.ts` and tests under `test/scheduler/`; ask before touching others. No board, spec or status edits; no `pnpm run build`. Done when: the new tests fail before and pass after, the review's passing probes still hold, lint and typecheck clean, `squeal status --wait 60000 <changed paths>` reported, and the touched tests also on Node 22.19.

Use /worker.
