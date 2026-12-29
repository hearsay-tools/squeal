PASS 72b904956e3d18f5bca644909f1d2c56ed2f832c

## What I did not test

Linux x64 GitHub runners only. These are isolated public `WorktreeEngine`
experiments with real Vitest and node:test processes, not daemon/store/CLI
transport or hook-delivery tests. No host Squeal, live store or boat.dev was
used, as the brief requires. No full suite, macOS/ARM, installed package,
remote execution/outage, multiple daemon worktrees, used-store migration,
notification counts, memory or CPU benchmark is claimed. Exact-head
full-suite CI is unavailable; this PASS is an independent focused review,
not release verification.

A's `sessions` cell is two public asks, not two client processes. `timeout`
expires a promotion deadline, not a CLI connection or a withdrawn client.
The `edited` cell requests A itself; unrelated B is not an entitlement in
that cell. The manual `group` cell does not establish a timely group verdict:
B stays non-current for the one-second observation on **both** sides and
then drains. The two-project/mixed-runner C cells also have no B-current
observation in their one-second window on either side. They prove final
outcomes and replay selection, not named-wait latency or fairness there.

B uses one published real inventory file and three synthetic scheduler files,
fixed keys, fast/manual/commit policies, and manually stepped scheduler runs
and saves. It does not generate edits, new keys, real runner/store execution,
remote grants, arbitrary group configurations or real engine restarts.
Its restart replaces the scheduler and re-enqueues the four fixed works;
withdrawals are `forget`/`unlist`, not client cancellation. Per-sequence
hash equality is evidence for the recorded observations, not exhaustive state
or liveness equivalence.

C compares final per-file pass/fail with plain runners and requires every
listed file current. It does not compare full diagnostics, notification
history, keys or intermediate payloads. Clocks are sampled every 4 ms and
base/head generally use different GitHub machines. Small timing differences
are not paired speed proofs. Plain Vitest exit 1 is expected for broken final
trees. No product failure was retried into a pass; fixture failures remain
recorded below.

## Inputs and exact checks

Base `a58efe197f109949032062a27017e76e77d1c553` (beta.248 sources).
Head `72b904956e3d18f5bca644909f1d2c56ed2f832c`.
`GIT_NO_REPLACE_OBJECTS=1` was exported for git calls and in every probe
workflow. Entry and pre-report `git rev-parse HEAD` matched head; the tree was
clean. `git diff --check <base> <head>` exited 0. The cockpit's dependency
installation was not repeated locally. No candidate repair was made.

The review covers the range independently against the brief, 032 D15 and
011 C4/C15. The earlier two-round report is `reviews/row-1110-one.md` on
origin/main. Its second-round blocker was an explicit join made before the
edit, while B was Running. That join must survive publication and save.

All heavy work was dispatched as `rust.yml` on
`cez/60735288-rev-one3-probes`, using full checkout action SHAs and pinned
base/head refs. Raw logs and actual `test result` lines were read.

[Run 52441025964](https://github.com/hearsay-tools/squeal/actions/runs/52441025964)
checks the **unmodified exact head** on Node 22.19.0 (job 162223846380) and
26.13.0 (job 162223845928):

```text
pnpm run lint                         exit 0; 5668 files; no fixes (12s / 11s)
pnpm run typecheck                    exit 0
pnpm run build                        exit 0; clean git status
cargo fmt --check                     exit 0
cargo clippy --locked -j 4 -p squeal-engine -p squeal-scheduler --all-targets -- -D warnings
                                      exit 0
cargo test --locked -j 4 -p squeal-scheduler
                                      317 passed; 0 failed; 1 ignored, per Node
cargo test --locked -j 4 -p squeal-engine --lib assembly::host::facts::tests::demand:: -- --nocapture --test-threads=1
                                      1 passed; 0 failed, per Node
cargo test --locked -j 4 -p squeal-engine --test assembly discovery::cut_wait:: -- --ignored --nocapture --test-threads=1
                                      16 passed; 0 failed, per Node
cargo test --locked -j 4 -p squeal-engine --test assembly discovery::hint_cut:: -- --ignored --nocapture --test-threads=1
                                      9 passed; 0 failed, per Node
cargo test --locked -j 4 -p squeal-engine --test assembly discovery::kept_walks:: -- --ignored --nocapture --test-threads=1
                                      7 passed; 0 failed, per Node
```

The demand test exercises seven entry points, before/after edit and
queued/running (28 internal cases). Piped tests use `set -euo pipefail` and
require real result lines. Grep echoes of result lines are not extra tests.
Lint has existing warnings. The available exact-head workflow list contains
only Private material 52438945910, successful. No full-suite pass is inferred.

## A. Requests beside an identified late cut

The probe `discovery::review_b1_two::requests_beside_one_delayed_cut`
starts automatic background baseline work, causes a whole listing beside it,
then edits A's import. It holds the old completion frame, repeatedly asserts
that **that exact flight** remains active beyond 2.1 s, and requires the
whole inventory ready before the request/release. Edited A then waits on a
separate gate for one second. B is fast and unchanged. After release it
requires whole inventory, all four files current and A's expected failure.

[Run 52443145429](https://github.com/hearsay-tools/squeal/actions/runs/52443145429)
(probe `5ed0c05017022b8cf6bea21ef7a5138db4a6eab7`, binaries built at
`e640f7640e96b4a1d2dfa478f0bcc802f4b154c8`) supplies 15 cells.
[Supplement 52443628735](https://github.com/hearsay-tools/squeal/actions/runs/52443628735)
(probe `fd45504aab47e0d0e440ea46db2bb41f94fb536a`) supplies `before`
and `answered`. Each has ten rounds **per side**: 170 base + 170 head,
340 all-current ending rows, zero unfinished accepted rounds.

B-current milliseconds after releasing the old completion, median [min,max].
A remains blocked during these observations. Dash means not observed in the
one-second window, not a zero or a timeout verdict.

| Cell | Base B ms | Head B ms | Head partial replay / 10 |
| --- | ---: | ---: | ---: |
| after | 61.5 [58,67] | 61 [58,63] | 0 |
| before | 475 [445,507] | 464 [455,515] | 0 |
| again | 63.5 [61,67] | 64 [60,70] | 0 |
| again_before | 65 [61,67] | 65 [65,70] | 0 |
| forced | 61.5 [59,67] | 63 [59,68] | 0 |
| all | 65.5 [64,71] | 63.5 [61,66] | 0 |
| two | 59 [57,65] | 63 [59,64] | 0 |
| awaited | 58.5 [57,64] | 68 [63,72] | 0 |
| group | — | — | 0 |
| background | 58 [57,61] | — | 10 |
| background_join | 72 [66,86] | 64.5 [62,71] | 0 |
| background_join_before | 64.5 [60,69] | 69 [65,73] | 0 |
| timeout | 65.5 [64,75] | 69 [62,75] | 0 |
| answered | 0 [0,0] | 0 [0,0] | 10 |
| edited | 69 [66,72] | 59 [58,63] | 0 |
| sessions | 70.5 [66,90] | 60 [58,65] | 0 |
| second | 67 [63,72] | 72 [67,76] | 0 |

The before-edit **Running** join is `again_before`: B is current at median
65 ms on each side, before A enters at 209.5/241 ms. This closes the earlier
blocker's new dependency on the edited test. The separate queued `before`
case has B at 475/464 ms before A enters at 588.5/581 ms. No new request
waits behind the A gate in these cases. `awaited` is slightly later on head
(68 versus 58.5 ms), but current before A and without replay. This does not
establish exact wall-clock parity on separate runners.

`background` is the negative control: head replays in 10/10 and puts ordinary
unrequested B aside; base does not. A enters at 177.5/213.5 ms, so this tiny
fixture proves selection, not a speed gain. `answered` has B current at the
start of both clocks; head replays 10/10, proving a saved answer does not
permanently disable replay. B can become non-current again in that partial
inventory, which is not an outstanding request lost. `group` selects the
manual B; both sides leave it waiting, while unrequested C becomes current
at 63.5/58 ms. Do not read that cell as a positive named-group latency proof.

## B. No-edit differential sequences

[Run 52442299861](https://github.com/hearsay-tools/squeal/actions/runs/52442299861),
compare job 162230100453, uses both pinned production trees plus the same
branch-only `scripts/review-1110/random.rs` driver. The public engine calls
cover request, again, live-forced, backlog, awaited keys, groups and commit.
Scheduler calls cover admission, grant refusal, six run endings, accepted /
unstable / unknown or missing reports, fixed-key re-enqueue, forget/unlist,
replacement, promotion expiry, holds, cached results, idle/overload and file
end. Each trace records call returns, complete `Step` debug output and all
four entries' phase/revision/forced/second state after each operation.

```text
base: sequences=5000 operations=500000 starts=15445 cancels=84 finishes=10756
head: sequences=5000 operations=500000 starts=15445 cancels=84 finishes=10756
opcode_counts=[24831,24921,24846,24941,25025,25023,25008,25182,25068,25138,
               25126,25097,25037,25107,25097,24911,24972,24892,24943,24835]
base test result: ok. 1 passed; 0 failed
head test result: ok. 1 passed; 0 failed
R3_B_EQUAL_SEQUENCES=5000
```

All 5,000 per-sequence trace hashes match; zero observed admission, ordering,
cancellation or phase differences. The generator's limits are stated first.
This replaces the previous review's abstract Python queue model with actual
engine and scheduler calls; it remains a bounded differential experiment.

## C. Final-result comparisons

The `identified_late_cut` probe in 52443145429 gives 140 rows per side:
seven cases × two hold durations × ten rounds. Each original flight is
identified and active at two seconds. A second mutation occurs 2.5 s after
the first edit; its clock is fenced by a newer revision. Branch switch
changes file contents through a real fixture commit. Stop drains, shuts down
and starts a fresh scratch engine. Every final listing drains to current;
plain Vitest agrees on every reported file. Zero mismatches in all 280 rows.
Deletion ends with 59 files; the others with 60.

| Case | Hold ms | Base first ms | Head first ms | Base second ms | Head second ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| one edit | 3000 | 3245.5 | 3339.5 | — | — |
| one edit | 6000 | 6241 | 6343.5 | — | — |
| second save of A | 3000 | — | — | 724.5 | 753.5 |
| second save of A | 6000 | — | — | 3725.5 | 3756 |
| edit different B | 3000 | 3478.5 | 3441 | 977 | 759.5 |
| edit different B | 6000 | 6479 | 6442.5 | 3977.5 | 3762 |
| delete A | 3000 | — | — | 196.5 | 221 |
| delete A | 6000 | — | — | 197 | 221 |
| rename A | 3000 | — | — | 787 | 767 |
| rename A | 6000 | — | — | 3788 | 3766 |
| content-changing checkout | 3000 | — | — | 874 | 769 |
| content-changing checkout | 6000 | — | — | 3874.5 | 3778 |
| stop/start | 3000 | 8543 | 8834 | — | — |
| stop/start | 6000 | 11440 | 11727 | — | — |

Times are medians, from first edit or from the second mutation respectively.
Dash means that intermediate condition was not observed, not a lost final
answer. Head replays on 10/10 rounds per duration in cases 0,1,2,4,5; neither
side replays for deletion or stop/start. Unrequested background completion
can be much later on head: one-edit drain medians 3,246/22,334 ms (3 s hold)
and 6,242/22,333 ms (6 s hold). No requested verdict is measured by those
background drain clocks. The final-result requirement still passes.

The supplement runs `two_projects_and_two_runner_groups`: two Vitest
projects, or Vitest beside node:test, with ordinary/named work and 3/6 s
holds; mixed runners also get an explicitly cancelled-backlog variant.
Ten repetitions per combination and side give 120 rows per side, 240 total,
all with `old_active_at_2s=true`, 60 current files and `mismatches=[]`.
The 160 mixed-runner rows also have plain node:test exit 0. Explicit
cancellation is recorded separately from natural edit cancellation; a held
flight alone does not prove that the edit cut that flight.

Two-project ordinary work replays on head in all 20 rounds, while the named
variant does not. No mixed-runner variant replays. In the two-project
ordinary case, edited A's median current time is 3,456 → 3,305 ms with a 3 s
hold and 6,467.5 → 6,309.5 ms with a 6 s hold. These small unpaired
improvements (151/158 ms) are not the repository-scale target gain.

Across C: **260 final comparisons per side, 520 total, zero mismatches**.
No claim is made about an unobserved one-second named verdict in topology
cells; both sides need the subsequent drain.

## Five mutation controls

Run 52441025964. Four named scheduler tests are on the probe branch in
`scripts/review-1110/lifecycle.rs`; the replay test is on the candidate.
Every unmutated control reports `ok. 1 passed; 0 failed` and every mutation
reports `FAILED. 0 passed; 1 failed`, cargo exit 101. Compile failure is not
accepted as a kill. The script asserts each replacement applies.

| Mutation | Named red test |
| --- | --- |
| Never set `explicit` | `join_records_live_demand` |
| Do not clear it after a result | `unknown_result_clears_demand_before_same_key_requeue` |
| Do not carry named batch over rekey | `named_batch_keeps_demand_over_rekey` |
| Remove awaited-key comparison | `stale_await_key_is_not_demand` |
| Replay without `has_request` | `discovery::cut_wait::late::waiter::named_and_queued_before_the_edit` |

## Source audit and notes

`Entry::explicit` feeds only `has_request` and its own lifecycle. Existing
`requested`, batches, lanes and admission remain separate. `ask_again`,
`join`, matching-key `await_result` and commit asks set it. Same-key `keep`
preserves it; queue replacement additionally carries named batches and
eligible forced queued asks over rekey. An ordinary joined key does not
follow a different key. Running file end is not save. Accepted or terminal
unknown/lost completion clears it; refused queued and not-started work
keeps it. Rest wake clears it; forgetting or cached replacement removes the
old entry. Set-aside/take-back retain the keyed entry.

`await_files` passes each caller's key, so a stale reader cannot mark a new
key explicit. `request_local` validates the full ID list before mutation;
its new Running branch records demand and continues without enqueue,
forcing or changing counts. Forced second looks and waited-aside runs
retain their own enqueue path. Promotion still uses the complete ID list.
`request_groups` retains its Running count and continue, adding only demand.
B tests the sampled observable consequences without edits.

Automatic baseline, edit and lane scheduling enqueue ordinary origins.
Run/checkpoint, named/forced/again/backlog requests, commit, keyed gathering
and reader promotion represent demand. Settings restart replaces the
scheduler but also clears the saved pick through `again`; a lost fact there
cannot enable this replay of the prior pick. The replay still obtains a
fresh listing, walks and keys. It stores names/reader references, not a
validated result. A new edit or restart discards the old pick. None of the
reviewed changes alters the wire, stored encodings, key inputs or verdict
judgement.

**Proven, nonblocking gain limit:** an expired promotion or withdrawn client
does not itself clear `explicit`. While that key is still queued/running,
`has_request` conservatively refuses replay. A's `timeout` head replays
0/10 while `background` replays 10/10. `begin_first` consumes the saved pick
before this refusal, so this edit may lose its replay even when the answer
arrives later. Result/save and rest/remove/rekey boundaries above end the
fact; the 28-case demand test and `answered` control establish these bounded
lifecycles. An indefinitely pending key can suppress gains indefinitely.
The brief calls a lost gain a finding, not a blocker. No wrong result or
permanently lost test was demonstrated by it.

**Plausible, nonblocking gain limit:** automatic remote recovery can call a
request path for unknown retries and conservatively mark demand. No remote
experiment establishes its frequency or effect. Do not claim unattended
remote gain from these local fixtures.

## Speed evidence and attribution

My main 60-file one-edit case shows **no speed win**: base/head first-current
medians are 3,245.5/3,339.5 ms and 6,241/6,343.5 ms for 3/6 s holds. A's
four-file ordinary control also starts edited A later on head. My small
two-project comparison above is mildly faster, but is unpaired. These
fixtures establish replay and request safety under their limits; they do
not reproduce the large intended tail improvement.

The following is **the author's evidence, not my independent measurement**.
On `cez/60735288-own-245-bench`,
`research/own-one/README.md`, “Paired timing”, links
[run 52418852511](https://github.com/hearsay-tools/squeal/actions/runs/52418852511).
For a one-file fix after a late cut in Squeal's own **2,956-file** repository,
12 paired delayed fixes have hook medians **18.2385 s base, 7.781 s FIRST
form**, 12/12 faster; median paired change **−9.449 s**. The difference of
medians is 10.4575 s; it is not the paired statistic. That comparison uses
beta.247 base `acb98be80c` and first form `2303738a5a`, not this review's
base/head. The same author's “Repeat with the request kept on its key”
links [run 52439780149](https://github.com/hearsay-tools/squeal/actions/runs/52439780149):
third form `72b904956e` on beta.248 sources, **unpaired** 12 delayed fixes,
median hook **7.967 s**, all 12 start the one-file edit before saving the cut
group, all 48 edits agree with plain Vitest. The earlier 18.2385 s baseline
is not simultaneous. The 60-file fixtures here are too small to reproduce
that repository-scale confirmation backlog. This review does not certify
those author timings as a new independent paired comparison.

## Fixture failures retained

52441025964's A/B/C probe build failed on a branch-only `str.as_str` call;
exact checks and mutations ran separately and remain valid.
52442299861's A/C jobs could not create `Scratch` because artifact-only jobs
lacked compiled `CARGO_TARGET_TMPDIR`'s `rust/target/tmp` parent. Its B
comparison is valid. The subsequent workflow creates that directory.

In 52443145429 both `before` jobs found B Running instead of the fixture's
expected Queued; both `answered` jobs lacked a held completion. All twenty
initial topology jobs timed out in the marker setup, before producing a
measurement row. The original marker required completed B0 even though a
cancelled report can omit it. Those failures occur on base and head and are
not passed measurements. The supplement uses separated fixture timing to
queue B, lets the initial answered request avoid a protected following turn,
and holds any completion frame while still asserting the **identified old
flight** active after two seconds. It compiles the same production inputs.
No candidate change is hidden by the supplement. Cancelled/superseded
52440721059 and 52443455241 contribute no claimed measurement.

## Verdict and next inputs

Zero proven blockers, zero required should-fixes or nits; two nonblocking
gain limits above. No wrong/lost final result, crash or newly demonstrated
request dependency on an unrelated edited test was found. The prior
before-edit Running-join blocker is closed in the bounded experiment.
Keep the Running-before-edit, queued-before-edit, answered and unrequested
controls together. Preserve the keyed save lifecycle, fresh listing/key
checks and caller-key comparison. Remote/client-disconnect timing and the
topology named-latency gaps remain unverified. Full exact-commit Linux CI
and release checks remain the coordinator's gates.
