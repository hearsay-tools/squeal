# Candidate 4: scheduler cells (032-435)

**Correctness: PASS for this schedule only.** The separate [Rust stress
startup failure](../2026-12-21-ts-4cee5957666c-vs-rust-4cee5957666c-default-AMD-EPYC/INCOMPLETE.md)
still blocks publication. No retry or change to the harness or limits.

Worker @1825.143 under @1825, Squawk job `r4scheduler`:

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 4cee5957666c2bfbbbd032e31bc1d684412871ca --rust 4cee5957666c2bfbbbd032e31bc1d684412871ca --steps 24 --repeat 3 --cells size-l,wt-3,load-50
```

[Metadata](meta.json) confirms both identities `0.2.0-beta.7`, Node 26.13.0,
Rust 1.100.1 release, jemalloc. The harness and socket shim at `569a301256`
match the staged commit. Default profile and budget on a separate default
Boat (4 vCPU, 7.7 GiB, AMD EPYC, 7099.99 BogoMIPS). Both jobs used the
same Rust archive and TS plugin digests. The independently built Rust binary
digests differ. Compare only within matched pairs, not between machines.
The script dates the directory at fetch, not at benchmark start.

All 18 legs exited 0 with no [gate errors](scores.json). All 30 sessions
completed 24 steps with no wrong or late verdict, and all 240 break and
fix pushes arrived. Six broad edits reached 2000/2000 current, and 24
reached 500/500. Store and code integrity checks passed on both backends.

[Scorecard](scorecard.md) means over three matched repetitions, TS to Rust:

| Cell | Score | PostToolBatch p95 (ms) | Status p95 (ms) | Broad verdict (s) |
|---|---:|---:|---:|---:|
| size-l | 59 to 84 | 308 to 1244 | 280 to 167 | 195 to 189 (noise) |
| wt-3 | 75 to 91 | 133 to 558 | 186 to 72 | 134 to 107 |
| load-50 | 87 to 92 (noise) | 138 to 373 | 181 to 45 | 102 to 56 |

Rust returned status faster but took longer on PostToolBatch in all three
cells. The longest Rust hook was 1817 ms in `size-l`, below the 2000 ms
gate. The longest TS hook was 650 ms, also in `size-l`.
