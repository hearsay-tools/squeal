# Probe: issue-161-live (row 011-493)

Moved. The probe became the regression test `test/scheduler/unlisted-test-file-relists.test.ts`
(row 011-493, W1). There the miss is made inside the Vitest instance, as the findings' first
hypothesis has it: the add's invalidation never reaches it, so its cached listing answers
without the file. The research version wrapped `testFiles` instead, which the adapter-side
check (`src/runners/vitest/unlisted.ts`) cannot see.
