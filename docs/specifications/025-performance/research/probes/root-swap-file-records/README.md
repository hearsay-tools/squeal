# root-swap-file-records probes (throwaway)

The deterministic test behind `../../root-swap-file-records.md`. Throwaway research code, not a product test. Run on main `75048da471` (0.1.799) on Node 26.13.0 and Node 22.19.0, three runs each.

To run it again, copy the test file into `test/scheduler/` (it imports `./catch-up-fixture.js` and `./stored-packages-fixture.js` from there), then:

```sh
PROBE_OUT=/tmp/probe.txt timeout 900 pnpm exec vitest run --maxWorkers=1 test/scheduler/zz-probe-root-swap.test.ts
# Node 22.19:
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH PROBE_OUT=/tmp/probe22.txt timeout 900 pnpm exec vitest run --maxWorkers=1 test/scheduler/zz-probe-root-swap.test.ts
```

Each case appends one `PROBE <mode> {json}` line to `PROBE_OUT`. Delete the copy afterwards. On 0.1.799 the command exits 1: the `directory` and `symlink` cases fail their last (safety) assertion; `none` and `in-place` pass.

| File | What it is |
|---|---|
| `zz-probe-root-swap.test.ts` | Four cases over one closure list `[test/a.test.ts, src/a.ts]` (files only). `none`: no race. `in-place`: `src/a.ts` rewritten and restored inside the walk (the case row 025-65 guards). `directory` and `symlink`: the root's parent directory renamed aside, a stand-in giving `main/src/a.ts` other bytes, the original renamed back, all inside the runner's synchronous read. |
| `results-node26.txt`, `results-node22.txt` | The `PROBE` lines of the three runs per Node. |

A failed safety assertion means "affected": the next start keys differently from its control (the same start with only `test_file_list_package_views` deleted, what a walk here gives) and reads the old pass current where the control reads it stale.
