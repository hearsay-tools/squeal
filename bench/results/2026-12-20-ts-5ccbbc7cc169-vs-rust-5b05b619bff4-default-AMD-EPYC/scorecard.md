# Squeal paired benchmark (squeal-pair/1)

ts-5ccbbc7cc169 vs rust-5b05b619bff4 · default · Node v26.13.0 · AMD EPYC
Calibration SHA-256 (MiB/s): 2172/2251/2224. Installed: {"p500":{"vitest":"5.0.3","vite":"8.4.0","@vitest/coverage-v8":"5.0.3"}}

**Correctness: FAILED**

- ref@ts-5ccbbc7cc169-r1 outside healthy limits: hook.preToolUse.p95 303 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 407 ms (healthy ≤ 80 ms); cmd.status.p95 445 ms (healthy ≤ 300 ms); cmd.statusJson.p95 488 ms (healthy ≤ 300 ms); cmd.runAll.overhead 1.65 x (healthy ≤ 1.30 x); session.verdict.p50 3206 ms (healthy ≤ 3000 ms); session.verdict.p95 10523 ms (healthy ≤ 10000 ms); store.longWrites 4 (healthy ≤ 0)
- ref@rust-5b05b619bff4-r1 outside healthy limits: hook.preToolUse.p95 172 ms (healthy ≤ 80 ms); hook.postToolBatch.p95 393 ms (healthy ≤ 80 ms)
- ref@rust-5b05b619bff4-r2: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/ref@rust-5b05b619bff4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- ref@ts-5ccbbc7cc169-r2: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/ref@ts-5ccbbc7cc169-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- ref@ts-5ccbbc7cc169-r3: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/ref@ts-5ccbbc7cc169-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- ref@rust-5b05b619bff4-r3: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/ref@rust-5b05b619bff4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-5b05b619bff4-r1: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/wt-3@rust-5b05b619bff4-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-5ccbbc7cc169-r1: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/wt-3@ts-5ccbbc7cc169-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-5ccbbc7cc169-r2: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/wt-3@ts-5ccbbc7cc169-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-5b05b619bff4-r2: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/wt-3@rust-5b05b619bff4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@rust-5b05b619bff4-r3: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/wt-3@rust-5b05b619bff4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- wt-3@ts-5ccbbc7cc169-r3: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/wt-3@ts-5ccbbc7cc169-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r1: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/stress@ts-5ccbbc7cc169-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-5b05b619bff4-r1: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/stress@rust-5b05b619bff4-r1/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-5b05b619bff4-r2: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/stress@rust-5b05b619bff4-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r2: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/stress@ts-5ccbbc7cc169-r2/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@ts-5ccbbc7cc169-r3: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/stress@ts-5ccbbc7cc169-r3/cell.json'; missing leg or unmatched clone, keys, work or edits
- stress@rust-5b05b619bff4-r3: ENOENT: no such file or directory, open 'bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/cells/stress@rust-5b05b619bff4-r3/cell.json'; missing leg or unmatched clone, keys, work or edits

## Matched repetitions

| Cell | Metric | ts-5ccbbc7cc169 | rust-5b05b619bff4 | Δ% |
|---|---|---:|---:|---:|

## Diagnostics (not compared)

- ref@ts-5ccbbc7cc169-r1: {"lockFailures":0,"storeExecutionMs":6481,"hookWriteWait":{"seen":true,"taken":54,"p95MaxMs":39,"maxMs":39,"longWaitsMs":[]},"sqliteBusyUs":null}
- ref@rust-5b05b619bff4-r1: {"windows":{"stop+0":{"main":{"commits":250,"committedChanges":530509,"busyAttempts":0,"busyUs":0,"waitUs":45098,"checkpointBusy":2,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":280,"committedChanges":34465,"busyAttempts":0,"busyUs":0,"waitUs":107119,"checkpointBusy":1,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}},"preStop":{"main":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"code":{"commits":4,"committedChanges":1878,"busyAttempts":0,"busyUs":0,"waitUs":113,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0},"lint":{"commits":0,"committedChanges":0,"busyAttempts":0,"busyUs":0,"waitUs":0,"checkpointBusy":0,"holdsOver250ms":0,"writeHoldsOver250ms":0}}},"sqliteBusyUs":0,"busyAttempts":0,"checkpointBusy":3,"committedChanges":660403,"waitUs":210407,"holdsOver250ms":0,"recentHolds":{"main":[],"code":[],"lint":[]},"maxHoldUs":95497}
