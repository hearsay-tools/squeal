# beta.5 R5 final confirmation: the deadline test on macOS

Topic: "R5 final confirmation", `README.md` in this folder, 2026-12-21.
Research only. No product, test, limit, benchmark or gate changed. No CI rerun.

- Code read at R5 `ac1358675531` and R4 `6f326fb8652b`. The worktree HEAD
  was `7958d79d66`. `GIT_NO_REPLACE_OBJECTS=1` was set throughout.
- Failing run: Rust CI `50722575118`, job `156517989007`, "Cargo (macos-26)".
- Experiment: one fresh disposable Boat `default` sandbox, 4 vCPU, BogoMIPS
  5099.92 (load1 0.3 at start), Node 24.22.1, Rust 1.100.1, debug test
  builds. It ran about 20 minutes (cap 30) and was deleted afterwards.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | What did macOS report? | Exit 3, `timeout`, reason `unsynced`, `waitedMs` 2503. The same final pass read `x.test.mjs` as `current` with a `pass` verdict. | read in CI log |
| 2 | Can the new pacing miss a verdict published in time? | **Yes.** On Linux, R5 returned `unsynced` for a pass published about 420 ms before the deadline. R4 settled in every run under the same conditions. | verified by experiment |
| 3 | Late fixture or too little proof time? | On Linux, too little proof time. The publication landed at about 2.07 s. The final pass read the pass but ran out of budget before its proof checkpoint. The macOS log cannot separate the two causes. | verified by experiment (Linux); not determined (macOS) |
| 4 | Smallest discriminating test, owner, cost, choices | See "Recommendation". | inferred |

## Findings

**F1. The macOS output proves only this much** (read in CI log). The report
comes from the last pass (`mod.rs:314`). That pass read the selection as
`current`, verdict `pass`, `byClass.current` 1, with `complete` true. So the
result was in the store at that read and `synced` was false. We cannot
date the read relative to the deadline. The log has no per-pass timing. It cannot show which `synced` condition
failed (`mod.rs:220`), so it cannot tell a missed proof RPC from a cut that
moved during that pass. The same job also failed
`status_at::live::regressions::simultaneous_zero_wait_runs_serialize_admission`,
and Rust parity run `50722575094` failed "Native hook processes (dev-first)".
Both are outside this topic and were not examined.

**F2. In both versions, the pass that coincides with publication is refused**
(verified by experiment, 16 of 16 baseline runs plus every delay run). The
first pass is the startup dormancy probe, capped at `SETTLE` 750 ms
(`mod.rs:130`). It always ended at 749 to 750 ms with "unexpected end of file"
or "timed out". The next pass's refresh blocks until the result publishes. Then
the `before` checkpoint still shows `pending` 1 ms later, while `proof` shows
`pass`, so `same_cut` fails and the pass is not synced. The daemon answers the
refresh slightly before its checkpoint reflects the result. Every reader is
correct to refuse that cut. It only costs a pass.

**F3. After that refusal, R4 looks again in 60 ms. R5 looks once more, at the
tail** (verified by experiment, Linux, no injected delay, n=8 per version,
versions alternated):

| | Refused pass (start to end) | Next pass | Settled at | Time left when settled |
|---|---|---|---|---|
| R4 | 827 to 2078 ms | 2138 ms | 2150 to 2187 ms | about 340 ms |
| R5 | 1762 to 2093 ms | 2438 to 2446 ms (tail) | 2457 to 2464 ms | **36 to 42 ms** |

R5 sizes the tail with `pace.rs:45-58`: it starts with the previous pass's work
plus `TAIL` 30 ms left. That work excludes the blocking refresh entirely
(`unrepeated`, `mod.rs:140` and `:296`). The tail pass is a plain pass, so it
makes a `Status` RPC (`mod.rs:138`) that the budget never counted. It also
re-reads the store and makes two checkpoint RPCs. All RPCs stop at the deadline
(`live.rs` `call`, `end`). If the tail pass costs about 40 ms more than the
measured work, the proof RPC fails and the wait reports `unsynced`. The probes
also added a little work to the refused pass, which enlarges R5's reserve, so
the uninstrumented margin may be smaller than 36 to 42 ms.

**F4. Adding latency to the plain `Status` RPC reproduces the macOS signature
in R5 only** (verified by experiment). The temporary probe slept before a
non-refresh `Status` call only. Refreshes and checkpoints were untouched.
Same sandbox, same binaries apart from the version, versions alternated:

| Added to plain `Status` | R4 | R5 |
|---|---|---|
| 0 ms | 8 of 8 settled | 8 of 8 settled |
| 45 ms | 4 of 4 settled (2195 to 2208 ms) | **3 of 4 `unsynced`**, exit 3, waited 2502 to 2508 ms |
| 70 ms | 4 of 4 settled (2215 to 2255 ms) | **4 of 4 `unsynced`**, exit 3, waited 2519 to 2526 ms |

In each failing R5 run, the tail pass started 2438 to 2442 ms after the CLI
started. Its selection read `Current` and its status read the pass. Its proof
checkpoint was missing with 0 ms left (at 45 ms), or its `Status` RPC timed out
(at 70 ms). That matches the macOS outcome and reason, not the exact timing. In every run, the
fixture saw the release 1951 to 1971 ms after the CLI started. The cut stopped
moving by the next read, about 2.08 s after start.

A delay before *every* RPC did not reproduce it (fixed 20 ms, fixed 50 ms,
random 0 to 60 ms; 15 of 15 settled per version). That delay also slowed the
refused pass enough for its cut to settle, so it changes the race it measures.

**F5. Why macOS might pay that extra cost** (inferred). The macOS job ran 280
CLI tests in 294 s on a hosted runner. Each test drives its own daemon and Node
runs. Under that contention, a 30 ms cushion plus one uncounted RPC is a margin
of tens of milliseconds. A late publication on macOS (a slow Node exit or a
slow daemon write landing inside the tail pass) would print the same JSON.
Nothing in the log decides between them.

**F6. Scope of the risk** (read in source code). The experiment exercised `squeal status --wait`
with paths. The loop also handles unnamed waits (`status.rs:46`,
`status_wait/mod.rs:105`); those were not tested. Hooks and `--at` do
not use this loop. The case is a
named wait whose result publishes in its last second, after the passes have
moved to one a second. Then the result depends on one tail pass finishing
inside about 30 ms of cushion. 011 C15 says "A wait's last read judges its
files as of its deadline." R5's last read did see the pass and still reported
no verdict.

## Recommendation

Treat this as a proven R5 defect, not a slow macOS fixture. R5's single tail
pass can drop a result published hundreds of milliseconds before the deadline.
The trigger is a final pass about 40 ms slower than the cost the planner
measured. R4 had time to confirm in these runs because it looked again after 60 ms. No repair was
made. A fourth wait repair is not authorized.

- **Smallest discriminating test (product).** The same
  `a_result_in_the_last_second_settles_the_wait` scenario with a fixed 70 ms
  added to the non-refresh `Status` RPC. This is the F4 probe as a
  dev-harness-only seam. At 70 ms, all four R5 runs failed and all four R4 runs passed. A pure
  `pace.rs` simulation can show the same gap: a refresh pass followed by a tail
  pass that pays one extra RPC. Cost: one small test seam plus one test, about
  an hour, with Linux CI only.
- **Smallest discriminating test (macOS cause).** One macOS run of the
  existing test with per-pass timings in the assertion message (stderr is
  already captured). It needs a test edit and one CI run (about 12 minutes),
  so it was not done here. If the failure recurs, it could distinguish
  insufficient proof time from late publication. It does not change the product finding.
- **Likely owner.** The 032 beta.5 R5 status-wait repair (W1 and W2, parent
  coordinator `@1825`): `rust/crates/squeal-cli/src/status_wait/{mod,pace}.rs`.
  F2's refresh-before-checkpoint ordering is daemon-side. It is harmless alone
  and is not the defect.

**Choices for the human** (costs inferred from F3 and the R5 pacing numbers
in `status_wait/NOTES.md`):

1. **Hold R5 and authorize a bounded fourth wait repair.** Candidates: count a
   plain `Status` RPC in the tail reserve and raise `TAIL`; or allow two or
   three tail passes at the 60 ms base in the last 200 ms; or allow one
   base-cadence re-look after a pass whose selected file changed between its
   `before` and `proof` checkpoints. Each adds at most a few store reads per
   wait that reaches its deadline. That keeps most of R5's gain: client CPU
   fell from about 2.2 s to 0.17 s per 20 s wait.
2. **Keep R5 blocked pending more evidence.** Do not ship with a known
   failure or relax the deadline assertion.
3. **Revert wait pacing to R4's 60 ms cadence.** R4 confirmed the result in these runs, but it used about 13 times as
   much client CPU in the earlier held-directory probe.

## Open questions for the human

1. Authorize the fourth repair, hold, or roll back the pacing change?
2. Should one macOS run with per-pass timings be spent to name the macOS
   cause? It does not change F3 and F4.

## Sources

- R5 `ac1358675531`: `rust/crates/squeal-cli/src/status_wait/mod.rs:130-140,
  176, 214-220, 296-314`, `pace.rs:19-64`, `live.rs` (`call`, `status`,
  `checkpoint`), `NOTES.md` "Pacing", `tests/status_wait/pace.rs:91-106`.
- R4 `6f326fb8652b`: `rust/crates/squeal-cli/src/status_wait/mod.rs:282-308`.
- Spec 011 C6 (row 011-42, one poll a second) and C15 (last read at the
  deadline). Spec 032 D15. `reviews/beta-5-r5-early.md` W2.
- CI: https://github.com/hearsay-tools/squeal/actions/runs/50722575118 (job
  `156517989007`). Rust parity run `50722575094`.
- Probes (throwaway, not committed, run only on the deleted sandbox):
  - Per-pass stderr lines in `status_wait/mod.rs`: refresh flag, RPC
    durations and errors, `before` and `proof` presence, each `synced`
    condition, file validity, time left.
  - An optional sleep before the plain `Status` RPC in `live.rs`.
  - A copy of the R5 test file in both trees, with a never-failing
    `probe_last_second` that records the fixture's release time.
  - The R5 test file added to R4 needed one `mod pace;` line.
