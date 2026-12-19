# Wave 11a-4 R4: FAIL 171768c73d93e1a11e399972da6f79a7f863f3d1

One proven blocker, B5 in 032-341. One non-blocking note, no nits. Bounded by [R3](wave-11a-4-r3.md) and `13acc9e4b5..171768c73d` on `cand/032w11a-4-r4`. The original overlap now succeeds. **Retirement starting after the first inventory read still makes a place timeout look like a daemon failure.** No other R3 disposition changes.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD                      171768c73d93e1a11e399972da6f79a7f863f3d1
git rev-parse origin/cand/032w11a-4-r4  171768c73d93e1a11e399972da6f79a7f863f3d1
git diff --shortstat 13acc9e4b5..HEAD   7 files changed, 187 insertions(+), 45 deletions(-)
git diff --check 13acc9e4b5..HEAD       no output
pnpm install --frozen-lockfile          Done in 1.8s using pnpm v12.15.0
pnpm run lint                           exit 0, 5521 files, 3 warnings, 2 infos
pnpm run typecheck                      exit 0
pnpm run build                          exit 0, TS and 5 plugin builds
git status --short                      clean before and after build
pnpm run check:private 13acc9e4b5       187 added lines in 7 files, ok (local denylist empty)
(cd rust && cargo fmt --check)          exit 0
```

In `rust/`, `CARGO_PROFILE_DEV_DEBUG=0`, each Node first on `PATH`:

```text
cargo test --locked --offline -j 2 -p squeal-cli --test cli -- cap_wait_survives_concurrent_retirement_overlap cap_wait_releases_lock cap_timeout_no_second_tree lifecycle:: --test-threads=2
v26.13.0  13 passed; 0 failed; 0 ignored; 217 filtered out; 24.28s
v22.19.0  13 passed; 0 failed; 0 ignored; 217 filtered out; 24.07s
```

Affected evidence unverified: the registration reported dormant validation and no installed dependencies at revision 0. No live-store status request under the isolation rule. The bundled `squeal checks` lists default tests, not Cargo. No local full suite. Process 6c: `v0.1.812` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`) vs the candidate above, `@hooks`, `@contention`, `@scheduler` per R3. No benchmark owner, job or result supplied. No boat run.

### Exact candidate CI

Read `gh run view <id> --json headSha,headBranch,attempt,name,status,conclusion,jobs` and Rust job logs via `gh api`. Same branch and full SHA as above. No dispatch or rerun.

- Rust 50528286273: success, attempt 1. Ubuntu x64 155908784419 and ARM 155908784647: CLI 230 passed each. macOS 26 155908784679: CLI 229 passed. All three logs show all three cap tests `ok`.
- Rust parity 50528286271: success, attempt 1, all six jobs.
- Private material 50528286292: success, attempt 1.
- CI 50528311784: success, attempt 1. All six Node 22 shards, Node 24, Node 26 and CI result passed.

## B5: retirement starts between observations (proven, blocking)

Linux, supplied candidate debug binary. Each run used a new disposable Git repository and empty environment except `PATH`, private `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR` and `GIT_NO_REPLACE_OBJECTS=1`. As in `tests/status_at/live/regressions.rs:143-160`, use an empty package, nodeTest `app`, coverage off, passing `b.test.mjs`, three commits with `a.test.mjs` pass/fail/pass and `daemon.maxCommitDaemons=1` at HEAD. Run `start`, then `status --at=HEAD~1 --run --wait=15000 --json a.test.mjs` to fill the slot. The old id below is the first 16 hex digits of SHA-256 of that tree path.

Start `status --at=HEAD~2 --run --wait=635 --json a.test.mjs` at 0 ms. At 420 ms verify it is waiting with two worktrees and launch `stop --at HEAD~1`. At 535 ms take `BEGIN IMMEDIATE` on the fixture `.git/squeal/store.sqlite`. Roll back at the time below. To place the stop between two reads, delay just one send in each process, without changing any bytes or syscall results:

```text
waiter: strace -tt -yy -s 8192 -e trace=read,recvfrom,connect,sendto,fcntl -e inject=sendto:delay_enter=60ms:when=2 -o <trace> <waiter command>
stop:   strace -tt -s 256 -e trace=sendto -e inject=sendto:delay_enter=135ms:when=2 -o <other-trace> <stop command>
```

Schedule A uses those delays and rollback at 666 ms. Schedule B delays the waiter's **third** send 50 ms instead, the stop's second 115 ms and rolls back at 655 ms. This is timing-sensitive. Check the sequence, not just the sleeps. `unlock` measures from receipt of retiring Stats to the waiter's whole-file `F_UNLCK` on `checkouts.lock`.

| Schedule | Node | Old id | Waiter's observations | Unlock | `run.usedMs` |
| --- | --- | --- | --- | ---: | ---: |
| A | 26.13.0 | `27ef5e0e94898566` | active, retiring | 62 ms | 761 |
| A | 22.19.0 | `9ac898007d4be96c` | active, retiring | 62 ms | 762 |
| B | 26.13.0 | `01f9a769a17f773b` | active, active, Busy, retiring | 53 ms | 778 |
| B | 22.19.0 | `445ec5364078ace9` | active, active, Busy, retiring | 53 ms | 768 |

All four stops exited 0 and removed HEAD~1. One worktree remained. All four waiters exited 3, `reached=false`, **`late=false`**, `problem` ending in `still holds its lock`. `files[0].at` was `not determined` with that error as `reason`. No hang, no `invalid data`. The problem is not a few milliseconds of report overhead. The one-wait contract (023 D7.3-4) and 032 D15 require preserving the distinction between an expired wait and failure. The clone lifetime lock belongs to a daemon that should still serve the current tree.

An untraced variant also exercised the waiter winning retirement. At 340 ms hold `BEGIN EXCLUSIVE` on the fixture `.git/squeal/locks/<old-id>.sqlite` before starting stop. This delays `lifecycle/stop.rs:59-60` after the lease stop request. Hold the main writer from 396 to 496 ms, release the legacy lock at 540 ms. With `--wait=460`, stop exited 0 on both Nodes. The waiters exited 3, unreached, `late=false`, with `unexpected end of file` (26, 518 ms) or the lock diagnostic (22, 520 ms).

### Cause and repair

Paths relative to `rust/crates/squeal-cli/src/`. `lifecycle/stop/checkout.rs:155-161` returns `DeadRetire::Retiring` **only** for the preflight. If that read was active, `native::stop` runs synchronously under the guard from `status_at/checkout/places.rs:117-126`. In A, `lifecycle/native.rs:204-207` sees retirement and sends no unregister. In B, the waiter sent one fenced unregister based on active Stats, got `Busy` (wire refusal 0), then saw retirement at `:245-251`. Neither retries the command. Both enter `:267-280`, re-observing and sleeping a full 50 ms **with the guard held**. At expiry `:282-298` reports the clone lock as an error. `status_at/active.rs:150-155` sets `late` only for typed `TimedOut`. This is not a proven permanent deadlock.

Give the sweep a non-waiting retirement operation. Return `Retiring` to the admission loop on any verified retirement, including the second Stats and the Busy/NotRegistered recheck. Keep standalone stop's confirmation separate. Release the guard before polling, carry the original deadline, and return a typed place timeout at expiry. Preserve errors unrelated to expiry, never replay an uncertain unregister and revalidate the dead owner before removal. Pin both transitions with a barrier or scripted inventory. Assert the lock is acquirable during the wait, a long wait reaches the new tree, and a short one returns exit 3, `late=true`, no new tree and no daemon-lock diagnostic. The new regression at `tests/status_at/live/regressions.rs:229-275` uses fixed sleeps and a 15 s budget. It can pass without ever observing retiring Stats.

## What fits

- Repeated R3 at 780 ms, main writer held across stop for 95 ms, waiter `--wait=15000`. Traced retiring ids `feac076e24e4abab` and `c37adc45c8cc86b2` on Node 26 and 22 respectively. Both stops and waiters exited 0. Waiters reached HEAD~2, unchanged pass/pass, `usedMs` 1615 and 1579. Cleanup left one tree.
- With retirement already visible at preflight, `sweep.rs:23-30` propagates the flag and `places.rs:125-136` drops the guard before sleeping. At `--wait=650`, main writer from 539 through 690 ms across stop, traced two retiring reads and intervening checkout unlocks on each Node. Both stops succeeded. Waiters exited 3, `late=true`, `reached=false`, no new tree, `problem` and `reason` both `timed out` (771/778 ms). Expiry during the sleep can reach a fresh socket check with no time left instead of the retirement-specific message. Ordinary full-cap timeouts still passed the exact TS comparison on both Nodes.
- No new unsafe code, dependencies, SQLite schema, stored format, key or wire changes. `NotRegistered` shares the Busy arm by inspection, not by live observation. Validated absence returns without another unregister. A still-active registration fails rather than being unregistered again.

## Non-blocking note and next wave

**Plausible, malformed inventory.** `lifecycle/native.rs:24-39` does not catch arbitrary `InvalidData`. It checks server, roots and the worktree and phase strings it visits. But a matching retiring row without a registration, or followed by a duplicate root, returns true before `squeal-daemon/src/launch/mod.rs:130-162` can reject malformed data. No such output observed from the real daemon. Share the complete inventory validator and allow the target's retiring phase explicitly. Test missing and duplicate registrations.

Carry only B5 forward as blocking. Follow process step 6's repair budget before another repair. Require independent re-review and exact-SHA CI on any replacement. Do not reopen B1 or 032-343 on this evidence.
