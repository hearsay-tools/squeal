# bench-ff-ci-export CI fast-forward setup fails before import

| Task | Status | Scope | Done when |
|---|---|---|---|
| bench-ff-ci-export restore the CI fast-forward benchmark without weakening certification | proposed (priority correctness follow-up, coordinator `ef199983`, 2026-12-13) | [011-304 comparison](../../../bench/results/2026-12-13-0.1.810-vs-0.1.811-default-AMD-EPYC-7/scorecard.md): all six `ff-ci` runs on 0.1.810 and 0.1.811 recorded 500 tests. Export rejected the inputs and wrote nothing. Import then failed because the file was missing. The fresh checkout may trip the unsettled-read rule in `src/core/ci/certify.ts` (018-107). The run retained no parts to prove this. | Compare immediate recording with recording after the input settlement window on the same fixture. Retain the parts. Fix the demonstrated cause and prove record, export and import succeed on stable inputs. Preserve rejection of moved or uncertified inputs and verify a paired `ff-ci` run. |
