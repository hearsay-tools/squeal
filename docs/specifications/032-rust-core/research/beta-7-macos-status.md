# 032-477: six relay failures and a separate direct wait

**Keep beta.7 blocked.** Seek approval for a test-only relay correction and
separate evidence on the direct wait. No change to a verdict, deadline,
call bound or CI gate follows from these results.

[Candidate 5](../tasks/beta-7.md#candidate-5-rust-failure), 2026-12-22:
`af03e530a81309ec097472d2398f80ad228f7e0d` throughout unless noted.
[macOS job 157255455927](https://github.com/hearsay-tools/squeal/actions/runs/50940606657/job/157255455927),
supplied test order and lines 1490–1574, 1603–1613. No CI rerun. Paths
below start at `rust/crates/`, with `T = squeal-cli/tests/status_wait`,
`C = squeal-cli/src/status_wait`, `D = squeal-daemon/src`.

| Question | Finding at this stamp | Evidence |
|---|---|---|
| Did the six test their intended cuts? | No decoded requests. Making accepted streams nonblocking reproduced all six on Linux, without the direct failure. | verified by experiment |
| Did `/tmp` bypass the relay? | Neither Linux layout bypassed the relay in the successful movement checks. | verified by experiment |
| Does the 100 ms primer establish runner readiness? | No. In a passing run it exited 58 ms before the first gate check. | verified by experiment |
| Was the direct timeout a bad verdict? | Not determined. The retained cut was synchronized but pending. Neither publication nor the last read was timed in CI. | inferred |

## Where the six stop

**Verified by experiment, failed macOS job.** All 13 pacing units passed.
In integration, the three boundary waits reported `no-daemon` at 817, 758
and 826 ms, file running. The three movement waits did so at 822, 900 and
828 ms, file current/pass. All reported result `none`, not a stale pass.
All six call lists were empty. The direct starting-server guard, ordinary
named wait, rekey, long wait, late/short pair and moving-cut pace case
passed. Completion order does not establish serialization or machine load.

**Read in source code.** `T/mod.rs:41–83`, `pace.rs:61–66` and
`movement.rs:16–25` warm up a real clone. Movement also requires a direct
pass within 10 s before inserting the relay. `T/relay.rs:87–130,178–203`
finds a socket under the fixture home, binds its basename in another
canonical runtime and sets the listener nonblocking. Only the measured
child changes `XDG_RUNTIME_DIR` (`T/boundary.rs:35–46`). Both temporary
roots explicitly use `/tmp`, not the caller's `TMPDIR`.

`D/scratch/{live,git,socket}.rs` checks canonical owned directories and
selects a runtime only if the socket path is under 104 bytes. The socket
under `/private/tmp/.tmpXXXXXX/squeal/` with `squeal-<16 hex>.sock` is 59
bytes. The relay uses directory 0700 and socket 0600. A missing upstream
pathname or failed bind would panic before the observed assertions. That
does not prove a successful upstream connection. The parent drained stdout and stderr
with `wait_with_output` and parsed JSON (`T/pace.rs:48–55`).
`C/mod.rs:312–330` records elapsed time before
`report.rs` writes the result. A blocked final print cannot explain either
the empty request log or the recorded wait.

**Read in source code.** `C/live.rs:21–80` discovers by ping, then Stats
for the registration. It retries at 40 ms within 750 ms, capped by the
wait. `WouldBlock` (including Starting) renews that window up to the
original deadline. `D/socket/client.rs` reads a greeting before sending
on each connection. Ping sends no request. The product polls nonblocking
I/O (`D/socket/{sys,transport}.rs`). The relay instead assumes blocking
`read_exact`, discards errors as `None`, and logs only after reading a
request (`T/relay.rs:196–203,221–295`). No log does **not** mean no accept.
Failed discovery plus a non-live fallback snapshot yields `no-daemon`
(`C/mod.rs:241–255`), not proof the upstream process died.

## Controlled contrast

**Verified by experiment, Linux x64.** Disposable Boat, isolated HOME,
XDG and temp. Staged `git archive` with `GIT_NO_REPLACE_OBJECTS=1`, matching
checkout host, Rust 1.100.1, binary `0.2.0-beta.7`. No source changes. Sandbox deleted.
Built in `rust/` with `CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0`:

```sh
cargo test --locked --features squeal-daemon/dev-harness -p squeal-cli --test cli --no-run -j 4
# B is the resulting cli test executable.
"$B" status_wait::boundary:: status_wait::movement:: \
  status_wait::pace::a_result_in_the_last_second_settles_the_wait --test-threads=2
```

| Node | Real `/tmp` | `/tmp` symlink to `/private/tmp` in isolated chroot |
|---|---|---|
| 22.19.0 | 7/7 | 7/7 |
| 26.13.0 | 7/7 | 7/7 |

On 22.19.0, real path, repeated with a throwaway `accept4` interposer
only in the test process. It added `SOCK_NONBLOCK` if the listener had
`O_NONBLOCK`; fixture commands clear their environment. Six failed at
755–756 ms with empty timelines and `no-daemon`; direct pace passed.
A separate `strace -f -ttt` of the expensive-refresh case showed the CLI
connect to the relay, then the relay connect to the real socket. On the
Stats connection the relay's four-byte header read returned `EAGAIN`.
It shut down upstream writes before forwarding the greeting. The CLI then
sent tag 7 and got `ECONNRESET`. No delayed Status or moved proof yet.

**Inferred.** This is a sufficient cause and the leading Darwin explanation,
not an observation of the Darwin descriptor. Compare the BSD precedent
`6ec02bcad9`, `squeal-cli/tests/transfer/daemon.rs:27–28`. Smallest seam:
record accepted flags and first I/O error by stage, set the accepted stream
blocking before cloning it, leave the listener nonblocking. Confirm Stats
and a complete request/reply through the relay, distinguishing normal
ping EOF. Keep the 70 ms delay, movement, two-checkpoint freshness, pass
counts and all timing assertions. Require actual macOS evidence.

## Direct pace: release is not publication

**Read in source code and compared with prior inputs.** `git diff --exit-code`
from each of `529546820a` and `4cee595766` to this stamp returned 0 for
`T`, `C`, `squeal-cli/tests/daemon/mod.rs`, `D/{scratch,socket}` and
`.github/workflows/rust.yml`. Neither earlier macOS failure establishes an
integration pass: [Clippy](../tasks/beta-7.md#459-portable-policy-refusal-fixture)
and [CLI units](../tasks/beta-7.md#468-recorded-store-on-macos) failed first.
[Beta.5 R5](../reviews/beta-5-fixes-r5.md#s1-make-the-timing-fixtures-discriminate-under-load)
`ac13586755` used the same nonce, gate and 100/1950/2500 ms schedule but
reported **current/unsynced** at 2503 ms. The pacing code changed in
`c77d15af04`. Here line 1572 shows **alive, timeout/pending, running** at
2584 ms. `C/named.rs:116–124` checks unsynced before pending, so the
returned pass had synchronized. The heartbeat is the engine's last
observation, not a read timestamp (`D/service/mod.rs:218–234`).

**Verified by experiment.** `T/pace.rs:14–65,99–111` uses no relay. The
primer checks exit 3 and parses JSON, not runner entry. In a separate
traced Node 22 run, relative to exec of the 2500 ms wait, primer exit was
at −1 ms, first `../release` access at +57 ms, file creation at +1950 ms,
first successful access at +1967 ms and CLI exit 0 at +2124 ms. These are
traced Linux observations, not the child's actual deadline. The boundary
observer's `None` is also inconclusive. It looks for a higher pass count
at 5 ms intervals, not a particular key (`T/boundary.rs:48–97`). The
three releases were at 1401, 1870 and 1956 ms on the relay clock. The
child waits were much shorter, but start on a different clock origin.
The parent can collect a finished child immediately after release, before
publication. Direct pace has no such observer.

**Inferred, open on macOS.** The parent aims for 1950 ms after spawn, not
a measured 550 ms publication window. The runner polls every 20 ms with a
30 s escape. `C/mod.rs:90–103,194–233,274–330` starts its own deadline,
checks the cut and may retain the prior pass. `C/pace.rs` uses a one-second
period, one bounded moved-cut recheck, a 30 ms tail and a 10 ms minimum
wake budget. A late wake can keep an earlier pending answer. Elapsed time
alone does not date that pass or prove a missed result.

First timestamp runner entry, actual release and consumption outside the
watched root. Bracket the **new key's** committed pass with last-negative
and first-positive read-only observations, continuing past child exit.
Preserve the direct invocation. Correlate with child start/deadline, last
selection, before/proof, planned and actual wake and retained pass; request
separate approval if child instrumentation is needed. A negative read after
deadline points to late publication. A positive read with a whole pass left
but no later read points to pacing; a read spanning publication needs a
fresh matching proof. A bracket crossing the deadline settles neither.
Keep exit 0, settled/pass and the 3 s outer bound. No blanket retry.
