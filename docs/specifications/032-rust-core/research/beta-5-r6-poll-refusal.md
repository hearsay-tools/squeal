# 032-408. Poll refusal before any effect

Researcher, source only. Base `77c3342ab2`. 398 worker commits `17db07d2ea`
(fix) and final head `bb3bf9c8e7` (tests, `invocation/native/NOTES.md` races
1 to 3), read with `git show`. No build, test, Boat or live access. Paths are
under `rust/crates/squeal-daemon/src/` unless they name another crate. The
three observed races are leads; every attribution below says whether source
proves it or only fits it.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Where can a sent Poll get Busy, Conflict or lose its checkout, and before or after an effect? | 15 sites (table A). Busy and Conflict each occur both before and after Trim, Seen or an offer. The code alone never proves no effect. | read in source code |
| 2 | Does `squeal stop` hold the lifecycle fence? | Not found. Unregister and Shutdown take the registry lock only. Race 1's Busy fits the registry `Retiring` flip after `authority()`. | read in source code; attribution inferred |
| 3 | Race 2, new prompt, Conflict every run | A prompt clears the old receipt turn's waits. The `Moved` branch's Cancel then always gets Conflict, and `cancel()?` makes it terminal. Deterministic. | read in source code |
| 4 | Race 3, Unavailable or Busy about 1.4 s after start | Best fit: the probe's Pending-mode recheck sees the engine inspection change during startup. That is before `win`, so no durable effect. The owner's Checkout drop then cancels `id_n`. | read in source code; attribution inferred |
| 5 | Minimal owner proof of no effect and safe release | The exact Cancel echo, extended by a per-consumer "released without effect" set, plus two small owner fixes. No wire change. | inferred design, grounded in source |
| 6 | Stop that ends the clone process | No owner-side in-memory proof survives the exit. It stays terminal unless the human allows durable evidence. | inferred |

## Findings

### A. Refusal map for a sent `Poll(id_n)` on an engine route

The order follows `service/hooks.rs:226-280` and the idle driver. "Effect"
means a durable Trim or Seen, or an offer held in the book. Column `id_n`
gives the token's state after the refusal.

| # | Site | Code | Effect before? | `id_n` after |
|---|---|---|---|---|
| 1 | Desk lane full, `socket/desk.rs:166-172` | Busy | none | parked |
| 2 | `registry.active`, slot Starting, Retiring or Draining, `service/registry.rs:146` | Busy | none | dead (book retired) |
| 3 | Registry stopping or deadline | Unavailable | none | dead or parked |
| 4 | Lifecycle try-lock in `live_requester`, `lifecycle/mod.rs:105-107` | Busy | none | parked |
| 5 | `requester`: generation or harness moved, `service/hooks.rs:198-207` | Conflict | none | old slot |
| 6 | `bind`: resolve Stale, then enroll Busy because the old generation's slot exists, `receipts/mod.rs:100-111` | Busy | none | old slot |
| 7 | `book.poll` while the slot is writing; drive turns Busy into `defer_parked_slow`, which refuses Idle, `drive.rs:57-63`, `receipts/waits.rs:117-131` | Busy | none | parked |
| 8 | `book.poll` with an unknown id (advanced, revoked, rotated or expired) | Conflict | none | gone |
| 9 | After the checkout, before `win`: `Step::resume` recheck, `check_policy`, `has_scope`, `bind_owner`, `busy()`/inspect, probe and its trim recheck (`drive/idle.rs:228-246`, `hook_read/guard.rs:156-166`) | Busy (WouldBlock), Unavailable, Conflict | none | gone: Checkout `Drop` cancels it (`drive/step.rs:22-33`) |
| 10 | `defer` while the slot is writing, `waits.rs:140-142` | Busy | none | removed |
| 11 | `claim` while writing, or a report already reserved, `waits.rs:153-163`, `reports.rs:172-183` | Busy | none | removed |
| 12 | Trim path: `win`, Trim commits, then `defer` recheck or park fails, `drive/idle.rs:247-268`, `step.rs:232-258` | Busy (registry flip or writing slot), Conflict | **Trim** | consumed by `win` |
| 13 | Timeout: `finish`, Seen commits, then `applied` recheck fails, `drive/idle.rs:271-289` | Busy, Conflict | **Seen** | consumed |
| 14 | Wake: claim, then offer held, then `event_encoded`'s final recheck fails, `service/hooks.rs:278`, `drive/idle/wake.rs:3-32` | Busy, Conflict | **offer** (5 s at most) | consumed |
| 15 | Pending path: `defer` rotates to `id_n+1`, then the final recheck fails | Busy, Conflict | none, or Trim from 12 | `id_n` gone, `id_n+1` orphan parked to the original deadline |

For a native Admit, `compare_native_prior` takes the try-lock a second time
and compares the stamp before `drive` (`service/hooks/native.rs:170-199`).
That gives a pre-effect Busy or Conflict. `admit_native`'s recheck and
`check_quiescent`, and `encode_engine`'s `check_quiescent`, give a Busy
after the driver when an alongside writer holds the slot
(`native.rs:146-158,242-245`). Admission carries no token, so a client can
never prove no effect after a refused admission.

Every durable effect on the Poll path is preceded, under the slot lock, by
one of three token operations: `win` (cancel), `claim` (remove) or `defer`
(rotate). Prompt and ResetPrompt instead replace the slot pin and clear all
waits (`settlement/turn.rs:286,402-408`, `receipts/submission.rs:110-121`).
`immediate` enforces this only by convention ("Win a checked-out poll before
mutating", `drive/effects.rs:112`). Tag: read in source code.

### B. Counterexamples to `17db07d2ea`/`bb3bf9c8e7`

- **CE1 (race 2).** The `Moved` branch is unreachable as a success after a
  real prompt. A prompt commits `Effect::Advanced`, so `finish(true)` clears
  `slot.waits` and swaps the pin `Arc`. `Cancel(id_n)` resolves the
  requester to the fresh slot, because `resolve` compares by value. There,
  `wait_index` fails Stale, which maps to Conflict
  (`receipts/waits.rs:170-189`, `service/hooks.rs:61-66`). `wait_step` runs
  `this.cancel()?` (`invocation/native/wait.rs:98` at `bb3bf9c8e7`), so the
  waiter ends terminal with the `step` tag. That matches "fails every run"
  better than a sent Poll does. Tag: read in source code. Whether w2 then
  takes the lock and why the test fails exactly is not determined, because
  no run was read.
- **CE2 (race 1).** `squeal stop` sends only Stats, Unregister or Shutdown
  (`squeal-cli/src/lifecycle/native.rs:427-620`, `lifecycle/stop.rs:52-62`).
  None of them calls `lifecycle.exclusive`. Unregister flips the slot to
  `Retiring` and retires the book under the registry lock
  (`service/registry.rs:341-353`). So Stats and the Busy at site 2 cannot
  disagree at one instant. A Poll that passes `authority()` and arrives
  after the flip gets site 2 (no effect). A Poll still in projection at the
  flip gets sites 12 to 15 (possible effect). 5 of 33 needs a window of
  tens of milliseconds, which fits site 9's engine inspection better than
  the socket hop. The lifecycle-fence wording in the race notes is not
  supported by source. A concurrent lifecycle operation (expiry sweep, a
  hook open or leave) is the only other route to site 4. Not determined.
- **CE3 (race 3).** In 390 D the owed file was rekeyed K to K2, so
  `has_scope` holds and the probe proposes a trim. That runs `read.recheck()`
  in `Mode::Pending`. `compare` refuses `InvalidData` when
  `after.fresh`, the registration or `loaded()` changed
  (`hook_read/guard.rs:156-166`). The service maps that to Unavailable.
  `WouldBlock` from a full engine channel (`registration/handle.rs:291`)
  maps to Busy (`service/mod.rs:306-312`). A starting engine changes
  `loaded()`, so 3 of 4 Unavailable fits. All of these are site 9: before
  `win`, no durable effect, and the token is cancelled by the owner. A
  refusal after `win` (sites 12, 13) is possible but not indicated.
  Tag: inferred from source.
- **CE4.** In `wait_step`, `authority()` errors such as a Busy Stats lane
  (desk lane 3 has 4 slots) are terminal even though nothing was sent. The
  cancel's result is dropped. Tag: read in source code.
- **CE5.** At site 15 the client sees a refusal while `id_n+1` stays
  parked. Every re-admission on that receipt turn then gets Busy at `park`
  ("one wait per kind", `waits.rs:86-88`) until the original deadline.
  Tag: read in source code.

### C. Design: owner-side positive proof

Rule for the client: after any refusal or loss of a sent `Poll(id_n)`, send
exactly one `Cancel(id_n)` on the same route, as `send_poll` already does,
and read its answer. An exact `Cancelled(id_n)` echo on the same route means
two things. No effect of that Poll has committed, and none can commit. The
checkout is released, so the waiter may reselect with its lock, generation,
`news_by` and deadline unchanged. Any other answer is terminal. The Poll is
never resent, and nothing waits on a lock.

Soundness today: `id_n` is still in `waits` only if no `win`, `claim` or
`defer` consumed it. Removing it makes every later `win`, `claim` or
`defer` of the in-flight Poll fail Stale ("cancellation that won during
projection", `waits.rs:151-152`, `step.rs:184-195`). So the echo already
proves no effect for sites 1, 4 and 7. The owner needs three additions to
cover the races:

1. **Released-without-effect set (closes CE1 and race 3).** The Authority
   keeps a bounded set of `(consumer Hook<Generation>, WaitId, deadline)`,
   pruned at each original deadline. An id joins the set when it leaves
   `waits` without `win`, `claim` or `defer` consuming it:
   - by a prompt advance (`submission.rs:113-117`, `receipts/mod.rs:167-177`);
   - by revoke or `revoke_matching` of the same generation;
   - by the Checkout `Drop` when `!won` (`step.rs:29-33`);
   - by `defer`'s writing removal (`waits.rs:140-142`);
   - by a refused `claim` (`waits.rs:157-160`).

   Cancel echoes an id found in `waits` or in this set, and removes it. Poll
   on such an id stays Conflict. Scoping by generation keeps a new session
   generation terminal, as W3 requires. Optional: when `win` was followed by
   an effect that definitely did not commit (a Stale precheck or a
   rollback, never `Ambiguous`), the owner may add the id too.
2. **Idle in-band defer (site 7).** Generalize `defer_parked_slow` to Idle:
   rotate a still-parked token whose state is `Some`, keep the deadline, and
   answer Pending. "A parked token authorizes no read or effect"
   (`native.rs:149-151`). This spares a re-admission that the same writing
   slot would refuse.
3. **Successor guard (CE5).** When a refusal follows a successful `defer`
   before the reply is encoded (`hooks.rs:278`, `native.rs:153,243-244`),
   cancel `id_n+1`. If the step never won, also add `id_n` to the set.

Exact seams: `receipts/waits.rs`, `receipts/mod.rs` (advance and revoke),
`receipts/submission.rs` (`finish`), `service/hooks/drive/step.rs`
(Checkout and the successor), `drive.rs:57`, and `service/hooks.rs` plus
`native.rs` for the guard. On the client, change `wait_step` and `send_poll`
to read the cancel's result. The Rust-private socket shapes do not change
(`Cancelled(id)` already exists). No D3 surface, store schema or marker.

**Old clients and JS.** Pre-398 clients ignore the cancel result, so they
are unchanged. A TS (0.1.812) owner never echoes a released id, so the new
client stays terminal there, as today. Pi and OpenCode history waits answer
inside one call and no token crosses the wire (`drive/idle/js.rs`). They
need no proof, but a host must not read a refusal as quiet: Trim and an
offer can precede it.

**Reservation lifetime.** An offer lost at site 14 keeps the report
reserved for at most 5 s (`effects.rs:124-126`). It is never an echo case.
The news stays owed and a later boundary offers it.

**Ambiguous transport loss.** EOF after the send still allows the single
Cancel. If the Cancel arrives before the Poll is processed, it wins, and the
Poll later fails Stale. That is sound.

**Original deadlines.** Entries expire at the original wait deadline, and
reselection keeps `by()` and `news_by`. Nothing extends a deadline.

**Limits.** A stop that retires the book, or ends the clone process, leaves
no owner to echo. A Cancel then gets Busy, NotRegistered, Unavailable or EOF,
and the waiter stays terminal. Keeping retired books' sets in the Service
helps only while the process lives; the last-root stop exits it
(`registry.rs:375-379`). Admission refusals have no token and stay terminal.

### D. Discriminating tests

1. Race 2: log whether the Conflict came from the `Moved` Cancel or from a
   Poll. Expect the Cancel on every run (CE1). With the set, expect an echo
   and w1 as the remaining waiter.
2. A test probe at each site in table A, using the existing `#[cfg(test)]`
   probe style (`PIN_ENTER`). For each site, assert durable `turn.idle` and
   `last_seen` before and after, and the Cancel's answer. Expect an echo
   exactly at sites 1, 4, 7, 9, 10 and 11 plus the advance and revoke cases,
   and never at 12 to 15.
3. Race 3: record the refusal site and whether `turn.idle` changed. Expect
   site 9 with no change.
4. Race 1: hold unregister between the registry flip and `handle.retire`.
   Expect site 2 Busy and no effect. Pair it with a Poll held in projection
   across the flip: site 12 or 15, terminal.
5. Generation change between Pending and Cancel: no echo, terminal.
6. EOF injected after the Poll is sent, with the Cancel winning during
   projection: an echo, and the delayed Poll commits nothing.

## Recommendation

Adopt the exact Cancel echo as the only no-effect proof, made complete by
the released-without-effect set, the Idle in-band defer and the successor
guard. This fixes races 2 and 3 without retries, lock waits or wire changes.
Treat a stop that retires the book or ends the process as terminal. Bring
that case to the human (open question 1).

## Open questions

1. Since a stop can end the clone process, should a waiter keep going after
   a refused Poll there? The only proof left is durable and client-read:
   compare `turn.idle` and `last_seen` after a proven drain. Repeated ends
   that rewrite the same `turn.idle` make that an "unchanged state" proof,
   not "no effect".
2. Does a committed, guarded Trim alone forbid reselection? Seen and offers
   clearly do. If a Trim does not, sites 12 and 15 could reselect too.
3. Race 1's site (2, 4 or 12 to 15) is not determined without test 4.

## Sources

Read at `77c3342ab2` unless stated: `service/hooks.rs`,
`service/hooks/{drive.rs,native.rs,fence.rs,call.rs,expiry.rs,js.rs}`,
`service/hooks/drive/{step.rs,idle.rs,effects.rs,idle/wake.rs,idle/js.rs,idle/history.rs}`,
`receipts/{mod.rs,waits.rs,submission.rs,reports.rs}`,
`settlement/{mod.rs,turn.rs,bundle.rs}`, `lifecycle/{mod.rs,open.rs}`,
`service/{mod.rs,registry.rs}`, `socket/{desk.rs,intake.rs,mod.rs}`,
`hook_read/guard.rs`, `registration/handle.rs`, `consumers/epoch.rs`, and
`squeal-cli/src/lifecycle/{native.rs,stop.rs}`. Also read:
`git show 17db07d2ea`; `git show bb3bf9c8e7:` for
`invocation/native/{wait.rs,controls.rs,NOTES.md}`,
`squeal-cli/src/hook/wait.rs` and `squeal-cli/tests/daemon/restart/waiter.rs`.
Docs: `tasks/beta-5-r6.md` (398, 404, 405), `reviews/beta-5-r6-handover-early.md`
W1 to W3, `spec.md` D3 and D15, `../011-core/spec.md` C9.
