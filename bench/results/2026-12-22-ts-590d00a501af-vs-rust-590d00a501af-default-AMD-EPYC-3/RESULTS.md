# 032-435: candidate 9 reference and large fixture

**Passed, exit 0.** All twelve legs finished. Neither the R7 TS broad
miss nor the R8 TS code-count deficits recurred. This does not resolve
the separate [Rust stress failure](../2026-12-22-ts-590d00a501af-vs-rust-590d00a501af-default-AMD-EPYC/INCOMPLETE.md).

Worker @1825.191 for @1825, Squawk job `r9-ref`, fresh default four-vCPU
Boat, default profile. [Both inputs](meta.json) 0.2.0-beta.7, same clean
stamped HEAD. Before launch `git diff --exit-code` against the stamp was
empty for `bench/*.sh`, `bench/*.mjs` and `rust/shims/client/socket.mjs`.
Verified all 29 disk blobs including the shim staged as `clone-socket.mjs`.
[SHA-256 manifest](harness.sha256), paths from repository root. No changes
to the harness, deadlines, scoring or workload. No retries.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 590d00a501afe8b07e31dfb26066639193de36ab --rust 590d00a501afe8b07e31dfb26066639193de36ab --steps 24 --repeat 3 --cells ref,size-l
```

The three schedules used different machines and independent builds.
Same TS bundle, launcher and Rust archive hashes. Rust binary prefixes:
`673259657986` here, `0985f4352461` for `wt-3`, `f96612e59ba3` for
`load-50,stress`. Compare pairs within each schedule only.

## Sessions and startup

[Driver log](run.log). Twelve settled startups and twelve sessions, all
exits 0. Rechecked `checkSession`: no errors in 288 steps, 228 edits.
All 96 break and repair pushes matched. No hook took over two seconds
(maximum 1,776 ms). First reference pair: TS then Rust, eight pushes
each, 500 current passes each on the broad edit in 52.29 and 55.21 s.
All six `ref` waits selected exactly `test/m0.test.ts` to `test/m499.test.ts`
and passed. Baseline and final key digests `a41c1bd9` and `ddc78ced`.

First `size-l` pair, seconds after spawn:

| Leg | Inventory seen | First result seen | Settled at 2,000 current, revision 0 |
|---|---|---|---:|
| [Rust](cells/size-l@rust-590d00a501af-r1/cell.json) | 12.22–12.42 | 33.69–33.90 | 239.82 |
| [TS](cells/size-l@ts-590d00a501af-r1/cell.json) | 10.81–11.01 | 31.84–32.04 | 214.86 |

Every `size-l` step 23 selected `src/core.ts` and exactly `test/m0.test.ts`
through `test/m1999.test.ts` at revision 19. All six returned exit 0 and
2,000 current passes, none pending, stale, unknown or failed. That includes
`m10` **during** the named wait. All 19 edit hashes per leg match R6, R7
and R8, including the broad edit SHA-256
`f860ee688b9dc47a9c492bf34f224fae17eba48c418bdfd2e2bdde4022dfe440`.

In run order. Steal is cell-wide. Cold is the initial checkpoint, broad
is edit to verdict. `statsBusy` is per Rust startup, not measured for TS.

| Cell | Leg | statsBusy | Steal | Plain Vitest s | Cold s | Broad s | CLI stop ms |
|---|---|---:|---:|---:|---:|---:|---:|
| ref | TS 1 | n/a | 2.64% | 40.32 | 58.95 | 52.29 | 345.48 |
| ref | Rust 1 | 0 | 3.99% | 47.43 | 60.24 | 55.21 | 266.26 |
| ref | Rust 2 | 0 | 2.72% | 44.74 | 59.57 | 50.81 | 191.12 |
| ref | TS 2 | n/a | 0.47% | 38.01 | 54.21 | 47.07 | 342.32 |
| ref | TS 3 | n/a | 0.28% | 37.67 | 45.70 | 50.28 | 341.16 |
| ref | Rust 3 | 0 | 0.58% | 39.05 | 52.40 | 44.57 | 164.63 |
| size-l | Rust 1 | 0 | 2.65% | 159.18 | 238.33 | 188.89 | 255.84 |
| size-l | TS 1 | n/a | 1.42% | 149.72 | 212.89 | 209.95 | 369.78 |
| size-l | TS 2 | n/a | 0.98% | 156.07 | 195.16 | 182.48 | 342.69 |
| size-l | Rust 2 | 0 | 0.59% | 148.62 | 210.13 | 177.10 | 219.71 |
| size-l | Rust 3 | 0 | 0.68% | 133.49 | 187.29 | 203.51 | 264.72 |
| size-l | TS 3 | n/a | 0.70% | 157.64 | 197.28 | 204.11 | 365.68 |

## Store checks

The follow-up check and closed-copy proof passed. `bench/evidence.mjs`
checks the clone and root. `testProof` requires a nonpending latest-revision
key per path and one file plus six test passes from a single ended run
and producer per file, with matching observed revision. No inherited files
at either baseline or final. Rust also passed the witness check for each
path. Coverage verifies manifests against those keys, part hashes, source
blobs and coverage of all sources. Totals at both revisions 0 and 19:

| Cell | Current | Checks | Sources / counts | Complexity / CRAP / uncovered | Manifests | Parts |
|---|---:|---:|---|---|---:|---:|
| ref | 500 | 3,500 | 501 / 501 | 501 / 501 / 501 | 500 | 2,980 |
| size-l | 2,000 | 14,000 | 2,001 / 2,001 | 2,001 / 2,001 / 2,001 | 2,000 | 11,920 |

All CLI stops reported stopped, exited 0 and were not killed. All owners
exited and last samples were empty. No Rust owner, cleanup or writer
failures. No TS lock or store-process failures. All stores closed, store
and code integrity OK, zero foreign key violations, lint OK in Rust and
disabled in TS. All impact exits 0 for 500 or 2,000 files as appropriate.

## Earlier size-l controls

- R6 `20dc2fd4fe`: all three pairs passed. Same 11,920 coverage parts.
- R7 B3 `35d6e7f463`: TS first leg, 22.54% steal, plain Vitest 325.66 s,
  cold 342.24 s. At timeout 1,404 current and 596 pending including
  queued `m10`. Children still sampled at +43.72 s after hook Stop, not
  evidence of current results. Live and closed checks both failed on `m10`.
- R8 508 `252c7f0848`: TS first leg, 11.60% steal, plain Vitest 204.90 s,
  cold 278.85 s. At timeout 1,804 current and 196 pending. Both later checks
  cleared `testProof` and coverage but lacked one qualifying state each
  for CRAP and uncovered (2,000 of 2,001), not a proven missing test.
  Neither the function nor whether both deficits concerned it is known.

Both TS failures selected the same 2,000 paths at revision 19, then lost
the daemon before CLI stop. Stop exit 0 meant no daemon running. Stores
closed with clean integrity but neither has a final proof. Neither measured
Rust `size-l`. Retain both TS defects for later Rust checks under D13.
No TypeScript repair. R9 did not reproduce either failure on either backend.

Same TS bundle and launcher, Node 26.13.0, Vitest 5.0.3, Vite 8.4.0 and
coverage-v8 5.0.3. R9 `size-l` key digests match across its six legs
(`e47f473f` to `3c9a6107`), not R6–8 baseline `13cc8e61` or R6 final
`04896bb4`. The reason is unknown. Different machines. Neither CPU steal
nor plain Vitest timing establishes why a particular wait expired.

## Timing

[Paired means](scorecard.md), TS to Rust. Faster status, slower hooks.
No 15-point score drop. Both broad verdict ranges overlap.

| Cell | Score | Status p95 ms | PreToolUse p95 ms | PostToolBatch p95 ms | Broad s |
|---|---|---|---|---|---|
| ref | 83 to 91 | 219 to 57 | 124 to 128 | 148 to 353 | 50 to 50 |
| size-l | 66 to 78 | 266 to 167 | 108 to 349 | 301 to 1,362 | 199 to 190 |

Earlier complete reference pairs also showed slower mean Rust PostToolBatch
p95: R6 `d4861524bc` 113 to 272 ms, R7 `b71eb077bf` 212 to 271 ms
(overlap), R8 `ecc5038819` 125 to 342 ms. Not a speed comparison across
runs. Timing does not override the failed stress correctness checks.
