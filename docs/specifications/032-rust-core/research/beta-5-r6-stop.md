# Beta.5 R6: first edit after an ordinary stop (032-362)

Researcher findings for topic "R6 first edit after ordinary stop" in
`README.md`. Source read at R6 pre-handoff `33725b546b` and TypeScript tag
`squeal--v0.1.812` (tag `adaecd7552`, commit `ace84ed8f3`). Evidence read: `beta-5-r6-start.md`
(032-352), `beta-5-r6-start-repair.md` at `3d7b163088` and the red fixture
`first_edit.rs` at `9afcfb8263` (032-356). Experiments ran on one disposable
default Boat sandbox (4 vCPU, BogoMIPS 8583.87, 4 KiB `dsync` write 0.4 ms,
Node 24.22.1, release build of `squeal-cli` at `33725b546b`). It ran for
8 minutes (08:42 to 08:50 UTC) and was deleted afterwards. All state lived
under a fresh `/tmp` directory per run, with `HOME`, `TMPDIR` and
`XDG_RUNTIME_DIR` pointed there. Nothing touched a live host.

**Decision after the experiments (2026-12-21, 16784).** The human chose (b). The contract described in the findings below is the one before the amendment to 011 C4 and 032 D15. The released TypeScript behaviour has not changed.

**Verdict.** On `squeal--v0.1.812`, the first edit after an ordinary `squeal
stop` does not run and is not told under the default `lookup-only` baseline.
This holds with zero results, with a prior pass for the same file, and after
a healthy start. No late daemon is needed. The contract requires exactly this
(011 C4, row 011-30). R6 runs that edit and tells it once whenever the root
had been registered before the stop. In these cases R6 missed it when no earlier
registration stored the root's ledger, which is 356's late-Ready case. The
difference between 352 and 356 is that ledger, not results and not the stop.
R6's behaviour after a warm stop is a parity difference from stable, and
two engine tests require it.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Does the first edit after an ordinary stop run and report once on 0.1.812? | No. It is detected as a change but not run, and told 0 times (4 of 4 runs). `squeal status` names it with `squeal retry`. | verified by experiment, read in source code |
| 2 | What does the contract require? | C9: the first boundary whose tree print differs lifts the stop and ensures a daemon. C4: under `lookup-only`, that daemon leaves the edited file as a miss with nothing queued, unless the miss was handed over, resumes a rest, is a dormant remote's live edit, or is a held failure. An ordinary stop is none of these. | read in official docs (spec) and source code |
| 3 | Is a healthy ordinary stop with no delay enough? | On 0.1.812, yes: it loses the edit by contract. On R6, no: the edit ran and was told once in 5 of 5 runs, including a stop 0.1 s after SessionStart. | verified by experiment |
| 4 | Why did 352's stop control pass and 356's fail? | 352 registered the root before the stop. 356 stopped a daemon that never registered it. R6 queues a stopped-time edit only when the restored ledger shows the path changed. With no ledger rows, the first observation is an initial seed, not a change. | read in source code, verified by experiment |
| 5 | Can a prior ledger without a prior pass suffice on R6? | Yes. Zero results, healthy start, stop, edit: ran and told once (2 of 2 runs). | verified by experiment |
| 6 | Do existing Rust tests require the divergence? | Yes, two engine tests in `tests/assembly/ignored_seed.rs` (below). The red 356 control instead expects a run even without prior rows. | read in source code |

## Runs

Fresh repository seeded as `tests/daemon/mod.rs` `seed` (one passing
`x.test.mjs`, `node_modules`, no `baseline` key, so `lookup-only`). Each run:
SessionStart, then 3 s, then an optional step and a stop. After that,
UserPromptSubmit (interactive), PreToolUse(Edit) and an immediate failing
write. Then up to 10 PostToolBatch calls 1.5 s apart, stopping two after the
first telling, followed by Stop and stop-slow. Each hook was killed at its
`hooks.json` timeout. R6 ran the shipping binary (`squeal hook claude-code
<event>`, runner host = the tree's committed `dist`). 0.1.812 ran its own
committed `plugins/claude-code/dist/<event>.mjs` and `dist/cli/squeal.mjs`.
The waiter was not run. "Told" counts hook outputs naming the failure.
"Ran" means a stored `fail` result exists.

| Case | 0.1.812 ran / told | R6 ran / told | Revision after the edit |
|---|---|---|---|
| No stop (control) | yes / 1 (batch 0) | yes / 1 (batch 0) | `watch` |
| Ordinary stop, zero results | **no / 0** (2 runs) | yes / 1 (batch 1, 2 runs) | `start`, `changed x.test.mjs`, both |
| Ordinary stop, prior pass of the same file | **no / 0** (2 runs) | yes / 1 (batch 1, 2 runs) | `start`, both |
| `stop --until-start` (control) | no / 0 | no / 0 | none |
| Stop right after SessionStart returns | yes / 1 (see note) | yes / 1 (batch 1) | TS `watch`, R6 `start` |

In the 0.1.812 stop runs, the second batch said "a daemon is validating again
at revision 1" (or 2). Nothing ran after that. Final status: "1 test file
never run at its inputs, nothing queued it (the baseline is lookup-only):
app: x.test.mjs; `squeal retry x.test.mjs` runs it once". With the prior
pass it said "last passed at other inputs" instead. The pull is honest; the
push never comes.

Note on the last row: 0.1.812's stop ran 0.17 s after SessionStart, while
the spawned daemon was still starting. It printed "No daemon running", and
the daemon then served the edit live (`watch` revision). That is C9's
"spawned in the stop's window" limit, not an ordinary stop, so it is not
evidence about this question. R6's SessionStart waits for Ready, so its stop
did stop a registered daemon.

## The four steps, kept separate

1. **Wake eligibility (C9).** Same on both. The stopped mark holds the
   tree print. PreToolUse comes before the write, sees the same print and
   starts nothing. The first PostToolBatch after the write sees a different
   print, clears the mark and ensures a daemon. This is
   `reference/commands.json:651`: "a hook starts one again at the next
   edit". It promises a restart. It says nothing about running that edit.
   An ordinary stop is not an unused-exit rest. It writes no
   `daemon-rest:` mark (only `lifecycle.ts:377` `markRest` does), so
   `resumesRest` is false.
2. **Baseline capture.** 0.1.812 reads the stored rows in `keys.bootstrap`
   (`scheduler/bootstrap.ts` `scan`). R6 restores the last registration's
   committed ledger rows into the engine (`daemon/src/ledger/mod.rs` `load`,
   `engine/src/assembly/mod.rs:219-221` `Ledger::restore_exact`). A root
   with no earlier registration has no rows on either side.
3. **Change detection.** Same result on both. Both store a numbered revision
   with trigger `start` and `x.test.mjs` old→new hash. In R6,
   `revision/mod.rs:247-259` counts a hash difference against a restored
   row as a change. A path with no cached row (`initial_seed`) counts as
   seed only. That explains 356's loss: never registered, so no rows, so no
   change. The 4-in-5 watch-only loss is consistent with the same fold.
4. **Scheduling and delivery.** This is where they differ.
   - 0.1.812 `baseline()` (`bootstrap.ts:269-299`) sets
     `holds = lookupOnly && !resumesRest`. The start revision's paths go
     into `reach`, but a miss is queued only if
     `!lookupOnly || handed.pending || reached || heldFails`. Here `reached`
     covers only a resumed rest's reach or a dormant remote's `live` edits.
     So nothing is queued.
   - R6 `writer.rs:343-346` `accept_pass` adds every numbered revision's
     changes to `self.changed`. The first `publish` (`plan.rs:208-285`,
     `baseline` true) skips a lookup-only miss only when it is not
     `edited`, meaning none of its inputs is in `changed`. The stopped-time
     edit is in `changed`, so it is queued `Origin::Edit` and delivered as a
     new failure.

**What supplies `changed` in R6.** Only accepted numbered revisions. The
engine does not distinguish a revision found against restored rows at start
(an edit made while no daemon ran) from a watched one (a live edit). Both
are "changed". 0.1.812 keeps them apart: `scan` returns the start revision
and any unrefined stored revisions as `unseen`, and `lookup-only` holds them.
Watched revisions after the start are ordinary edits, and they run on both.
A predecessor's owed work is a third, separate path in 0.1.812: rows left
`queued` or `running` are queued again at any policy (`handover`, 011-33).
In the ordinary-stop runs no work was owed, so that path played no part. I
did not trace R6's equivalent of that handover. The engine's `reschedule`
set (`drive.rs:308-311`) is a policy-reload path inside one process, not a
restart path.

## Rust tests that require the divergence

- `squeal-engine/tests/assembly/ignored_seed.rs`
  `ignored_lock_changed_while_stopped_dispatches_once`. Under default
  `lookup-only`, it changes an ignored lock between snapshot and restart,
  then asserts `Phase::Queued` and an accepted run (`assert_edit`).
- The same file's `stopped_lock_recreation_matches_live`, restored half:
  a recreated lock while stopped must queue and run (`assert_edit(&mut
  restored, 2)`).

Both are `#[ignore = "requires SQUEAL_NODE"]`. Both came from the wave 5
repair brief B3 (`tasks/wave-5-repair.md:53`: "changes while stopped ... are
not lost") and review `wave-5-r2.md` B3. Neither cites 011 C4's `lookup-only`
rule or a D15 difference. Under 0.1.812 both would stay stale (an
environment re-key while no daemon ran). The red 356 test
`an_ordinary_stop_with_no_results_lifts_on_the_first_edit_and_tells_it_once`
(`9afcfb8263`) expects a run even with no ledger, beyond both implementations. 352's finding 6
("the failure arrives once, as the policy says") overstates the policy too.

## Recommendation for Squeal

This is a policy question for the parent and the human, not a defect with
one obvious repair:

- **(a) Parity.** Hold `start`-revision changes under `lookup-only` unless
  a rest resumes, as `bootstrap.ts` does. This changes the two engine tests
  and the 356 control to expect "detected, not run, status names retry".
  Owner: `squeal-engine/src/assembly/plan.rs` `publish`, plus a flag that
  marks start-pass changes apart from watched ones in `writer.rs`.
- **(b) Keep R6's behaviour.** Amend 011 C4 so that changes found against
  the last registration's ledger run as edits, like the rest exception, and
  record it as a D15 difference. 356's cold case then still needs its own
  repair (no ledger, so no change), and the ordinary-stop control stays a
  pre-bind loss, not a stop loss.

Smallest discriminating tests (no product switch, both against the shipping
CLI): healthy SessionStart, ordinary stop, PreToolUse, failing write,
PostToolBatch only. Run it with zero results and with a prior pass. The
outcome is "run, told once" or "not run, told 0, status retry line". Add
the same sequence with `baseline.onStart: "lookup-then-run-missing"`: both
implementations should run it there. That separates C4 from C9. Keep
`stop --until-start` as the control.

Do not use the 356 ordinary-stop case as evidence for the late-Ready repair.
Its loss needs both no ledger and R6's scheduling, and stable loses the same
edit even when healthy.

## Open questions

- R6's handover of a predecessor's `queued` or `running` rows was not traced.
- Under R6 with prior rows, a write between engine start and the first watch
  drain should also count as a change, but this was not run. Under 0.1.812,
  an edit during its bootstrap lands in the `start` revision; that is
  inferred, not run.
- R6's UserPromptSubmit after a stop (ordinary or held) said "A daemon is
  starting". 0.1.812 said "The daemon is stopped by request". This may be a
  C9 wording or state difference. It was not investigated.
- Node 24 ran instead of the pinned 26. Codex and other harnesses were not
  run. Two runs per stop case.

## Sources

- `docs/specifications/011-core/spec.md` C4 (explicit checkpoints paragraph,
  amended 011-30), C9 (stopped mark; rest, row 011-84),
  `tasks/011-30/design.md` Q3 and section 3
- `reference/commands.json:651` at `33725b546b` and 0.1.812
- 0.1.812: `src/core/scheduler/bootstrap.ts` (`scan`, `baseline`),
  `src/core/presence/facts.ts` `resumesRest`, `src/core/daemon/lifecycle.ts`
  `markRest`
- R6 `33725b546b`: `squeal-engine/src/assembly/{plan,writer,mod}.rs`,
  `squeal-engine/src/revision/mod.rs`,
  `squeal-daemon/src/ledger/{mod.rs,NOTES.md}`,
  `squeal-engine/tests/assembly/ignored_seed.rs`
- `research/beta-5-r6-start.md`, `beta-5-r6-start-repair.md` at
  `3d7b163088`, `first_edit.rs` at `9afcfb8263`
- `tasks/wave-5-repair.md` B3, `reviews/wave-5-r2.md` B3
- Spec 032 D15, D16
