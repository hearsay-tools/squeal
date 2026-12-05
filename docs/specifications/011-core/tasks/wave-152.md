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
