# Beta.5 follow-up: repaired candidate (review)

Use /reviewer, pinned to the exact candidate SHA in the dispatch. Read the
R1 and R2 reports in `reviews/beta-5-fixes-r{1,2}.md` and
`research/beta-5-validation.md`. Review the delta from `1e069df9e27d` against
032, especially D15, and named waits (011 C15). Check B2 vanished-owner
conflict without bypassing admission and N1 settled setup without masking a
changed tail. Challenge the new source waits: queue vs stale, phase pagination
past 2,048, keys and withdrawals, directory/own/source overlap, remote wake,
promotion cap and deadline. Verify the new tests run in parity CI. Treat the
multi-file benchmark as a correctness gate and record pending measurement
under its actual inputs, not as evidence for another SHA.

Report proven blockers immediately to the coordinator. Commit only
`reviews/beta-5-fixes-r3.md` with the exact SHA, verdict and actual evidence;
no push, product edits, or changes to installed tools. Coordinator owns CI,
paired benchmark and release coordination. Heavy verification only on Boat.
