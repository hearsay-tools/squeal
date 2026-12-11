# released-walk-provenance probes (throwaway)

The deterministic tests behind `../../released-walk-provenance.md`. Throwaway research code, not product tests. They were run on main `429157e2ce` (0.1.793 content, `f2ff4f02be` plus docs) on Node 26.13.0.

To run them again, copy the test file into `test/scheduler/` (it imports `./catch-up-fixture.js` and `./stored-packages-fixture.js` from there), then:

```sh
PROBE_OUT=/tmp/probe.txt timeout 600 pnpm exec vitest run --maxWorkers=3 test/scheduler/zz-probe-released-walk.test.ts
```

Each case appends one `PROBE <case> {json}` line to `PROBE_OUT`. Delete the copy afterwards.

| File | What it is |
|---|---|
| `zz-probe-released-walk.test.ts` | The cases P1 to P5b. A fake runner reads `src/a.ts` from disk inside its awaited `closure` call. A race hook writes other bytes, the walk reads them, then the original bytes are written back. Optional batches model the change feed: `between` (a batch for the file between the edit and the restore), `after` (a batch after the restore). |
| `results-node26.txt` | The `PROBE` lines of the final run (14 cases: 4 failed safety assertions, 10 passed). |

A failed safety assertion means "affected": the restarted start keys differently from a walk here, or a stored pass reads current where a walk here reads it stale. The control in each case deletes only the stored proof records (`test_file_list_package_views`, `test_file_own_walks` or `test_files`) and starts again.
