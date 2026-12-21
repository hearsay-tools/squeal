# Candidate 4: Rust stress failed before sessions (032-435)

**Correctness: FAILED.** The first Rust stress leg failed while the five
peers joined the cold owner. No stress edits or notices were measured.
Rust repetitions 2 and 3 and all three TS stress legs never started.
This blocks publication. [Decision 45436](../../../docs/specifications/032-rust-core/tasks/beta-7.md#decision-on-the-typescript-stress-baseline)
only concerns a TS broad-edit timeout. No retry or gate change.

Worker @1825.143 under @1825, Squawk job `r4hooks`:

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 4cee5957666c2bfbbbd032e31bc1d684412871ca --rust 4cee5957666c2bfbbbd032e31bc1d684412871ca --steps 24 --repeat 3 --cells ref,stress
```

[Metadata](meta.json) confirms both identities `0.2.0-beta.7`, Node 26.13.0,
Rust 1.100.1 release, jemalloc. Harness and socket shim at `569a301256`
match the staged commit. Default profile and budget on one disposable
default Boat (4 vCPU, 7.7 GiB, AMD EPYC, 6399.99 BogoMIPS). Job `r4scheduler`
measured the disjoint `size-l,wt-3,load-50` schedule on a separate machine.

## Stress startup, six worktrees at 100% CPU load

[Cell](cells/stress@rust-4cee5957666c-r1/cell.json) and
[process samples](cells/stress@rust-4cee5957666c-r1/samples.json) for
clone `00db9b1664b49dd1`. Times in ms from cell origin, rounded. The
registration column is on the daemon's own trace clock, not the cell clock.
Root IDs use `idOf` on each fixture path. Each host PID in `preStop.roots`
was sampled as a child of daemon PID 123355.

| Root | Worktree ID | Start call | Registered ms | Host PID | First to last host sample |
|---|---|---:|---:|---:|---:|
| wt0 | `d830da3b56814e01` | 5009–5266 | 11 | 123382 | 5309–104601 |
| wt1 | `24a0f4e69d7ee94b` | 99824–99969 | 94655 | 129585 | 100007–104904 |
| wt2 | `3b3d0dae1aae8fab` | 99969–100106 | 94799 | 129613 | 100113–105204 |
| wt3 | `8174839a39cc3155` | 100106–100307 | 94933 | 129644 | 100316–105506 |
| wt4 | `7252d98fcd743ed4` | 100307–100483 | 95140 | 129674 | 100521–105806 |
| wt5 | `fa8f56b4856af571` | 100483–100707 | 95328 | 129712 | 100735–106106 |

1. All six `start` calls exited 0 and reported the daemon spawned, listing
   in progress. That is not proof of six daemons or six ready roots. On wt0
   the store polls bounded publication at 14267–14469 and the first result
   at 44751–44957. The cold checkpoint exited 0 in 91344 ms, 500 files run,
   all current at revision 0. Status settled at 97823, quiet at 99824.
2. Each peer has a saved exit-0 status at revision 0 with zero test and
   code files. This required a successful live Stats read after the status
   command (`bench/bridge.mjs:78`). No peer has a settled baseline.
   The last common store poll began at 104277.
3. [Combined cell stdout/stderr](cell-stress@rust-4cee5957666c-r1.log):
   `Error: missing or invalid clone Stats` at `clone-socket.mjs:116`, via
   `bridge.mjs:46,78` and `paired-start.mjs:65,133`. `Promise.all` index 4
   maps to the wt4 settle loop. Stats is clone-wide. No evidence identifies
   wt4 as the cause. The harness did not retain the failing frame, its
   request timestamps, or that status call's output. No session file exists.
4. Cleanup **did** obtain `preStop` Stats. Server
   `ea149eb2ca2d0f2bfac93c3198850535` reported six active registrations,
   zero owner or cleanup failures. Only wt0 was ready. No peer had an
   inventory acknowledgement, publication, inherited file or execution.
   All six serial stops exited 0. The clone closed and store, code and lint
   integrity checks returned `ok`. `phases` and `shutdown` preserve stdout
   and stderr for starts, checkpoint and stops. None was killed.
5. PID `123355:287162` was present in the first 996 samples (5109–106207),
   absent in the final empty sample at 106246. These are sample bounds,
   not exact lifecycle times. The five concurrent settles began no earlier
   than 100706.96. The serial stops after failure took 1866.77 ms before
   the last sample at 106246.50. That leaves at most 3673 ms for peer
   settlement through failure, including any successful polls. This is
   shorter than the client's 5000 ms Stats budget and the 300 s settlement
   limit. The exception alone proves neither a timeout nor a daemon crash.

## Matched reference pairs only

All six legs exited 0, with no [gate errors](scores.json). Each completed
24 steps, including four correct break/fix pairs with both pushes and a
500/500 current broad pass. [Scorecard](scorecard.md) means over three
repetitions, TS to Rust: score 83 to 92, PostToolBatch p95 180 to 315 ms,
status p95 226 to 50 ms, broad verdict 53 to 46 s. No stress comparison.
