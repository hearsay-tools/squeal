# Beta.7 candidate 5: independent review (032-432)

**FAIL `af03e530a81309ec097472d2398f80ad228f7e0d`. Two proven fixture
blockers, both reported to the coordinator.** The macOS rollback test
cannot run the restored watcher. The status relay can discard valid calls
before testing its intended cuts. Neither establishes a native production
regression. Full CI is separately red. Managed, SSH and measurement gates
are not green here. No release approval, no additional nits.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1` throughout. The parent checklist is not
the target. Fresh disposable no-env Linux x64 Boat, isolated HOME/XDG/temp,
tracked checkout from the staged Git objects:

```text
$ git rev-parse HEAD
af03e530a81309ec097472d2398f80ad228f7e0d
$ git status --short                       # also after build and checks
[empty]
$ git diff --check 4cee595766 af03e530a8   # source repository
[empty]
```

Compared reviewed R4 `6f326fb8652b`, published beta.6 `6378196b52`,
checkpoint `662076ccf435`, unstamped integration `063c060692` and
[R1](beta-7.md) `f5d84456cf`, [R2](beta-7-r2.md) `112085c2a8`,
[R3](beta-7-r3.md) `529546820a`, [R4](beta-7-r4.md) `4cee595766`.
Applied 032 D2/D15/D16 and status, ADR 0006, [430](beta-7-early.md) and
its dispositions, [validation](../research/beta-5-validation.md) and
[beta.6](../tasks/beta-6.md). No beta.6 waiver. All seven commits since
candidate 4, 29 files (+1247/-62): prior verdict, 468, 469, 471 and its
six bundles, 474, 476. No workflow, version, installer, dependency,
benchmark, schema, key format or wire change. The measured runtime changed.

| Exact checkout command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0, pnpm 12.15.0 |
| `pnpm run lint` | 5551 files, 3 warnings, 2 infos, no fixes |
| `pnpm run typecheck`, `pnpm run build` | Exit 0, no plugin drift |
| In `rust/`: `cargo fmt --all -- --check`, `cargo build --locked -p squeal-cli --bin squeal` | Exit 0 |
| `cargo clippy --locked -p squeal-daemon -p squeal-remote -p squeal-cli -p squeal-engine -p squeal-policy --features squeal-daemon/dev-harness --all-targets -- -D warnings` | Exit 0 |
| `cargo test --locked -p squeal-cli --bin squeal -- update::active::recorded::tests` | 4/4 real TMPDIR, 4/4 symlink to it |
| `cargo test --locked -p squeal-policy --lib -- refusal_tests` | 7/7 |

`squeal status --wait 60000 docs/specifications/032-rust-core/reviews/beta-7-r5.md`
on the documentation checkout timed out: remote dormant, selection unknown.
No provider activation or local full suite. Focused `pnpm exec vitest run` with
explicit `.test.ts` paths, and `cargo test --locked -p squeal-<crate>`
with the selectors below, Rust `--test-threads=1`. Daemon used `--features
dev-harness`. Distinct Node 22.19.0 and 26.13.0 first on PATH, paired
`SQUEAL_NODE` and `SQUEAL_PEER_NODE`. **Pass counts per order**, zero failures:

| Target and selections | 22 first | 26 first |
| --- | ---: | ---: |
| Vitest `test/runner-host/remote/` providers agent37-node/bootstrap-node, package-manager, tree-install, connect-setup, lane-install/setup, remote-setup; CLI install-sh-loaded-writers/native-stop, version-sensitive, bench/bridge | 90 | 90 |
| daemon `--lib` remote_retirement, stop_expiry, driver::idle, control::slow, waiter_lock, retirement_drops_certain `--include-ignored` | 98 | 98 |
| remote `--test remote` agent37::node, lane close/concurrent/lifecycle/peer, connect::transport::loss; `--lib` connect::channel::tests | 29+2 | 29+2 |
| daemon `--test hook_protocol` waiter_lock; `--test hook_process` endings::slow, history::idle, fixture::start, codex_quiet_and_interrupt `--ignored` | 8+19 | 8+19 |
| cli `--test cli` daemon::restart::{waiter,handover}, daemon::remote_walk, update::{loaded,channel,removed}, remote::pools::native | 32 | 32 |
| cli `--bin squeal` lifecycle::native | 28 | 28 |
| Same CLI test executable, `status_at::live` live_parity_and_stop, run_keeps_an_explicit_stop, regressions cap_wait and dead_lease | 7 | 7 |
| engine `--test assembly` remote::routing, ignored_seed, owed, recovery `--include-ignored` | 88 | 88 |

## Blocking fixtures and the other red gates

Coordinator evidence, not my CI run. Rust `50940606657` passed both Ubuntu
jobs. macOS 26 `157255455927` CLI: **341 passed, 9 failed, 3 ignored**.
Both fixtures below are new since the reviewed base. Earlier macOS jobs
stopped before these integrations. They must work on the D2 matrix.

1. **B1, proven.** `rust/crates/squeal-cli/tests/update/removed.rs:206–225`
   requires the restored TS launcher to serve the flushed store. Job line
   1599: status exit 3, no daemon, startup explicitly reports missing
   `@parcel/watcher`. Native retirement, replacement protection, WAL checks,
   exact version and start already succeeded. `src/harness/build.ts:212`
   externalizes Parcel. `src/core/watcher/backend.ts:26–46` needs it on
   Darwin, but neither Cargo-only checkout nor fixture supplies it. Provide
   the pinned Darwin binding in that resolution path, without turning on
   unrelated packer cases. Keep the final settled/pass and cleanup checks.
2. **B2, proven on nonblocking accept.** `squeal-cli/tests/status_wait/relay.rs:93–112,196–202,221–256`
   makes the listener nonblocking, then assumes blocking streams. A header
   read before the client gets its greeting turns WouldBlock into EOF.
   All six boundary/movement failures have empty timelines and `no-daemon`,
   not a stale verdict. [477](../research/beta-7-macos-status.md) at
   `b5614fbddd` reproduced all six by inheriting the listener flag on Linux:
   EAGAIN before Stats, even with live upstream. Darwin flags themselves
   are inferred, not captured. Set accepted streams blocking before cloning
   as in `tests/transfer/daemon.rs:27–28`. Record the first relay failure
   and require a real request and reply. Keep movement, freshness and time
   bounds. Require both fixes on a new macOS run, no skips.

**Other two reds, mechanism unverified on Darwin.** The direct
`status_wait/pace.rs:99–111` result at 2584 ms was synchronized but running.
The 100 ms primer does not prove body entry. Date release consumption and
exact-key publication relative to the final read before changing pacing.
`update/removed.rs:233–301` reached the prompt, then saw exit 1 without
an echo or diagnostic. [478](../research/beta-7-macos-update.md) at
`700bc8c873` reproduced that observation by losing the PTY tail even on
correct refusal. Drain the diagnostic independently and verify inventory
retention. Neither observation proves a successful switch or wrong verdict.

**Separate failed suite.** CI `50940606659`, Node 22 shard 4/6
`157255457401` and aggregate red. `test/code/pass/staged.test.ts:157`
exceeded 5000 ms, then `countMissing` at `blobs.ts:92` hit a closed DB.
Coordinator's 480 controls on both Nodes reached teardown during counting,
before staging.
That explains a second error without proving a torn switch in CI. Keep all
128 paths, both readers, each stage and the ordering assertions. Red is not
waived. Parity `50940606642` passed all six, private material passed, and
`50940606851` passed all four bundle pairs per coordinator.

## 468–471: the first cuts

- **468** only canonicalizes the test parent before creating fixtures. Hash
  proof, deliberate symlink rejection, live WAL and missing sidecars still
  tested. The coordinator confirms the former macOS failures passed. R1–R3
  compilation blockers stayed closed: Linux-only procfs helpers guarded,
  459 checks `mkfifo -m 600`, type and mode, both no-writer spellings,
  refusal and time bound. No Apple runtime inferred from Linux.
- **469** `tests/registration/remote_retirement.rs` still uses a real remote
  result and Main commit at its key. Only the after-submission case disables
  unrelated complexity. Sole active Code gate, zero queued, one submitted,
  then depths one and two, unfinished owner and empty coverage until release,
  exactly one fence and that key afterward. Before submission: Main only.
  No sleep substituted for the barrier.
- **470/471** `git diff --exit-code ace84ed8f3 af03e530a8 -- plugins/codex
  plugins/codex-runtime plugins/antigravity` empty. Respective stable tree IDs:
  `eca88ae7bea6fbb1db6697c360e638c1b7d2de13`,
  `5d3ba88f874dc0b80363dec8cc8c36b01f605d37`,
  `6e3ef29e6582653832f042bb017b68e70c1f7168`. Only bootstrap/node.ts changed
  under remote TS versus 0.1.812. Evaluated `NODE_SCRIPT` in Claude, Pi and
  OpenCode `ps` and `squeal` bundles: six equal to unbundled TS and the exact
  bytes present in compiled Rust. No stable restamp.
- Independently ran the script against checksum-verified fresh Node archives
  and `createTreeHost.write/install` with locked `is-number` trees. Matching
  Node returned without creating `.local`. Forced provisioning: 22 Corepack
  0.34.0 retained Yarn and yarnpkg, 26 had neither, no pnpm/pnpx shims.
  Both pins 12.30.1 and 12.15.0 installed cold and warm on both Nodes, exact
  version, lock unchanged, unchanged repeat skipped. Existing manager got
  **one** `install --frozen-lockfile`, exit 37, no installed marker. Prior
  unqualified-enable pnpm shims survived provisioning and still failed on
  missing `bin/pnpm.cjs` on 22 for both pins. No migration or install retry.
  Setup still precedes Install then Start, including the JS tree host.
- [Managed R5](../research/beta-7-managed-r5.md) at `700bc8c873`: floor cold
  install reached both runners, seven current, expected failure and CC 25,
  **no lint verdict**. Guest removed. No reuse or managed 26 proof. Coordinator
  reproduced ESLint 9.39.1's `require.cache` error on 22 with stable and beta,
  not direct ESLint or 26. Claude lint-worker and TS provider are unchanged
  from stable. Positive 9.39.5/10.13.0 controls do not erase this blocked run.

## Installed interruption, delivery and overlap

I verified the supplied x64 checksums, compared the installer to the staged
blob and ran `bash verify.sh r5` and `pnpm exec tsx scripts/package-rust-bundle.ts
--verify` (schema 1, exact SHA, `0.2.0-beta.7`, `x86_64-unknown-linux-musl`).
SHA-256:

```text
c9b5c029870a7c0e4b076c354fff2b5528c364532a8f5f821d5663244b92228c  linux-x64 archive
1c51d30c0ad406ccad9c2f49ce6f413a8cdcc4d2d13c295750dc7c383a0caf4e  descriptor
edd26f0fab1a35fafb600ca00d0d09eaa27cd64254b5ab539e850b206a9bedb7  native binary
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  installer
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable Claude tar
```

Verified 458, 451 and 475 against the dispatch digests. Used only the
supplied 0.1.812 stable archive. Adapted 458's `scripts/runner 26 setup`
and serial `scripts/run <node> <fresh-label> r5 --trace` with an external
body-entry counter, actual installed hooks, two synthetic attended hosts
and read-only SQL. Checked snapshots rather than `proof.py` exit status.
**17 attempts: 15 armed, 2 unarmed.** Baseline named selection listed the
test, exit 3 lookup-only. Prior cases first recorded a pass. Before release:
both Fast and Slow silent 0, durable `turn:...` idle with the running key and
revision, no paid view, A Stop and B waiter live. Before final named wait:
one matching failure, current, pending cleared, first-seen or pass-to-fail.
Full keys checked. Final named wait exit 1. No B notice or duplicate payment.

| Control | 22.19.0 | 26.13.0 |
| --- | ---: | ---: |
| First failure, waiter exit 2 ms after release | 437 | 432 |
| Prior pass | 344 | 454 |
| Sole A Stop, Admit/Pending before End, first | 432 | 514 |
| Same, prior | 552 | 599 |
| Paused A SessionStart holder, competing Stop | 469 | 462 |
| Prior pass, ordinary A stop, edit while off, batch restart | 366 | 600 |
| Interrupt A only, B stays live | first Read | first Read |
| Kill fixture daemon and start explicitly | not run | first Read |

- The 12 same-serving runs paid via waiter stderr once, one A view, no
  title replay on either Read. Two earlier warm 22 attempts aborted before
  edit: both sync starts explicitly registered, two serving stamps and
  consumers, but A SessionStart waiter exited silent 0 after 127 or 31 ms.
  No holder to pause. Both roots stopped. Not wake tests. In fresh fixtures
  dispatching the original waiters after both registrations, I paused the
  verified A holder before the batch. At contention two A waiters; Stop lost
  flock 10/9 times. On resume the obsolete holder got two Conflict replies
  and exited 0. Stop admitted once. This is not a same-turn duplicate.
- **465, 011 C4/16784:** while off, revision 1 retained `d893c394f9`.
  The edit and PostToolBatch brought up a new serving stamp, same process
  beside B. Revision 2 `start` recorded old hash to `4ee0558ab1`. Verified
  both with `git hash-object`. Body 1 to 2 before named wait, no third run
  or payment after another restart.
- **453 and r12:** enrolled before End. A-only stops kept the B waiter,
  process and start ticks, but changed A's serving stamp. At interrupted
  keys `2555a6effb` (first) and `214f95bb7f` (prior), body counts went 1 to
  2 and 2 to 3. For the single kill I checked fixture store, live serve
  args, executable path and SHA via the owned process and used pidfd.
  PID/start 96677/123242 became 97725/123809. B waiter exited quietly.
  Running claim survived, key `81749e8d50`, entries 1 to 2. In all three
  explicit starts a new body entered **before** gate release. Old waiter
  silent 0, no view at settlement, paid once on first Read. Second Read
  and another stop/start/Read added neither run nor delivery. No forced
  retry. Only these proven interruptions use 40230/48304, not a same-owner
  delay, mismatched key, missed run or duplicate.

## What the prior repairs still protect

- **460+461:** `drive/idle/wake.rs` defers a successful fresh Claude Main
  comparison showing movement, not a failed read, uncertain effect or lost
  offer. No torn draft enters the machine. `native/admission.rs` parks a
  stamped live main Wait across a same-turn writer. It rechecks the original
  durable epoch and policy before use. `receipts/waits.rs` rotates a parked
  nonce without giving out the machine. Cancellation beats re-park; failed
  encoding cancels the unexposed token. No server sleep for End, second
  Prepare, owner change or vote replay. Original cutoff, at most 250 ms
  polling and touch-only grace. Ambiguous writes stay fenced.
- **463/464:** `tr4` and `p22green` had no saved idle key. Pending and silent
  exit do not prove End. Slow's requester stamp read now serializes with
  Fast preflight/admit, not with all operations. Both orders, running-key
  End, poll/cancel, actual lifecycle Busy, expiry and replacement exercised.
- **466:** `hook/provider/handoff.rs` bounds Stop contention to one second
  inside the original clock. Exact Ready server, engine, generation, adjacent
  turn and same marker inode. Conflict and fresh displacement evidence, not
  death, rejected stderr or ordinary unlock, can publish a one-use notice.
  No following replacements or taking a live offer. Checked process tests
  for prompt, reopened generation, death, rejected output and departure.
- **Independent joined controls:** disposable test copy, unchanged production
  code. `cargo test --locked -p squeal-daemon --features dev-harness --lib
  --test hook_protocol -- review_r5 --test-threads=1`: 3/3 per order after
  exposing three private test helpers to sibling tests. Held actual End,
  admitted and rotated through Busy, released writer and body, moved Main
  via another consumer before idle comparison. Old IDs Conflict, duplicate
  Busy, no premature mark/contact change. First failure accepted, prior-pass
  case cancelled with debt intact. Flipped each pin byte separately: mismatch
  before transfer did not consume it, held lock still excluded contenders,
  obsolete pin after transfer could not take the next grant, no reuse. Third
  control below.
- **467:** `assembly/plan.rs:282–294` retains numbered changes through
  tentative inventory. `writer.rs` and `remote/mod.rs:216–249` distinguish
  fresh wake from retention. Provisional cases covered binding before,
  during and after submission/ack, repeated lists, trusted hit reuse,
  first seed, unchanged dirty restart, manual policy and clean revert with
  or without listing. Revert stays dormant until explicit wake. No sweep
  of baseline misses or spare guest guarantee after binding (457).
- **430 and earlier blockers:** no reopening of the queue/publication or
  activation boundary. Pending inventory is not settlement. Preserve
  matching-key claims through owner retirement, refinement on committed
  inventory and forced work even on a hit. Late Ready intent is not late
  completion. No new host activation. Walk responsiveness does not prove
  cancellation inside a blocked call. List and manual prune still require
  exact live-root evidence with unknown-owner TTL, separate from startup
  pruning. Removed paths are labels, not signal authority. Keep pinned
  Shutdown, drain and exit inside 15 s, no signal fallback. Loaded stable
  writers still block cutover, including the second check before publication;
  cached hooks route after sealing. Channel, version and rollback identity
  checks retained. No prior installed result substituted for new SSH proof.

## 472–474: admission versus disappearance

**472.** [The failed observation](../research/beta-7-stats.md) was not
proof of daemon loss. `socket/desk.rs:162–175` allows four unfinished
Stats/Files jobs. The shim at `socket.mjs:116` loses the distinction.
I aligned 20 groups of fresh pinned Stats requests at each width on three
live roots, without retries. Four: 80/80 per Node. Five: 80 successes and
20 Busy on 22, 81 and 19 on 26. All successes had the original owner and
pins. Wrong-server and expired Unregister connections closed, wrong
registration returned Conflict (4). All roots still active, no marks,
then three successful stops and marks. Consistent with R4's later intact
registrations, not recovery of its missing reply.

**473/474.** `direct.py af03e530a8 <version>` after consumer disappearance:
one accepted pinned Unregister each, bystander registration unchanged.
Direct RPC wrote no CLI mark. `serial.py` plain and timed `2.996`: four
trios 0/0/0, one middle tag 6 each, all three marks, socket gone, lifetime
free, no Code failure or ambiguity. Timed 22 sent before the cleanup cut;
26 sent at +3.095 s, consumer gone +3.101, release +3.147. Timing alone
does not prove which call waited. The staged sibling cleanup test holds
the actual fence and observes waiting before release.

`service/registry.rs:160–220,395–433` pins exact active identity without
renewal. Only supervisor expiry has a condition variable. Wait off the map
lock, at most one second within the original deadline. Recheck stopping,
time, lifecycle, reservation and pointer under lock. A second reservation
gets no second wait. My simultaneous control let one stop expire at 70 ms
while another waited, then replaced expiry with a foreground change. Busy,
original still active, subsequent stop drained. Staged cases also cover
stale identity, replacement, stranded expiry, shutdown and lost Lint cleanup
after Main removal. `LiveFence` releases on drop, fails closed before
notification on lost ownership. Shutdown wakes without stealing the fence.
Preflight clears only its own foreground reservation. No generic Busy retry.
A lost reply after dispatch is uncertain, not a cancellation acknowledgment.

`lifecycle/stop/checkout.rs:139–161` calls `retire_nonblocking` under
`checkouts.lock`. Native checkout roots under the common `squeal/checkouts`
namespace refuse immediately during expiry, even for explicit `--at` on
that same tree. No timeout or marker heuristic. A Busy reply permits a
read-only check, not an uncertain mutation replay. Verified lock release,
cap overlap/timeout, explicit stop and dead lease controls separately.

## 475/476: the exact loss matters

[R4 installed outage](../research/beta-7-package-r4.md#permanent-outage-and-the-stop-error):
A had bound, B was acquiring. Ten unknown, no title/helper verdict. A's
Unregister was **accepted**, `failed:true`, `cleanupFailed:false`, CLI 1.
A retired, same B registration, owner failures 1. Not 473's Busy. Releases
returned 0, B stopped 0, owner exited. Retained g2 metadata did not prove
a live lease. Saved edits and zero results do not prove later execution.
The exact failing teardown operation there remains unknown.

I repeated [475](../research/beta-7-offline-stop.md) outside the checkout
with `python3 probes/probe.py <rust|ts> <mode> <version>` and inspected
actual CLI exits, listed peers, child losses, SQLite and hashed worktree
mark paths. Results identical per Node:

| Scenario | Stop | New `.sqlite.stopped` |
| --- | ---: | --- |
| Rust single-idle, single-edit, mix-idle, mix-edit, mix-vitest, single-up | 0 | `at`, `tree` |
| Stable 0.1.812 TS mix-edit, both peers exited 255 | 0 | `at`, `tree` |
| Rust single-reject, single-break (only on Close) | 1 | absent |
| Rust single-failrelease | 0 | `at`, `tree` |

No new verdict, legacy `daemon-stopped` row or remaining socket in these
20 cases. Independent variants recorded provider exit status, not just a
request. Two prior exits then edit: stop 0, mark, release 0. Prior Vitest
exit plus **other** peer rejection or exit on Close: both stop 1, no mark,
release 0. Healthy peer with provider exit 7: stop 0 with mark, not a
successful release. Same on both Nodes, zero results. The uncapped fake
pool showed no slots before or after; not a positive held-lease control.

`lane/sleep.rs:18–48` permits only a unique idle published session on local
shutdown, no cached close. `connect/pump.rs` records actual child status,
not EOF or message text. `channel.rs:124–138,250–282` binds that evidence to
the first loss **strictly before** shutdown and requires completion from
that pump. No late upgrade of an unknown loss. Tests cover stalled callback,
EOF without status, in-flight work, comparison error, rejection, exit or
timeout on Close, local failure and consumed completion. Direct public
`RemoteHost::close` and shared close remain strict. No provider policy or
verdict change. The synthetic D15 match does not certify the SSH outage.

## Measurements and next inputs

- Retained R2 `112085c2a870` TS stress **startup**, not rerun: wt0 alone,
  revision 0, exit 3 at 600521.53 ms, 200 finished, 200 running, 100 queued.
  Publication near 137 s and first result near 404 s with ongoing samples.
  No peers or Rust stress leg. Failed scorecard, no proof of an incorrect
  answer, dead owner or specific current regression. Only remote bootstrap
  changed under `src` since R2. Decision 45436 covers only the known TS
  six-worktree 300 s broad edit and resulting idle exits, not this startup,
  Rust or any other failure.
- Coordinator owns default paired `@hooks` and `@scheduler`, same full R5
  SHA on both legs, 24 steps, three repetitions, `ref,stress` and
  `size-l,wt-3,load-50`. At the supplied cutoff ref r1 both legs and TS
  size-l r1 reported good. No complete score or verified R5 stress startup
  or wt-3 teardown here. Require correctness, serial stops, owner exit and
  closed stores apart from timing.
- Coordinator reported installed upgrade guard, switch and rollback and
  successful SSH controls (untraced cold r11n and warm r11s). Three cold
  starts tracing A and descendants returned silent 0 in about two seconds.
  Only B registered on r11np, neither on r12 or Fast before intervention.
  No driver timeout. A startup line is not a listing. Cause open. Separate
  from my two registered pre-edit misses. Require fresh exact-SHA gates,
  including real macOS, full CI, installed SSH, managed and measurements.
  No production waiver inferred. Disposable Boat deletion confirmed;
  no raw traces retained.
