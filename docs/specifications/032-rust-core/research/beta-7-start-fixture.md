# 032-521: a peer can invalidate Start without changing the target

**Hold R9. Keep the guard.** A real peer publication between projection and
recheck cost Start its header and primer. The first batch recovered both,
not the chance to inform the agent before its first edit. This demonstrates
one mechanism, not the cause of either historical miss.

[Decision 72487](../tasks/beta-7.md#521-startup-during-a-peer-publication),
2026-12-22. R9 = `590d00a501afe8b07e31dfb26066639193de36ab`. Source paths
below are at R9 under `rust/crates/squeal-daemon/src/` unless noted.

## Same operation, two timings (verified by experiment, R9)

| Question | Before Start read | During Start read |
|---|---|---|
| When did the peer commit? | After checked Open, before paired Admit. | After the projection released its Main snapshot, before `Guard::recheck`. |
| Did Start get a real published cut? | Yes, `Some`, fresh, ready, not quiet. | Yes, same conditions. |
| Did the saved seed match? | Witnessed but **not confirmed**. | Witnessed and confirmed inside the projection only. |
| First failure? | None. Inner guard and final snapshot passed. | Inner durable inventory comparison failed. `Unavailable` before final snapshot or offer. |
| Start outcome? | Offered primer and “Recorded at revision 0; workspace not confirmed.” Accepted vote cleared debt. | No report, no vote. Original generation still owed registration with primer. |
| Next two PostToolBatch calls? | Both silent. | First offered primer and 1/1 current at revision 0. Debt still present before vote, gone after accepted vote ACK. Second silent. |

`focused.log:3–54,55–118`. Each arm used a fresh scratch store and the same
one-file configuration and contents. At entry both targets were fresh,
ready and nonquiet at revision 0. Each had one settled, keyed, current file
from a local run and two current pass states. Both went from no prior
consumer to an open registration with primer owed.
The target file stayed unchanged. Separate roots, **not identical keys**:
target/peer prefixes `9a4437ea/e37f389c` and `c06f3f4f/1d5f3153`. The reason
for cross-arm key differences was not measured. Within each arm the target
key, revision, current pass count and growth stamp (1) held across commit.

In both, the peer replaced `test_files.updated_by` and changed `updated_at`.
Raw `closure_paths` stayed `["__init__.py","conftest.py","test_sample.py"]`.
The control excluded the different-key peer's walk from the first scan.
The other arm initially trusted the target's walk. The peer committed with
1,745,118 µs left. Engine confirmation passed. The rescan excluded the walk;
durable mark prefix `eef091df2aa883b8` became `ec5e66ebe89c2de1`.
Time left: 1,714,085 µs at `durable evidence changed`, 1,714,012 µs at
`Unavailable`.
Batch one still saw the excluded walk but confirmed its new seed. Batch two
saw the target as publisher again. One context and one positive settlement
per arm across these three events, not a guarantee of host receipt.

## Why the timing matters (read in source code, R9)

- **Two different comparisons.** `journal/batch.rs:98–140` replaces inventory.
  Publishing the same paths can update the shared row without adding to the
  observed set (`inventory/mod.rs:169–206`, `inventory/shared.rs:150–185`).
  `hook_read/owner/durable.rs:55–90` hashes raw paths for a keyed own or
  same-key walk, empty text otherwise. Neither time nor publisher ID alone
  enters that hash. Same key and bytes need not invalidate it. Separately,
  the saved seed witness binds raw paths, publisher ID and publisher key
  (`context/confirmation.rs:27–109`). A publisher change can prevent seed
  confirmation even if the durable comparison passes. The control safely
  rendered recorded text, **not** an equivalent live claim.
- **First failed check.** Reaching the inventory rescan implies test-news
  revalidation passed and the unchanged-epoch shortcut did not apply.
  The different mark fails equality, not a timeout. The inner I/O error
  propagates through `cut.project` as `Unavailable`. A later false Main
  snapshot would be `Conflict` (`test_news/mod.rs:86–108`,
  `hook_read/owner/mod.rs:217–225,256–290`, `service/mod.rs:307–313`,
  `service/hooks/drive/boundary.rs:65–157`).
- **Repeat is not replay.** Same engine registration and consumer key
  `(target worktree, s, main)` within an arm. The control kept Open's consumer
  generation G0. After refusal, batch one found an existing consumer but both
  the reply generation and the stored generation differed from G0.
  These are equality observations, not captured IDs. The batch carries no
  explicit Prepare generation. With pins and unpaid debt,
  `Open::Repeat` checks G0 and debt, revokes and drains, replaces the pin
  with a fresh G1 for that key, retains the primer obligation and saves a
  new seed. It binds a new receipt slot, not a second session, absent-key
  Open or reuse of G0. This does not advance the workspace revision.
  See `service/hooks/drive/boundary/ordinary.rs:51–91`, `lifecycle/open.rs:88–130,277–312`,
  `consumers/lifecycle.rs:98–108,159–208`, `service/hooks.rs:146–171`,
  `delivery/registration.rs:20–38,186–194`, `settlement/bundle.rs:259–284`.

## Historical limits and open questions

**Read in official docs, `f500b0bd1cdd`.** [012 CC2](../../012-claude-code-adapter/spec.md#cc2-hook-events)
requires header and primer at ordinary startup with a store. Neither
[011 C9](../../011-core/spec.md#c9-daemon-lifecycle) nor [032 D15–16](../spec.md)
turns validation startup, a later batch or a broad-edit exception into delivery.

**Saved results (verified by experiment) via [520](beta-7-start-header.md), [435](beta-7-stress-recovery.md)
(R9) and [517](beta-7-delivery-counts.md) (diagnostic `1efeab216047`).**
Both wt5 traces missed the Start header and showed it at the first batch.
The baselines had 500 current files per root. Each of wt1–5 inherited 500,
executed none and showed 0/500 at registration, unlike wt0's 500.

**Inferred, 435 and 517.** 517's one successful Start Open, no Start offer,
two receipt enrollments, one Repeat, no absent in-turn Open and one payment
fit the fixture sequence. Book totals do not identify generations or a Start
error. Neither archive proves the cut,
publication order or mark. 435 lacks those counters. Hook overlap alone
cannot establish this cause or explain later push losses.

**Inherited counts, read in source code, R9 only.** A matching peer result
can be current while retaining its original producer
(`rust/crates/squeal-engine/src/assembly/complete.rs:25–75`,
`results/dormant.rs:15–113`). At Open, a history read
leaves a current claim unproved until a complete matching **local** run
witnesses it. One missing proof prevents a registration digest and thus a
witnessed seed (`test_news/rows.rs:263–269`, `test_news/proof.rs:129–142`,
`test_news/mod.rs:152–166`, `context/seed.rs:98–115`). Even a fresh cut cannot
promote that seed. The historical header demotes current to stale for display
(`context/confirmation.rs:90–109`, `context/mod.rs:210–225`, `context/proof.rs:125–145`,
`delivery/registration.rs:110–132`). This accounts for zero if those rows
persisted, without losing results. It differs from the control's witnessed
but unconfirmed seed. Neither inherited data nor the historical presentation
branch was measured here.

**Could another bounded observation work? Inferred, R9; not tested.** The
control suggests a stable new publication read could admit conservative
text before any offer. R9 returns on this error. Time left is not permission
to retry. A fresh observation would need the same live owner, pin, turn,
debt, original seed and reservation within the original deadline. Discard
the entire failed projection. A new `published` cut would have to pass
presence, policy, engine, test-news, durable, saved-line and final authority
checks.
No forced refresh (it can rotate the ledger stamp), history downgrade,
reseed at Start or replay of an uncertain offer. Drift or expiry can still
refuse. See `hook_read/owner/NOTES.md:108–144`, `delivery/registration.rs:212–251`
and `service/hooks/drive/effects.rs:125–151,209–244`.

## Reproduction (verified by experiment, R9)

One disposable Linux x86_64 Boat. Rust 1.100.1, Python 3.12.3. Apply the
retained test patch to the extracted archive only, with the isolated
HOME/XDG/temp, Cargo and PATH settings in `manifest.txt`.

```sh
export GIT_NO_REPLACE_OBJECTS=1
r=590d00a501afe8b07e31dfb26066639193de36ab
git archive "$r" -- rust package.json test/contracts/store src/runners/pytest/runtime src/core/lint/provider/oxlint/preload.ts > R9.tar
boat new --no-env --ttl 3600 --no-snapshots --no-monitoring --name r9-521
# Boat only, extracted root, then rust/
patch -F0 -p1 < /tmp/p521/overlay/fixture.patch
cd rust
cargo test --locked -q -p squeal-daemon --features dev-harness --lib -- service::faults::hooks_test::driver::boundary::startup521::publication_order --exact --nocapture --test-threads=1
```

`1 passed; 0 failed; 0 ignored; 0 measured; 587 filtered out` (2.10 s). Pass means the observation
completed, **not** that Start passed. Under `rust/crates/`,
`squeal-daemon/tests/service/faults.rs` supplied the service and writers.
`squeal-engine/tests/assembly/python.rs` used its offline synthetic pytest
driver with the embedded reporter. A linked peer had a different passing
body. A `cfg(test)` callback drove the peer's pending `Write::Inventory`
through `Journal::poll` to commit. No injected error, SQL patch, guard or budget change.
Native preflight, checked Open, paired Admit, two unedited batches and
positive votes only on reports. Each event shared one 1,800 ms absolute
budget across its calls (`rust/crates/squeal-cli/src/hook/mod.rs:99–117`). No transport,
CLI output, real host, edited batch, stress replay or frequency estimate.

External evidence: `beta7/521/{fixture.patch,manifest.txt,focused.log}`.
Patch SHA-256 `908262a4c43901b093ae7c29e7ec66c69c9930f14b15f2845a6c106a992aca9b`.
A clean archive plus patch matched all 2,616 regular Boat source files
outside `rust/target`. Remote temp empty, no Squeal or pytest processes
seen at teardown. Boat deletion completed, info 404. Local scratch removed.
