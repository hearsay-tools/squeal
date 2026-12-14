# Wave 7q-b R2: settlement and lifetime handoffs

PASS dd3e5622da20e80c4167a9fe4d0ab0f581115fe2

Zero blockers. Both [R1](wave-7q-b.md) blockers closed, S2 and N1 corrected. No new should-fix or nit. S1 remains a retention note outside the [repair brief](../tasks/wave-7q-b-repair.md). Paths below are relative to `rust/crates/squeal-daemon`.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w7qb-r2` printed the verdict SHA twice. Reviewed `git diff fba93fb408..dd3e5622da`: 35 files, 371 insertions, 57 deletions. `git diff --check fba93fb408..dd3e5622da` and `git status --short` empty before filing.

`gh run view <id> --json name,headSha,attempt,status,conclusion,jobs` matched the verdict SHA in all four cases:

- Rust 49303185183 passed on attempt 2: macOS 26, Ubuntu 24.04 x64 and ARM. `--attempt 1 --log-failed` shows a different failure from R1: macOS `tests/hook_presence/marks.rs:47:53`, `rowless_first_print_holds_equal_print_holds_second_edit_clears` unwrapped `None`, not `WouldBlock`. `src/hook_presence/tree.rs:12-44` has a one-second Git cap. A load timeout is plausible, not proven: other failures also give no print. `--job 151706733953 --log` shows that case, R1's heartbeat case and both new B1 tests `ok` on macOS.
- CI 49303276817 and Private material 49303185174 passed on attempt 1.
- Rust parity 49303185098 passed on attempt 1. `gh run view 49303185098 --log`: 222 clone daemon cases (126 + 3 + 1 + 15 + 77) and 78 native process cases passed in each Node order.

Linux x64, Node 26.13.0, pnpm 12.15.0. `pnpm install --frozen-lockfile`, `pnpm run lint` (5483 files, 3 warnings, 2 infos, no fixes) and `pnpm run typecheck` exited 0. `git clone --shared --no-checkout . <temp>`, detached checkout of the verdict SHA, frozen install and `pnpm run build`: exit 0, clean before and after. No local full suite. `~/.codex/plugins/data/squeal-hearsay/bin/squeal checks` lists no Cargo checks. `status --wait 60000` twice on the Rust delta: revision 0, remote dormant, selection unknown, no verdict. The review path likewise had no verdict. Unfiltered `status --wait 60000` returned on quiet: no test affected at revision 1. Ran Cargo tests under `squeal hold --`.

In `rust/`, debug info and incremental compilation off. `SQUEAL_NODE` / `SQUEAL_PEER_NODE`: 26.13.0 / 22.19.0, reversed for the last two commands below. `names` holds the test names from the 36 wrapper hunks (`git diff -U0 fba93fb408..dd3e5622da -- crates/squeal-daemon/tests`).

```sh
c=~/.cargo/bin/cargo
d() { "$c" test --locked -j 2 -p squeal-daemon --features daemon-allocator "$@"; }
"$c" fmt --check                                                   # exit 0
"$c" clippy --locked -j 2 -p squeal-daemon --all-targets -- -D warnings
# exit 0, also with --features daemon-allocator before --
d --lib -- service::private:: service::hooks::drive::effects::     # 3 passed
d --test hooks_and_settlement                                      # default parallelism: 261 passed, 15 ignored
d --test daemon_service -- $names --include-ignored --test-threads=4 # 19 passed
d --lib -- only_guarded_end_revision_movement_returns_moved \
  three_confirmed_revision_misses_do_not_install_unchecked_idle --include-ignored --test-threads=1 # 2 passed
d --test daemon_service -- only_the_second_same_ms_leave_can_offer --ignored # 1 passed
```

`cargo metadata --format-version 1 --no-deps` and `"$c" test --locked -j 2 -p squeal-daemon -p squeal-hooks -p squeal-cli --features squeal-daemon/daemon-allocator -- --list` with and without `--ignored`: eight integration binaries. CLI 8 unit + 10 integration, hooks 1 + 120, daemon 405 + 702. **1,246 discovered, 944 ordinary and 302 ignored.** R1's 1,244 plus exactly the two B1 units. No test removed, renamed or newly ignored. Replaying the Rust parity selectors with `--list --ignored` gave 222 clone and 78 native process cases. Only the opt-in user-bus probe and `dev_hook::pair::respond` child helper are excluded. Discovery is not execution.

## What fits

**B1 closed (032-271).** `src/service/hooks/drive/effects.rs:13-25,46-66` implements the sole settlement-to-refusal conversion. Live verdict and silent commit advance the pin, finish any authorized departure, then call `check_sides`. Private `Offer::verdict` checks the same pair and report, consumes the suspended book once and calls `verdict_status` (`src/service/private.rs:255-294`). `Some` uses that same helper, `None` is a negative vote, and `PrivateError::Settlement(e)` uses `e.into()`. Departure and I/O still give `Unavailable`. Only `Suspended::verdict` constructs that settlement variant (`src/receipts/private.rs:220-246`), not private open, close or suspend. The pair still treats a failed vote as invalid I/O (`src/socket/pair/child.rs:137-139`). No replay or wire change.

Checked settlement callers throughout `src/service/`, including prelude, observations, Slow admission, Fast leave and immediate writes. No converter bypass found. `applied` still rechecks a confirmed guarded End miss and returns `Applied::Moved`, not a generic conflict. The new units exercise the shared helper with Code and the private status path with Lint: `RolledBack` becomes `Failed`, `Ok(false)` succeeds. The private test also checks outer `TooLarge`. These are result-boundary tests, not injected writer failures.

**B2 closed (032-274).** `tests/hooks_and_settlement.rs:33` and `tests/daemon_service.rs:20` call `tests/common/isolation.rs:25` before setup. The exact child must enter the named case and exit successfully within 30 or 60 seconds respectively. The hooks cases need only the system path. The daemon cases forward PATH, TMPDIR and both Node paths. The one ignored wrapped case passed in both orders. Removing the three-line guards in memory reproduced the original fixture files byte for byte: 17 hooks cases and 19 daemon cases, all exercised.

- Covered all four repeat `Fixture::job` users in `tests/hook_presence/legacy.rs`, including heartbeat. The fifth uses one write then reads. `marks.rs:136` isolates the linked-root loop. The other wrappers cover consumer/context restart, history, offline registration, lifecycle, scripted invocations, shutdown probes, private pairs and stamps.
- No additional exposed same-clone handoff found in `store_and_engine`. `hook_protocol` already holds `CHILDREN` across the spawning fixtures and handoffs. Launch isolation and standalone `socket_owner` remain. No new acquisition retries, deadline changes or weaker contention assertions. Bounded acquisition waits in `tests/history_presence/git.rs:19`, `tests/hook_registration/offline.rs:60` and `tests/lifecycle/owner.rs:102` predate this repair. Production `src/launch/guard.rs:62-90` still uses `try_lock`.

**S2 and N1 closed.** The driver notes match `step.rs:6-14,130-137` and `fast/decide.rs:98-104,177-187`: use `entry()` for harness, handed and clock, keep `prepare()`, revalidate and attach the original leave stamp. The live acceptance path advances before `end_marked_child`. Checked the six NOTES files against Cargo discovery. With the allocator, `daemon_service` filters for invocation/native caller, launch, service and socket listed 57, 13, 25 and 31 cases respectively, including two socket continuation cases. `store_and_engine` registration listed 18 and `hook_protocol` dev_hook 35. `hook_process` remains separate. The Linux user-bus probe remains opt-in.

## Inputs for the next slice

R1 S1: `end_child_after_acceptance`, `synchronize`, `seed_lint`, `evidence` and `recheck` remain for test callers. Preserve the negative unmarked private departure case. Keep R1's Wave 8 order and budgets: check authority before binding, release reads before external waits, recheck before submission and never replay an ambiguous vote. No new D15 exception. Only the scratch daemon changed. No public launcher benchmark inputs, job or timing claim here. The paired comparison remains [Wave 10](../status.md).
