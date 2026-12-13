# Wave 6: an active owner can lose every turn

**Recommendation (inferred):** fix irrelevant peer invalidation at 032-74's
engine boundary, not the FIFO timeout in 032-60. Keep the shared evidence.
Reconcile when the evidence can affect this root. Test at the 032-67/68
journal and admission boundary.

All findings below concern [5655d1733d](https://github.com/hearsay-tools/squeal/tree/5655d1733d37294621683772c2ff5f76c7173e2d),
Node 26.13.0. Question: [032-60 and 68](../tasks/wave-6.md#032-60-and-68-backlog-fairness-question).

| Question | Answer | Evidence |
| --- | --- | --- |
| Does C need two slots or have lower priority? | No. Each alternative asks for one Local worker, same backlog class as A and B. | verified by experiment |
| Can A and B pass a continuously waiting equal C? | No, while its same-class interest remains live. Yes after even one no-ask turn, without waiting 250 ms. | verified by experiment |
| Can an active C make no progress? | Yes. A peer can repeatedly revoke C's readiness without changing any C key. | verified by experiment |
| Was this every missed turn in the smoke? | Not determined. The shared growth is real. The smoke did not record asks, withdrawals or their order against releases. | inferred |

## Smoke evidence (verified by experiment, supplied by 032-71)

A (main) and B (linked) ran `app`. C (linked) split the same paths across
`left` and `right`. Two slots, `status files` every 250 ms, no promotions or
edits. At 322 s A and B each had 116 settled and one running. C had two hosts,
500 queued, zero settled and `ready=false`. Local 2, reserved and unleased 0.
No reported problem, hold, conflict or impossible ask. At clone 567289–567297 ms
completed runs were 205/205/0. `dev.inventory.growth=205`; `observed.app`
was the sole `observed.*` row, with 205 entries. Bracketing main writer stats
were identical: 2,276 submissions, 2,273 commits, three fences, idle, depth
zero, no busy or failure counts. These are not measurements of waiter age.

## Where the turn goes (read in source code)

Rust paths below are under `rust/crates/`, abbreviated within each crate.

1. `squeal-engine/src/assembly/{config,plan}.rs`: one host part per node:test
   project, lane per part, `slot=Some(1)`. Initial unedited misses under
   `lookup-then-run-missing` enter `Backlog`. `squeal-scheduler/src/{plan,width}.rs`
   picks one file. On refusal it tries the next lane. C's second project
   gives a second chance, not a second reservation. `capacity/mod.rs` orders
   owners, not lanes. `Edit`/`Batch` outrank `Turn`/`Backlog`/`Slow`; edits
   normally bypass offers as Unleased. No promotion from passive status.
2. A terminal reply starts reconciliation, **not release** (`assembly/run.rs`).
   Module recording survives `runtimeInputs:false` (`src/runners/node-test/`
   `adapter-environment.ts`, `adapter-project.ts:observedOf`, `run/observed.ts`
   at repo root). Even the test's own path counts. `assembly/learn.rs` learns
   the report. `squeal-daemon/src/journal/batch.rs` merges its delta already
   at inventory commit, before results ack, and again with results.
   `inventory/shared.rs` advances the stamp only on growth. Two copies of the
   same `app` observation need only one increment.
3. `journal/mod.rs` checks before nonpending steps and again after commit.
   `squeal-engine/src/keying/observed.rs:merge_shared` invalidates on **any**
   new set member, even for an absent project. Yet `keying/plan.rs` looks up
   file observations by **project and path**. `app` is neither `left` nor
   `right`. Compare TypeScript `src/core/scheduler/keying.ts:regrowObserved`,
   which refreshes listed projects. `assembly/{learn,mod,drive,scan,writer}.rs`:
   growth requests reconciliation, resets to Dirty and fences readiness.
   Full observation, serial list/environment/closure calls across hosts,
   discovery fence, keying and inventory ack precede another normal offer.
   Further growth can restart discovery. `assembly/status.rs` still reports
   the queued phases. They prove a prior inventory, not a current waiter.
4. `squeal-daemon/src/registration/drive.rs` finishes a turn **every step**
   and again on commit. `Turn::finish` retains interest only on denial with
   no reservation and no active tier. A reconciliation step with no ask
   withdraws C immediately. A/B keep Local through result ack, then can ask
   again before C returns. There is no release notification. A denied plan
   proposes +2,000 ms, but `assembly/quiet.rs` does not cache denials. Capacity
   retries at +25 ms; the owner takes the earlier wake, sleeps at most 25 ms
   (pending writer poll 5 ms), not a bound on synchronous work.

**Other clocks (read in source code).** `State::first` removes waiters with
`expires <= now` on another offer, including one's own. Same-class renewal
uses turn-start time +250 ms. Class change rejoins at the tail. Neither clock
expires a grant. `status files` copies detail before the step, not a refresh,
lease renewal or 250 ms engine timer. `service/mod.rs` chooses 3 s settled
or earlier idle due; unready/running resets settlement. `quiet()` probes with
a synthetic grant, undoes the start and refuses to close runnable hosts.
The scheduler's 20 s cancellation quiet and 120 s catch-up delay are not
initial slot backlog (`queue.rs`, `runs.rs`). `squeal-watch/src/lib.rs`
also reconciles every 30 s. The 5 s journal request budget, 30 s host call,
1 s engine error retry and default 600 s **started** tier deadline are not
queue deadlines (`journal/queue.rs`, `assembly/{mod,drive}.rs`,
`squeal-policy/src/defaults.rs`).

## Controlled interleavings (verified by experiment)

Disposable `git archive` of the commit, bundled host, scratch SQLite only.
Used `squeal-daemon/tests/journal/fixture.rs` with detached peers. Drove real
`Journal`, `step_with` and `Capacity` in owner order, logging offers and
finishing against `active_tier()` after steps and acks. Injected monotonic
ms, holding time fixed across intermediate polls. Not socket timing or a
benchmark. Throwaway test target outside the worktree:

```text
SQUEAL_NODE=$(which node) CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked -j 1 -p squeal-daemon --test fairness -- --test-threads=1 --nocapture
test result: ok. 3 passed; 0 failed; 0 ignored
```

Four files per root, six checks each, per-file module importing `src/core.mjs`.
Same project split, baseline and disabled observation/coverage settings as
the smoke. All offers requested `Backlog`, `least=want=1`. Stamp 1 included
`left/0.test.mjs`, `src/m0.mjs` and `src/core.mjs`.

| Injected ms | Observation |
| --- | --- |
| 0, 50 | A/B take one each. Ready C denied lanes 0 then 1, retry 75. `quiet()` refused. |
| 75, 78 | Stamp 1. C sync revokes ready, two hosts, four queued, no ask. After both result acks A/B both reacquire. Settled 1/1/0. |
| 100, 125, 128 | Same with stamp 2. Settled 2/2/0. All four C keys identical after each rebuild. |
| 150, 175, 176 | Stamp 3 interrupts C again. This time finish C's rebuild **before** release. C asks and is denied again. |
| 178, 201 | Both peers denied despite two free slots. C takes lane 0 and settles a file. |

Separate one-slot expiry control, no intervening withdrawal: younger ask
at age 249 denied, at 250 granted.

**Minimal regression (verified by experiment, current behaviour).** One slot,
A and C only, `left/x.test.mjs` and `right/x.test.mjs`, one passing `node:test`
each, no local imports. Start both ready. At 0 A starts, C denied twice.
Drive A through learned inventory to pending results. At 25 C syncs, no ask.
Ack A. At 27 A wins again. At 29 C is ready and denied; at 54 the second
addition interrupts C. A drains at 2/0. With no further peer growth C takes
lanes 0 and 1 at 57 and 59, reaches 2/2, then quiet closes both hosts.

**Regression expectation and limits (inferred).** At 25 require C to keep
its place for provably unrelated `app` growth. At 27 A must not reacquire
ahead of C. Require C progress before A drains. Retain the union for future
configuration and restart. Keep a relevant-growth control that fences old
keys (`tests/journal/peers.rs`). Do not blindly preserve withdrawn waiters
or skip the stamp check. With continuing additions a repeatable schedule can
delay C arbitrarily; this does not prove permanent starvation after a finite
backlog. The smoke strongly supports this mechanism. Bigger inventories give
more opportunities for growth to interrupt serial discovery. But even two
files suffice. Only a trace
of sync, offers, turns and acks could apportion missed releases between
interrupted discovery, no-ask withdrawal and possible expiry.
