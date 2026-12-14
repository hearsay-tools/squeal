# Wave 7q-b: 032-270 to 032-274

FAIL fba93fb40857954b70a8dcd3ae1afe5dd4f261e8

Two blockers, two should-fixes, one nit. [Brief](../tasks/wave-7q-b.md), [quality scan](../quality/2026-12-5.md), D14 and D15. Rust paths below are relative to `rust/crates/squeal-daemon` unless specified.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD origin/cand/032w7qb` printed the verdict SHA twice. `git diff --shortstat 11931805a4..HEAD`: 309 files changed, 4359 insertions, 5585 deletions. `git diff --check 11931805a4..HEAD` and `git status --short` empty before filing.

- `gh run list --commit fba93fb40857954b70a8dcd3ae1afe5dd4f261e8`, `gh run view <id> --json attempt,jobs` and `gh run view 49297597189 --log-failed`: Rust attempt 1 failed on macOS (B2). Ubuntu 24.04 x64 151681057604 and ARM 151681057989 passed. Private material 49297597284 passed. CI 49297597298 in progress, Node 24 and 26 green, six Node 22 shards running. Rust parity 49297597509 passed through the engine and daemon build. Clone daemon running, native hook processes pending. Pending checks are unverified, not findings.
- Linux x64, Node 26.13.0, pnpm 12.15.0. `pnpm install --frozen-lockfile` succeeded. `pnpm run lint`: 5483 files, 3 warnings, 2 infos, no fixes. `pnpm run typecheck`: exit 0. Temporary `git clone --shared --no-checkout . <temp>`, `git checkout --detach <verdict SHA>`, repeated frozen install and `pnpm run build`: exit 0. Status empty before and after. No local full suite.
- `~/.codex/plugins/data/squeal-hearsay/bin/squeal checks` listed no Cargo checks. `status --wait 60000` twice for the projection, group dispatch and workflow: revision 0, remote dormant, selection unknown, no verdict. Ran targeted checks under `squeal hold --`. After drafting, the path wait still gave no verdict. Unfiltered `status --wait 60000` returned on quiet: no test affected at revision 1.
- Scratch daemon only. No public launcher change, paired benchmark result or pending job. The launcher comparison remains [Wave 10](../status.md). No timing claim.

In `rust/`, `SQUEAL_BIN` unset, `SQUEAL_NODE` and `SQUEAL_PEER_NODE` pointing at 26.13.0 and 22.19.0 respectively unless noted. Debug info and incremental compilation off.

```sh
c=~/.cargo/bin/cargo
d() { "$c" test --locked -j 2 -p squeal-daemon --features daemon-allocator "$@"; }
"$c" fmt --check                                                     # exit 0
d --lib -- edited_fresh_read_checks_current_states_once_including_alongside \
  --ignored --test-threads=1                                         # 1 passed each Node order
d --lib --test hooks_and_settlement --test daemon_service -- \
  visibility_depends_on_progress registration_visibility private_call_ \
  cancellation_stops_the_first_byte ping_rejects_an_uppercase settlement_refusals_preserve \
  clock_charges_setup aba_ _aba service::unbound:: --test-threads=1   # 16 + 1 + 3 passed, 2 ignored
d --test hooks_and_settlement -- hook_presence::marks::legacy:: settlement::sides:: \
  --test-threads=2                                                   # 9 passed
d --lib --test store_and_engine -- _aba changed_handoff_before_dispatch denial_requires_install \
  required_groups_request_lookup same_ms_consumer_and_restarted \
  --ignored --test-threads=1                                         # 3 + 3 passed, includes both ABA cases
d --test hooks_and_settlement -- stop_text::oracle:: --ignored --test-threads=1  # 2 passed
"$c" test --locked -j 2 -p squeal-policy --test contract bounded_policy          # 1 passed
"$c" test --locked -j 2 -p squeal-hooks --test hooks -- header::                # 29 passed
"$c" clippy --locked -j 2 -p squeal-daemon -p squeal-hooks -p squeal-cli --all-targets -- -D warnings
# exit 0, also exit 0 with --features squeal-daemon/daemon-allocator before --
```

### Discovery, not execution

Compared detached `ebc2096bd4` (immediately before Q1, including Q2 to Q5) with the verdict SHA. `cargo metadata --no-deps --format-version 1` and `cargo test --locked -j 2 -p squeal-hooks -p squeal-cli -p squeal-daemon --features squeal-daemon/daemon-allocator -- --list` with and without `--ignored`:

| Crate | Integration targets before / after | Unit tests both | Integration tests both | Ignored both (unit + integration) |
| --- | ---: | ---: | ---: | ---: |
| CLI | 2 / 1 | 8 | 10 | 0 |
| daemon | 47 / 6 | 403 | 702 | 126 + 176 |
| hooks | 13 / 1 | 1 | 120 | 0 |

Actual total 62 (not 61) to 8. Both sides: 1244 tests, 942 ordinary and 302 ignored. Compared name multisets including multiplicity, adding the old target as module prefix for folded integrations. No loss or substitution. Replayed `.github/workflows/rust-parity.yml:132-158` selectors with `--list --ignored`: 222 clone cases plus 78 native process cases. Difference from the ignored set: only `launch::process::real_scope_runs_in_its_own_cgroup_and_does_not_retry_a_failed_server` and the `dev_hook::pair::respond` child helper. Discovery does not prove a parallel suite is safe (B2).

## Blockers

**B1 [proven, 032-271]. Private side errors still bypass the single converter.** The brief (lines 54 and 65) requires the sole converter *across `service/`*. `src/service/private.rs:278-279` still uses `side.map_err(|_| Refusal::Unavailable)?`. This is a direct conversion, not the outer `PrivateError` on line 276. `src/settlement/mod.rs:48-66,155-175` defines both sides as `Option<Result<bool, settlement::Error>>`. After main commits, `ack` returns a definite rollback inside `Some(Err(RolledBack))`. `src/receipts/private.rs:227-246` forwards the settled sides. Live `src/service/hooks/drive/effects.rs:13-25,55-56` uses `ack?`, so that same error means `Failed`, not `Unavailable`. This is a proven done-when miss even though `src/socket/pair/child.rs:137-139` currently collapses private verdict errors to invalid I/O. No claim of different wire bytes.

Use `side?` or share one typed side-result helper with `committed`. Cover definite rollback and `Ok(false)` (superseded, not a failure) in both routes. Never retry a committed decision. Audit the outer `PrivateError::Settlement` separately from departure and I/O. Prelude and observations now propagate `Moved` as `Conflict` and `TooLarge` as `TooLarge`. The test at `effects.rs:240-247` exercises a local `?`, not those callers, so it cannot detect bypasses. Keep the special confirmed guarded End miss as `Applied::Moved`.

**B2 [proven gate failure, 032-274]. The consolidated target fails in the candidate matrix.** Rust 49297597189, `Cargo (macos-26)` 151681057814, `cargo test --locked --features squeal-daemon/daemon-allocator`, `hooks_and_settlement`, exit 101:

```text
hook_presence::marks::legacy::heartbeat_must_be_strictly_newer_and_only_fresh_while_registered
crates/squeal-daemon/tests/hook_presence/legacy.rs:12:58:
called `Result::unwrap()` on an `Err` value: Kind(WouldBlock)
test result: FAILED. 260 passed; 1 failed; 15 ignored
```

`tests/hook_presence/legacy.rs:11-31,108-143` takes and drops `ServerGuard` per job, then reacquires it on the same clone. `src/launch/guard.rs:62-90` uses a nonblocking lock. **Plausible cause only:** another test forks while the guard is held. A close-on-exec descriptor can keep the lock until exec, as documented in `tests/common/isolation.rs:1-14`. The hosted interleaving is unknown. The filtered Linux pass above does not close this gate or establish that Q1 introduced the failure.

Wire `tests/common/isolation.rs::run_exact` into `tests/hooks_and_settlement.rs` and isolate repeat-acquisition cases before fixture setup, preserving the required child environment. Check the siblings in `legacy.rs` and `tests/hook_presence/marks.rs:171`. Keep real contention tests, deadlines and production locking intact. No retry loop. Require a green Rust matrix on the repaired SHA.

## Should-fix

- **S1 [proven, Q2 retention].** Not every listed API disappeared. `src/settlement/bundle.rs:42,63-66` still exposes unmarked departure, `src/receipts/mod.rs:256` has `synchronize`, `src/surfaces/lint/mod.rs:119` has `seed_lint`, and `src/registration/evidence.rs:181,221` has `evidence` and `recheck`. These have test callers, e.g. `tests/suspension/private.rs:211`, `tests/receipts/races.rs:28`, `tests/surfaces/lint.rs:10` and `tests/registration/publication.rs:43-55`. The brief says to verify disuse first. Record the retained test seams explicitly or migrate callers to shared fixtures before deleting them. Preserve the negative private departure case.
- **S2 [proven, Q4 guidance].** `src/service/hooks/drive/NOTES.md:15-18,67-70` still teaches removed `step.harness()`, `step.handed()` and `step.clock()` accessors and recommends unmarked departure. Use `step.entry()` fields and the stamped path in `fast/decide.rs:184` and `effects.rs:49-52`. A new driver should not copy the legacy exception.

## Nit

**N1 [proven, Q1].** `src/{invocation,registration,service,socket,launch,bin/squeal_dev/hook}/NOTES.md` at lines 142, 131, 147, 125/189, 71 and 111 respectively still name removed Cargo targets. Switch to `--test daemon_service` with module filters, `--test store_and_engine registration::` or `--test hook_protocol dev_hook::` as appropriate. Keep the user-bus probe opt-in.

## What fits

- **032-270.** No `Route::Legacy`, legacy invocation client or `socket/lifecycle.rs`. `src/socket/mod.rs:183-222` checks lifetime ownership, request, root, absent endpoint and time, invokes once and validates successful output against `Expected`. Native `src/invocation/native/mod.rs:203-227` still requires the checked redirect and clean pair completion before `ResumeSlow`. Exchange, delivery registration, handle and hooks header registration: 233, 266, 276 and 239 lines. Code and lint provide `in_progress`; lifecycle saves it and delivery filters on the bit, not English. Wording regressions, headers and Stop oracle passed. Rendering is unchanged. The private `dev.lifecycle-lines` record is now `[before, after, in_progress]` per side. Old pairs fail closed (`src/lifecycle/sides.rs:58-82`), not a claim of mixed-version scratch compatibility or a live TS store migration.
- **032-271 apart from B1.** `step.rs` 258 lines. No `fast/absent.rs` or `idle/clock.rs`. `src/service/unbound.rs` keeps separate 32-slot tables, key/harness/epoch and entry identity through cancellation, expiry and rotation. First Stop cannot repark a stale checkout. The clock still charges setup and does not grant future-entry credit. Admission and handoff limits below remain intact.
- **032-272.** `src/hook_read/owner/projection.rs:49-71` computes status once in the transaction. Delivery and warning reuse it, including alongside. `tests/delivery/status.rs:107-131` checks two projections, one SQL counter hit (`src/context/proof.rs:89`), shared `Arc` identity and the uncovered-file warning. `Owner`, `Cut` and `Opening` still control construction and revalidation. News, commands and context borrow `Evidence` without upgrading recorded state to fresh. No source `hook_view`, proofs adapter or `scope::paired`. No `hook_files`, `HookFileView` or `stop_requires` in `squeal-engine`. `src/registration/groups.rs:65-103` checks the pinned policy and handoff, then rejects the entire batch before scheduling if any group is not required or is lint.
- **032-273.** `src/sql_budget.rs` preserves the distinct guard and persisted history encodings. One `/dev/urandom` site in `src/primitives.rs`. Uppercase ping rejected. `squeal-policy/src/file.rs:52-73` opens with `NOFOLLOW | NONBLOCK | CLOEXEC`, checks that descriptor for a regular file and reads at most 1 MiB plus one. No remaining `symlink_metadata` policy precheck in the affected paths, including `hook_read/owner/mod.rs` and `stop_facts/tree.rs`. The separate command recognition text reader is not this defaults loader. Lifecycle, settlement and presence use `src/writer/mod.rs:103` `Ticket::wait_until`. Timeout or lost reply remains ambiguous, never permission to replay.
- **032-274 apart from B2.** `socket_owner/main.rs` stays alone. One `fn git(` in the three test roots (`tests/common/mod.rs:12`), no journal fixture includes. `invocation::join::private::slow::cancellation_stops_the_first_byte_wait_and_reaps_the_direct_child` ran and passed.

## Inputs for Wave 8

Repair and re-review first. Check the exact repaired CI and both parity orders. Keep the public launcher on TS and writes on scratch. No lint producer until Wave 9.

- D14: verify protocol and exact bundle version at startup. Use `HostStarted.host` for JS keys, not daemon PATH. Native pytest and process use a stable non-Node version and Node platform/architecture names. No global key bump. Use `VtPattern::Node24_21` for new fingerprints, retain stored ones and UTF-16.
- Validate literal settings and compare generation, turn, wait, policy and handoff before binding. Take the fresh cut through `hook_read`, share its transaction status, release reads and ownership before Git or sleep, then recheck before submission. Dispatch required groups under the pin. Settle only the shown marks on the original vote.
- Keep the one-hour outer clock, two-second admission cap, three-second handoff with two-second look-back and original group budget. Resume only on the checked owner with the original Prepare and deadline. Never retry an ambiguous submission or lost reply.
