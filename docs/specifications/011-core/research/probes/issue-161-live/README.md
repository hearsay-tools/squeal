# Probe: issue-161-live (row 011-493)

Throwaway. Not part of Squeal's suite; `vitest.config.ts` here includes only this probe.

`unlisted-add-stays-unlisted.test.ts` runs the real scheduler over a real Vitest adapter
(`test/scheduler/vitest-harness.ts`, fixture `barrel`). It wraps `testFiles` so the listing
after an added test file lacks it once (the stale answer of the live case), then lets the
runner list it again and edits another file and the missed file. It asserts the file is
listed after those edits.

Run from this folder:

    timeout 600 ../../../../../../node_modules/.bin/vitest run --config vitest.config.ts --maxWorkers=2

On HEAD 6fb3c8323d (0.1.760) it fails: `{ listsAfterAdd: 0, listed: false }`. The scheduler
never calls `testFiles` again after the add's revision. To keep it as a regression test, move
it to `test/scheduler/` and drop the `../../../../../../` import prefix.
