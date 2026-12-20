# Beta.5: what the published package proved and what it did not

On 2026-12-20 the operator requested publication before checks completed. The
opt-in tag `squeal--v0.2.0-beta.5` points to `e56310278255`, not any of the
later repairs. Compared with `121af592d029` it changes only the root package
version and `install.sh` version stamp. The stable plugins stayed at `0.1.812`.

## Packaged test

All four builds passed (`50681153032`); the eight published archives and
metadata files matched the staged digests. Documentation drift passed
(`50681906483`). In an isolated Linux x64 sandbox the tagged installer used
the published Linux x64 assets. The test ran `squeal start`, added a task-only
environment variable, registered Antigravity, then edited one Vitest test to
fail intentionally. The on-demand remote used the runner protocol through a
local shell standing in for SSH, not a network connection.

With 2,906 files the cold run stored the failure at revision 1 after 143.6 s,
before any status invocation or manual run. The first PreInvocation delivered
it in 0.4 s. The named test wait returned `current`, `fail`, exit 1 in 470 ms.
That proves delivery for one named file, not completion for all readers of a
source edit.

## Multi-file counterexample

The [paired run](../../../../bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-121af592d029-default-AMD-EPYC/scorecard.md)
compared stable TypeScript against the Rust candidate, not the stamped tag.
The default-profile `@hooks` run stopped after the first `ref` pair. TypeScript
passed. Rust delivered notifications but returned 10 incomplete verdicts in
24 steps. A `core.ts` edit returned exit 3 with 4 current and 496 stale files.
This was not a false pass. Neither `wt-3` nor `stress` ran; no speed conclusion
is justified. The release page warns users to keep testing isolated.

The [pre-change control](../../../../bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5ccbbc7cc169-default-AMD-EPYC/scorecard.md)
ran both arms at `5ccbbc7cc169` on another CPU class. Rust failed the same
steps (3, 4, 5, 7, 10, 12, 15, 18, 19, 23). The TypeScript leg completed
without incorrect verdicts. The scorecard marks the pair incomplete because
the Rust leg failed. The defect thus predates the beta.5 changes. The session
logs show the CLI output; the Rust daemon logs do not survive cell teardown.

## CI and repair boundary

- Release CI `50681158177` failed. It checked the still-stable marketplace
  bundles against the prerelease stamp. Failures included version and package
  assertions, shipped hooks, a container runner listing no file and duplicate
  installer fixture packaging. Do not count this as a green CI run.
- R1 (`121af592d029`) and R2 (`1e069df9e27d`) have separate [first](../reviews/beta-5-fixes-r1.md)
  and [second](../reviews/beta-5-fixes-r2.md) reviews. R2 fixed the synthetic
  successor version. Its Node CI `50682339807` passed, but Rust `50682340007`
  and parity `50682339933` failed. A disappeared engine produced the wrong
  refusal; a large-walk projection encountered `WouldBlock`.
- `768935c3ae` restores the checked-open conflict. `d2f908b9c4` waits for
  baseline settlement and takes the cut after installing the synthetic walk;
  the guard still has to reject a changed tail. The original race was not
  independently reproduced. On this tree the isolated large-walk test passed
  ten times each with Node 26.13.0 and 22.19.0 as primary and the other as peer.
  The three checked-open tests passed, as did `daemon_service` (154 passed,
  12 ignored), daemon Clippy with warnings denied and `cargo fmt --check`.
  These checks do not validate the multi-file wait or change the shipped tag.

## Why R3 is not a release candidate

The native engine can keep readers in its in-memory edit catch-up queue
without writing `queued` in the store. A source wait saw stale rows, nothing
to wait for, and returned exit 3. Adding just the Vitest reproducer to
`82d2b842e8` left 8 of 9 and 8 of 62 readers current. R3 (`5b05b619bff4`)
checked live phases against the stored keys and revision. Both cases passed.

But [R3 review](../reviews/beta-5-fixes-r3.md) found that moving readers
through a run request could start work outside its group's moment. In a
sandbox, after an edit, plain status left a manual node:test reader alone.
The R3 source wait wrote the reader's execution marker and passed in 309 ms.
That regression was in **unreleased R3**, not the published beta.5.

`04bcab9734` replaces both source-reader requests with one queue operation.
At the observed revision the scheduler can reorder fast work still queued
at the observed key. It cannot request a run. A reader left for its group's
moment does not hold a wait or count as a pass. The mixed test now returns
exit 3 without the marker. In isolation the three reader tests and 18 engine
group tests passed on both Node 22.19 and 26.13. The scheduler, engine and
daemon suites, CLI unit and status-wait tests, Rustfmt and Clippy passed.
A moved revision cancels the reorder, so the wait can still time out.

R3 Rust `50686788036`, bundles `50686788001` and private material `50686787990`
passed. Parity `50686787991` passed the new reader checks but failed the
floor-first combined hook envelope assertion (42,476 vs 10,000 UTF-16 units).
Node CI `50686788065` passed Node 24 and 26 and four of six Node 22 shards.
`test/code/pass/staged.test.ts:157` and `test/watcher/change-feed.test.ts:242`
hit 5 s timeouts. Neither `src/` nor `test/` changed from green R2; both
files had current passing Squeal results at revision 37. That does not
establish why CI timed out or substitute for passing exact-candidate CI.

The superseded [R3 first pair](../../../../bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5b05b619bff4-default-AMD-EPYC/SUPERSEDED.md)
matched all break, fix and benign verdicts. The broad edit reached 500/500
current on each side. The generated trend marks the schedule failed because
we stopped before the remaining 16 legs, not because of a wrong verdict.
One repetition with uneven CPU steal supports no timing comparison. This
run does not exercise the subsequent queue-only repair or managed remotes.

The R3 envelope mismatch did not recur in a separate sandbox: 60 isolated
runs, 72 floor-first and 71 dev-first single-CPU runs, and three floor-first
ignored library runs passed. Diagnostic logging showed normal deltas of
32,640 or 16,642 units before trimming to 10,000. The original 42,476-unit
text was not captured. Delays before offers or votes produced request errors,
not the CI assertion. Cause unresolved; no readiness or assertion change.

## R4: reviewed native candidate, not an update to beta.5

[Independent review](../reviews/beta-5-fixes-r4.md) passed on
`6f326fb8652b40d28c030305910078032ebabfff`. The same SHA passed CI
`50690513845` (all six Node 22 shards, Node 24 and 26, export and publish),
Rust `50690513626`, parity `50690513434`, bundles `50690513555` and private
material `50690513657`. The unrelated earlier main nightly failure on
Node 26.15 is tracked as `ci-50607748560` on the repository board.

The Linux x64 build from that bundle run passed automatic failure delivery,
current source waits and recovery over [OpenSSH and command](beta-5-remote-ssh.md)
and [Proxmox LXC and Agent37 EU VM](beta-5-remote-managed.md). The SSH
transport was real but on loopback. Managed guests ran on the providers.
Agent37 required two automatic retries after tunnel HTTP 502s. The first
verdict took 140.5 seconds. Cleanup was confirmed, including the two failed
acquisitions. These are isolated Vitest cases, not guarantees about every
runner, network or installation. They do not change the published package.
