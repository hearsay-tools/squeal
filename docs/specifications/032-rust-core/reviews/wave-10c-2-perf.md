# Wave 10c-2 performance repair review (032-321 and 032-321b)

FAIL 0eb2f8960273ac900de2be360106b6a6147af525

3 proven blockers, 1 should-fix, 0 nits. The requested test filters pass. They miss a broken CI fixture, a completed producer refusal discarded on expiry and an idle clock that never reaches the new thresholds.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD` returned the SHA above here and in the isolated boat.dev checkout. `git status --short` empty before and after checks. `git diff --check 149427085d..HEAD` clean. Read all 24 files (+629/-89). The brief's `ed3ab094a9` is `337882a2d5` in this range (same `git patch-id --stable`, `2bc7de486d`). Paths below start at `rust/crates/` unless stated otherwise.

- `pnpm install --frozen-lockfile` (12.15.0), `pnpm run lint` (5,525 files, no fixes), `pnpm run typecheck`, `pnpm run build`: exit 0 on Node 26.13.0, no drift.
- Both Node 26.13.0 and 22.19.0: `pnpm run check:board` reported 161 files, 325 open and Triage rows, ok. `pnpm run check:private` lacked `origin/main` on the shallow sandbox. Repeated in the original clean worktree with `pnpm run check:private 149427085d`: 629 added lines in 24 files, ok on both. Local denylist skipped, CI Private material 49943852554 passed.
- Both orders with the named Node first on PATH, `SQUEAL_NODE` and `SQUEAL_PEER_NODE` swapped, `SQUEAL_REAL_HOSTS=1`, Rust 1.100.1, `~/.cargo/bin/cargo` from `rust/`: `cargo fmt --check`, `cargo clippy -j 2 --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`, `cargo build --locked -j 2 -p squeal-cli` all exit 0. `cargo tree --locked -p squeal-cli`: identical 519 lines, no daemon, engine, code-pass, lint, openssl, native-tls or tokio.
- `cargo test --locked -j 2` with the arguments below and `--include-ignored --test-threads=1 --nocapture` after `--` (extra groups run without `--nocapture`). Counts **per Node**, 0 failures:

| Selection | Passed |
| --- | ---: |
| `-p squeal-engine --test assembly -- groups::batch remote::routing quiet proof container::lifetime` | 71 |
| `-p squeal-engine --test assembly -- groups:: --skip groups::batch` | 6 |
| `-p squeal-daemon --features daemon-allocator --lib -- lane host_idle_minutes host_retirement` | 4 |
| `-p squeal-daemon --features daemon-allocator --test store_and_engine -- writer:: analysis::` | 16 |
| `-p squeal-daemon --features daemon-allocator --test daemon_service -- --skip launch::process::real_scope_ --skip dev_hook::pair::respond` | 162 (one filtered) |

`gh run list --commit <sha>`: Rust 49943852750 passed. **Rust parity 49943852586 failed** (B1, `gh run view 49943852586 --log-failed`). No TypeScript CI result listed. `squeal checks` and two `squeal status --wait 60000 <24 paths>` reads: revision 0, remote dormant, selection unknown, no verdict. Cargo tests above cover the Rust changes. No full suite or benchmark run by this reviewer. All extra probes used scratch roots or external test drivers linked to the clean build. No live `~/.squeal` directory on the VM. Deleted `bx_swxvg827`; `boat list` returned no sandboxes.

## Blockers

### B1 (proven): the linked-worktree proof cannot reach quiet within its deadline

`squeal-daemon/src/service/mod.rs:42-43`, `src/bin/squeal-dev.rs:100-106`, `tests/live/fixture.rs:68-74,228-235`, `tests/live/proof.rs:101`. The service tests opt into short retirement. The Linux owner-loss proof still launches through `ensure`, which starts `serve-inherited` without the override. It waits 20 s for quiet with a 120 s default and no earlier configured bound. CI stopped at this assertion after 22.03 s: revision 3, ready, not running, `quiet=false`, one host. The subsequent stale-result and crash/restart assertions never execute.

Give this disposable fixture a short explicit engine exit bound (for example `daemon.unusedExitMinutes: 0.05`), or propagate an explicit private short timer through its launch. Keep the competing `ensure` calls, process-exit assertion and original timeout. Run `cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test hook_protocol -- live::proof::linked_worktrees_survive_owner_loss --ignored --test-threads=1` on both Node orders.

### B2 (proven): caller expiry discards an already completed invalidation

`squeal-engine/src/assembly/confirm.rs:49-63`, `host/admission.rs:78-87,112-145`, `squeal-daemon/src/registration/drive/refresh.rs:16-20`. The single deadline sample avoids two conflicting clock reads. It does not distinguish a worker that ran out of budget from a timely negative reply waiting in the channel. The early expiry paths also call `abandon_confirmation` without inspecting the pending reply. `stop_probe` drops the receiver. This is different from abandoning a still-pending healthy check.

External Rust probe using the existing `assembly/container.rs` fixture and candidate libraries:

1. Settle a passing container test. Create `rebuilt` (image ID changes), or in a separate run call `allow(&t, false)` to revoke consent.
2. Start `poll_confirm_inputs` with 500 ms. First result `None`. Observe the extra image inspection for rebuild and the worker thread count back at baseline by 84 ms in both runs. Do not poll again until 510 ms. No revert or workspace edit.
3. Both returned `TimedOut` but left `ready=true`, **old passing file `current=true`**, `last_loss=None`, `pending_pass_changed=false`. Immediate new `confirm_inputs` returned `false`, `current=false`, `pending_pass_changed=true`; revocation now recorded the container refusal. This proves stale engine state, not a successful denial from the expired call.

Separate producer outcomes at source (current, changed, genuine error, budget/cancellation). Preserve completed negative evidence for the matching inventory on both abandonment and receive, including the daemon's early timeout. Withdraw on movement or genuine error while still returning `TimedOut` to the expired caller. Never treat a deadline-generated `false` as movement. Test queued mismatch and queued error with a delayed owner poll alongside the existing delayed-healthy case.

### B3 (proven): periodic observation defeats both positive host idle limits

`squeal-daemon/src/registration/drive.rs:293-306`, `squeal-watch/src/lib.rs:9,126-145`, `squeal-engine/src/assembly/{drive.rs:124-136,writer.rs:153-169,status.rs:96-108}`. The watch schedules a full reconciliation every 30 s. Even a no-change pass goes through a pending write or rediscovery, so `!c.ready` clears `self.settled`. No positive whole-minute policy or 120 s fallback can elapse between these resets. A pure duration conversion test and a 3 s override both miss this.

I started four independent scratch `squeal-dev serve` roots on Node 26.13.0. Each had one passing node:test file, `lookup-then-run-missing`, coverage and complexity off. After registration I only read passive `status ... files` at 3, 12, 33, 65, 96 and 128 s. All stayed at revision 0.

| `runner.hostIdleMinutes` | Observed |
| --- | --- |
| `1` | Same PID 64911, ready and not quiet at 65, 96 and 128 s |
| `null` | Same PID 64951, ready and not quiet at 128 s |
| `0` | Same PID 65008 at 128 s, as expected |
| `0` with `daemon.unusedExitMinutes: 0.15` | `idleDue=true`, quiet, no PID, not current by 12 s, as expected |

Keep the host inactivity origin across no-op background reconciliation. Gate the actual close on safe readiness, no flight, no refresh, no pending coverage and `quiet()`'s runnable check. Reset on real activity, not every temporary loss of readiness. Preserve independent engine `idle_due`. Add an owner-loop test crossing multiple watch periods with an injected clock, including an edit that restarts the bound.

## Should-fix and nits

**S1 (proven, nonblocking).** `squeal-daemon/src/service/NOTES.md:50-53,111,118` still describes two shared slots and 3 s quiet. Update the private driver notes for CPU sizing, consumer expiry versus host retirement, project override precedence and the `serve` / `serve-inherited` test option. No public `squeal` flag changed. No nits.

## What fits

- Capacity samples `available_parallelism` once, defaults to 2 on error and uses `max(1, cpus - 1)` for both `Capacity::new` and stats. Matches `src/core/capacity/pool.ts:198` and `src/core/daemon/user-config.ts:35`. No claim that a three-slot grant avoids the four-worker fallback in `width.rs:99`.
- Consumer sweep stays at 3 s. The private override parses a single `u64` millisecond argument before the existing scratch and lifetime checks. Missing, negative, fractional, overflowing and extra arguments returned `Invalid` for both server forms. The real Vitest session kept its PID over each 4 s pause. Break/fix post-tool pushes took 194/198 ms on Node 26 and 170/159 ms on Node 22.
- Two uncontested local batches used one listing PID and one Vitest config start. Routed batches and beside, slow and named lanes retain their own instances. On contention the original session moves into the flight before rediscovery. The beside result settled first, the old report was not accepted and no cancellation was delivered. An external extension of the gated edit test on both Nodes checked `/proc`: original and beside PIDs exited after ack, the next batch reused the replacement listing PID with no fourth start, and shutdown reaped it.
- Without producer movement, deadline expiry retained the warm host and no loss. Timely movement still withdrew. B2 concerns delayed consumption of a completed negative, not the healthy timeout path.
- `Job::new` wraps ordinary results in `Some`. The conditional lane checks generation before and after successful apply. Only explicit rollback success on `None` takes the cancellation path. The code/lint TEMP table survived with zero rows and zero failures; invalid SQL counted one failure each. SQL errors and panic are wrapped as `Other`, exhausted busy as `WouldBlock`. Failed commit requires rollback proof or becomes ambiguous. These drop the connection and count failure. `signal_commit` requires `Committed`.
- No TS source, plugin dist, benchmark, board, manifest, lockfile or CLI changes. No new top-level test binary or unsafe code. `032-321b` is evidence at `1ef4927412`, not this candidate. Its table agrees with the probe semantics and counts: 1/9 timely at zero wait, 5 owed, 3 paid before SDK abort; 8/8 measured timely at 1500 ms with one unmeasured attempt. It does not claim permanent loss or hide the failed batch. Seven release widths include 155,000 on both orders. I checked the report against the fixtures, not a new release run.

## Next wave

Repair B1-B3, repeat the discriminating checks and exact-SHA CI, then re-review the delta. Coordinator owns the pending boat.dev comparison: TS `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` versus the repaired SHA, not the superseded Rust `1ef4927412` or this failed candidate. Use `bench/boat-run.sh`, `ref`, `wt-3`, `wt-6` with code, coverage and oxlint, plus `size-l` per 032-321. Check matched work, push delivery, idle host removal and SQLite integrity before interpreting scores. No benchmark result for this SHA is claimed.
