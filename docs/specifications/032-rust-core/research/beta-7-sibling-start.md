# Beta.7: sibling startup (032-483, partial)

**Open.** The coordinator retained these interim findings from 433 and
483 on `af03e530a8` on 2026-12-22. The 483 worker stopped before its
report. No independent review of its controls or final verdict. The
coordinator removed the worker's disposable sandbox and verified absence.

## What the outage showed

**Reported by 433, installed experiment.** With A serving, B's attended
SessionStart returned 0 with empty output in 94 ms. The next `status
--full` showed no B registration in the store. No B trace, daemon Stats
or serving marker was sampled before the guests went down. A live waiter
is not evidence that the engine is ready.

B's write came after the outage, without a Before hook. The saved
registration time was 1,057 ms after the write. PostToolBatch reported
revision 0. The stored hash matched the edited file. No B guest, keys,
results or subsequent revision. Both stops returned 0. This supports
shutdown of A during loss with B active at stop, not proof of an edit
observed by B before loss or a failure to retire a second bound guest.

## Distinguishing a baseline from an edit

**Reported by 483, installed local controls.** At sync exit Stats could
already show an active registration and consumer while the initial hash
and listing were absent. Once ready, the first edit produced the expected
revision 1 failure at the current key on both Node versions, with the
normal prompt and Before hooks and also without them.

In one Node 26 negative control the driver wrote 6 ms after SessionStart
without a prompt or Before hook. The first saved hash included the edit
at revision 0. No run or pending work appeared in about 4.8 s. The
installed Claude table calls PreToolUse for every tool. This control did
not exercise that sequence or match the timing of the outage. It does
not establish that an eligible edit was lost.

**Inference.** The store alone cannot date admission. Record admission,
readiness, the previous hash, hook order and revision separately. Neither
an earlier accepted engine nor its absence is proved for B. Concurrent
startup behavior remains unresolved. No change to eligibility or deadlines.
