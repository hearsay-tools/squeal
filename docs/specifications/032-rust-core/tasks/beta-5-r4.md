# Beta.5 follow-up: queue authority (review)

Use /reviewer, pinned to the dispatch SHA. Check the delta from
`5b05b619bff4` against `reviews/beta-5-fixes-r3.md` and
`research/beta-5-validation.md`. Apply 032 D15, 011 C15 and 019 D6.
Trace the whole path from wait selection through the new socket operation
to the scheduler. Challenge group eligibility, stale keys and revision
changes, broad release, mixed own and source paths, pagination, deadlines
and workload bounds. Check the parity fixtures still exercise delivery,
including overflow and a lost vote. Verify actual CI and benchmark inputs;
do not count a pending job or superseded run as passing.

Report proven blockers to the coordinator immediately. Commit only
`reviews/beta-5-fixes-r4.md` with the exact SHA, verdict, evidence and
limitations. No push, local heavy checks, product or installed-tool edits.
Coordinator owns CI, paired measurements and any release decisions.
