PASS 4728e19baef8d994858acdccdfdb47ac4af58a61

Independent review of 032-518, commit `9568d6bf336ace05980a2a9dabb002be8da9e3d8`, on beta.12 plus the beta.13 version stamp. Zero proven blockers. No finding requires keeping this fix off main. This verdict covers this fix on this base, not the separately reviewed changes below it or the remaining release checks.

## Verification

2026-12-23. `export GIT_NO_REPLACE_OBJECTS=1` for Git inspection and the sandbox commands. `git rev-parse HEAD` returned the pinned SHA; `git status --short` was empty before this report. The complete patch and its source-only patch have the same stable patch IDs as `42e5f1a2ec` on the older candidate. The source-only ID is `6e2cac73523fb069a5b15bbf37783b70ee6d01ff`.

One disposable Linux boat sandbox, using an archive of the exact candidate. Cargo/Rust 1.100.1, Node 24.22.1. Before building:

```sh
cargo clean -p squeal-daemon -p squeal-wire -p squeal-cli
cargo test --locked -p squeal-daemon --features dev-harness --lib --test hooks_and_settlement -- driver::control:: idle::admission:: receipts:: settlement:: service::recovery test_news::accepted_silent_pass --test-threads=1
cargo fmt -p squeal-daemon -- --check
cargo clippy --locked -p squeal-daemon --all-targets --all-features -- -D warnings
```

Test output:

```text
test result: ok. 57 passed; 0 failed; 5 ignored; 0 measured; 547 filtered out
test result: ok. 55 passed; 0 failed; 0 ignored; 0 measured; 238 filtered out
```

All 13 added recovery tests ran through the `driver::control::` filter. The five ignored tests explicitly require paired Node executables: three registration settlement tests and the two slow pin-entry ordering tests. No claim about those tests or Node 22/26 runtime coverage here. Formatting passed (exit 0, no output). Strict Clippy passed (exit 0): `Finished dev profile [unoptimized + debuginfo] target(s) in 42.65s`.

Squeal `checks` listed no Rust test coverage. Its affected `status --wait 60000` for the two recovery source files and the regression file exited 3: revision 0, remote dormant, tests not listed, no verdict. This is unverified evidence, not a pass. The explicit boat tests above supply the relevant verification. The user's focused Rust scope replaces the generic reviewer skill's pnpm install/lint/typecheck/build steps; none was run.

`gh run list --commit 4728e19baef8d994858acdccdfdb47ac4af58a61 --json databaseId,name,status,conclusion --limit 15`: CI `51223032513`, Rust `51223032533`, Rust parity `51223032525` and Rust release bundles `51223032527` were still in progress at the final observation. Private material `51223032584` passed. No full-suite or package pass is claimed. These release checks remain the coordinator's gate under 6d.

No benchmark, full suite, installed Squeal, live checkout, artificial load, push or product edit. Decision 71425 defers the paired `@hooks` group with 435; beta process 6d replaces the stable performance gate. This review supplies no new performance evidence. The sandbox was deleted; its absence from `boat list --json` was verified.

## 1. Does the older patch hold on this base?

Yes, within its approved scope. No changed interface or transaction assumption invalidates it. The joins are listed below. Paths are relative to `rust/crates/`; shortened paths continue under the preceding crate's `src/`. Line numbers name the candidate.

| Change and shared boundary | Places where it meets 518 | Assessment |
| --- | --- | --- |
| Live entry and native preflight/admission | `squeal-daemon/src/service/hooks.rs:259`, `service/hooks/native.rs:40`, `service/hooks/recovery.rs:49`; `service/hooks/prelude.rs:53` | Both native EnginePreflight and direct stamped Admit reach recovery before quiescence. Admit retains its original prior through the drain and compares it again. The later driver still fences the same engine and receipt. |
| 525, joining discovery since R9 | `squeal-daemon/src/service/hooks/drive/boundary/ordinary.rs:127`, `drive/before/peek.rs:34`; `hook_read/owner/mod.rs:116`; `registration/drive.rs:297`, `registration/drive/refresh.rs:28` | The recovered request obtains a new Fresh cut. Joining a listing or comparing during a flight retains the ordinary deadline, publication and withdrawal checks. Recovery supplies no cached cut. |
| 530, recursive directory proof, partial trees and rerun limit | `squeal-engine/src/outcomes/selection.rs:29`, `outcomes/report.rs:318`, `keying/reads/build.rs:108`, `keying/reads.rs:150`; `assembly/complete.rs` | These decide acceptance, keys and refusal before news projection. A directory not proven whole still cannot supply a matching saved result. Recovery neither changes keys nor changes acceptance or the rerun limit. |
| 526, scratch inputs and refusal reasons | `squeal-engine/src/assembly/learn.rs:95`, `outcomes/selection.rs:71`, `outcomes/report.rs:194`, `outcomes/report.rs:330` | Only proven removed scratch is omitted from inputs. A refused run stays without a result. Opening the receipt cannot turn it into a pass. |
| Shared durable inventory, result publication and news | `squeal-daemon/src/inventory/mod.rs:54`; `test_news/cache.rs:95`; `hook_read/owner/projection.rs:49`, `hook_read/owner/durable.rs:80`, `hook_read/guard.rs:68`; `settlement/mod.rs:152` | Publications can move while the drain runs. The new hook reads afterward; normal news, key, revision, inventory and consumer guards still run before silent settlement. The three barriers order earlier writes; they do not prove a result current or acknowledge it. |
| 011-500, checkpoint continuity across revisions and restart | `squeal-daemon/src/registration/drive/checkpoint.rs:123`, `checkpoint/slot.rs:18`, `checkpoint/owed.rs:44`, `checkpoint/owed.rs:128`; `squeal-cli/src/run/live/checkpoint.rs:45`, `run/selection.rs` | Checkpoints share the Main FIFO, but use their own identity, selection digest and completion records. Later confirmed revisions do not rotate a consumer, pay its news or authorize receipt restoration. Recovery never reads a checkpoint verdict. |
| 003-52, healthy runners beside a failed runner | `squeal-daemon/src/registration/drive.rs:108`, `drive/failed.rs:30`, `drive/failed.rs:54`, `inventory/withheld.rs:75`; `squeal-engine/src/assembly/confirm.rs:10` | Failure publication withdraws affected keys and reclassifies those files before readers. Fresh can use the healthy subset; all-failed Fresh refuses. Recovery restores neither an old key nor a pass from the failed runner. |
| 003-52, checkpoint and CLI/output consequences | `squeal-daemon/src/registration/drive/checkpoint.rs:177`, `registration/drive/checkpoint/owed.rs`, `service/mod.rs:265`, `service/output.rs:23`; `squeal-states/src/header.rs:107`; `squeal-hooks/src/header/mod.rs:124`; `squeal-cli/src/run/live/checkpoint.rs:79`, `status_wait/named.rs:123`, `warmup/mod.rs:181` | Failed-runner status and nonzero/incomplete command results remain independent of receipt recovery. No CLI path calls recovery, and a barrier cannot complete a checkpoint or clear failed-runner evidence. |

The named rows change no receipt identity, writer-fence signature or consumer turn contract used here. The 518 diff adds no schema, stored encoding, key, runner-host wire, CLI flag or setting change (032 D3/D5). Its new recovery state is process-local. No new D15 parity exception is claimed.

## 2. Failure loss, duplication and stale payment

The decisive distinction is the origin of the lost write, not whether the next hook happens to be silent. `Lease::ordinary` is used only in the two ordinary no-vote branches (`drive/before/peek.rs:85`, `drive/boundary/ordinary.rs:182`). Delivery requires a vote for text or suppressed registration debt (`delivery/mod.rs:277`); silence cannot clear registration debt (`settlement/bundle.rs`, `Bundle::validate`). Settlement marks only Main ambiguity with `ordinary_live && !advance` (`settlement/mod.rs:160`). `lost_silent(self)` consumes the submitter (`receipts/submission.rs:129`), so no Code/Lint suffix can subsequently enqueue from it.

Consequently, a committed silent write supplies its actual stored view/contact effects; an unapplied write supplies none. Recovery never replays it or guesses which happened. Only the new hook projects news from the durable consumer view. It cannot acknowledge a failure or recovery that it has not prepared. This also preserves implied initial passes and the previous paid failure across either outcome. The recorded-news regression checks paid PASS, paid FAIL, lost silence, one FAIL-to-PASS, a quiet projection, then a distinct PASS-to-FAIL. The registration test checks debt and one-time payment separately. No new duplicate, lost obligation or stale payment was found.

| Counterexample | What rules it out; evidence |
| --- | --- |
| A still-live submitter or lost displayed positive vote | `Write::Busy` is ineligible; only the terminal Main branch marks `LostSilent`. `never_steal_a_live_submitter`, `a_lost_positive_vote_cannot_be_recovered_even_when_its_guard_missed`, and the existing vote controls pass. Side ambiguity, immediate writes, Stop, history and turn-advancing silence remain excluded. |
| Two simultaneous ordinary calls | Claim changes `LostSilent`/matching `Fenced` to `Draining` under one slot lock and replaces the private Arc (`receipts/recovery.rs:60`). A second claimant sees Busy; old reservations and writers cannot use the new pointer. The competing-claim/sibling test passes. |
| Parked or checked-out Fast, Slow or Idle wait; first park racing claim | Claim atomically checks every future wait deadline, including entries whose state is checked out, plus live reports (`receipts/recovery.rs:68`). If wait wins, recovery refuses without changing its ID or clock. If claim wins, a stale park/defer/claim cannot access the new pointer. Both wait tests pass, including cancellation of the current ID and later recovery after actual expiry. |
| Turn rotation, changed holds, wrong generation or expired restoration | `requester` compares harness and requested generation (`service/hooks.rs:186`). `saved_turn` reads stamp and actual turn together, rejects idle and checks the caller's original prior (`service/hooks/recovery.rs:89`). Restore compares original registration time, epoch, holds, exact claim pointer and deadline (`receipts/recovery.rs:107`). Late-epoch, wrong-prior, nonordinary and expired-restore controls pass. |
| Lifecycle expiry loses to contact, with the same generation rebound | A new in-memory pointer still defeats the old finisher. Unguarded lifecycle removal finds the reserved slot; a guarded old revocation cannot target its successor (`receipts/mod.rs:217`). The same-generation rebind test passes. |
| Retired/removed worktree during drain | Source trace: retirement closes the receipt map (`receipts/mod.rs:254`); the retained Engine must still be the registry's exact live object (`service/hooks/fence.rs:93`). Recovery rechecks it on return, and restore/Drop require the original Arc. Neither can resurrect an engine or its removed slot. Not directly injected by the added tests. |
| Failed drain/read/settings check/re-entry | `Recovery` owns cleanup throughout. Every unsuccessful exit leaves `Fenced(original Saved)` (`receipts/recovery.rs:120`). Resolve hides it and enrollment cannot replace the occupied identity. A later eligible entry must re-prove all barriers with the same Saved state. Timeout and subsequent recovery are tested; the other error branches were source-traced. |
| Restart between ambiguous write, drain and later hook | Source trace: receipt maps and recovery claims belong to the old process and its server/engine routes. They cannot carry over. The successor restores from the existing durable consumer/view and fresh engine proof; Main's transaction either committed or did not. No displayed offer is eligible here and no recovery state is persisted. An old request cannot restore into the successor. This is not a new guarantee for uninterrupted idle wake or lost displayed output. No direct restart test in this focused run. |

The news planner compares current observed state with the paid view; this is not an event log guaranteeing every transient FAIL before a later PASS. Recovery does not widen that contract, discard a paid failure's recovery, or reset the view to the latest state. An overlapping live wait can still defer until cancellation/expiry; the explicit narrowed 518 scope does not promise wake progress during that overlap.

## 3. Can exclusion block other work?

No new daemon-wide exclusion was found. `live_requester` releases both requester and lifecycle admission before `claim.drain(end)` (`service/hooks/recovery.rs:73`). The drain holds no receipt map lock or SQL snapshot. Each of the three per-worktree FIFO barriers uses the same original deadline, followed by another deadline check (`receipts/recovery.rs:88`). A queued reply received at expiry therefore cannot reopen the pin. This path does not use lifecycle `Owner::submit` and cannot close clone-wide admission on an ambiguous barrier.

A drain that never completes leaves the affected consumer fenced and refuses the request at its deadline. Another ordinary entry can try a fresh bounded drain. The sibling test proves another consumer and another worktree can complete native preflight, and a sibling can Cancel, while recovery waits. Writes behind a genuinely stalled shared writer still cannot complete; that pre-existing writer dependency is not a lock added by recovery. No promise of sibling write progress through a hung SQLite writer is made.

## 4. Does the regression fail without the fix?

Yes. After the candidate checks, in the same disposable sandbox, reverse only the product-source diff:

```sh
git diff 9568d6bf33^ 9568d6bf33 -- rust/crates/squeal-daemon/src > recovery.patch
git apply -R --check recovery.patch
git apply -R recovery.patch
```

The diff was exported from the pinned worktree; the two apply commands ran on its sandbox archive. Retain `tests/service/recovery.rs` through the end of `ordinary_preflight_recovers_late_contact_and_guard_miss_without_replay`, leaving its assertions unchanged. Remove the helper's `.ordinary()` marker, which does not exist in the old API, so it calls the old `Lease::silent` directly. Omit the later tests that require the new recovery API. The production code is therefore the beta.12 base without 518, with beta.13's version stamp and all the newer engine/checkpoint/CLI work still present.

```sh
cargo test --locked -p squeal-daemon --features dev-harness --lib -- ordinary_preflight_recovers_late_contact_and_guard_miss_without_replay --test-threads=1
```

Actual output, exit 101:

```text
running 1 test
...ordinary_preflight_recovers_late_contact_and_guard_miss_without_replay ... FAILED
panicked at .../tests/service/recovery.rs:72:45:
called `Result::unwrap()` on an `Err` value: Busy
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 596 filtered out
```

The first iteration, a late committed silent write, fails at the next real native EnginePreflight. This is the blocked-consumer failure, not a compilation failure. With the fix, the unchanged behavioral test passed both the late commit and unapplied guard-miss iterations in the focused candidate run above. The test also checks distinct durable revision effects, one subsequent report/payment and rejection of its duplicate vote.

After the negative control, restore the source patch and full regression file. All 870 files in `rust/crates/squeal-daemon` matched the candidate's path/content manifest, digest `340d465558e4fafb732cdeec67493a8492409cf84257c10a5305e04439407c6b`. No probe or changed product file enters this report commit.

## Notes and limits

- **Unverified coverage:** these are disposable service/receipt fixtures with synthetic bundles and recorded SQL, not live Claude callbacks or the Fresh runner end to end. Retirement, restart, full/closed queues, failed snapshots and interruption after each individual barrier were traced, not all fault-injected. The passed focused tests do not replace the isolated two-worktree package/rollback check required by 6d.
- **Known scope limit:** active overlapping waits and ambiguous displayed/side/immediate/turn-advancing writes remain quarantined. That restriction is explicit in the approved post-challenge scope; widening it needs a separate design, not clearing a busy flag.
- No should-fix or nit requires a product change from this review. A follow-up test row could inject the remaining failure cuts without changing recovery policy. Keep exact original-prior comparison, all three barriers, the common deadline and pointer identity if touching this path later.
