# 032-1154: when the store runs out of space

The next native hook picked up the edit made while the disk was full, even
on beta.250. Without hooks, use `squeal start` or `squeal run --all`. An
edit alone woke stable but not native. Freeing space alone did not get a
new result on either within six seconds. This is narrower than needing a
manual restart in every session (1131, R2-N1).

## Evidence

GitHub Actions 52579108617, probe `a9bc3c2139`, Ubuntu 24.04, Node 26.13.0.
One fresh clone per cell and failure point. A 64 MiB tmpfs held the checkout,
store, home and temporary files. One node:test file passed first, with
`baseline.onStart` set to `lookup-only`. Fill to zero free bytes, then:

- **Edit**: change the file in place, keeping its size.
- **Result**: release a running test that had started before the fill.

Read `status --notes` and `ps`, write a failing edit while still out of space,
then free space and try one action. Recovery required both execution of the
latest test body (marker outside tmpfs) and a failure at the current stored
key. Pairs are **edit / result**, milliseconds from freeing space to seeing
both, including command time. `no` means neither trial recovered within six
seconds, not proof it never would. One trial each, not a latency benchmark.

| After freeing space | Stable 0.1.812 | Beta.250 | Native `f05b232b66` |
| --- | --- | --- | --- |
| Nothing | no | no | no |
| Another edit | 302 / 304 | not tested | no |
| PostToolUse | invalid probe | 337 / 1026 | 445 / 1125 |
| SessionStart | invalid probe | not tested | 454 / 1129 |
| `status` | no | not tested | no |
| `status x.test.mjs --wait=3500` | 3665 / 3670 | not tested | no |
| `run --all --wait 3500` | 1282 / 1280 | not tested | 356 / 1046 |
| `start` | no | not tested | 374 / 1050 |

The named wait returned 3 even on stable. The store, not that exit code,
proved recovery. Stable does not have the native `hook` subcommand used in
this probe. Exit 2 there says nothing about its plugin hooks.

Raw `trials` artifact, `250-*-post-0/result.json`: both PostToolUse calls
returned 0 with no text after an earlier SessionStart registered revision 0.
The edit trial moved from `f7c55ca` (pass) to `66565fb` (fail, revision 1).
The result trial moved from `535f1f9` (running, no outcome) to `9573f42`
(fail, revision 2). Both recorded `latest` twice and ended with no pending
flag. Both `after` reports showed `x.test.mjs > disk` failing with `latest
edit`. The original process survived the former and exited 1 in the latter.

## What ended

Stable logged a full database or disk but kept serving. In the control it
still showed a current pass after the edit, or an unfinished run after the
result. Native status said no daemon was validating this worktree, without
naming the disk. In the edit case the clone process still lived. In the
result case the store still said `running` and the clone process exited 1
with `quarantined registration`.

Source at `f05b232b66`, relative to `rust/crates/squeal-daemon/src/`:

- `writer/transaction.rs:202`: SQLite already rolled back. Explicit rollback
  failed with `cannot rollback - no transaction is active`. The combined
  error is ambiguous, not a busy retry. The native debug log confirms it.
- `journal/queue.rs:82-87` returns non-busy failures. The drive loop
  propagates them (`registration/drive.rs:188`). `registration/mod.rs:321-353`
  stops the mailbox, retires the journal and fences writes even on failure.
- Retirement itself needs writes (`journal/mod.rs:511-528`). With a running
  claim, even clearing it requires a write (`registration/drive/claims.rs:68-80`).
  An error retiring the handle or fencing the book quarantines the registration
  and fails the service (`service/supervise.rs:190-203`, `service/mod.rs:614`).
  The log proves quarantine, not which individual cleanup write failed.

## Later repair, NOT TESTED

Preserve SQLite's typed FULL through rollback failure. Never replay an
ambiguous transaction. For this error alone, while the worktree is served,
stop and fence the failed engine, withdraw its observation and report one
sentence over the live status channel. Retry a fresh engine under the same
registration after 1, 2, 4, 8, 16, then 30 seconds, interruptible by stop.
Read the committed store and compare the current files again, including
edits during the wait. Do not retry corruption, other quarantine causes or
watch-limit errors. Prove this first with an injected write failure, then
repeat on a confined filesystem with both supported Node versions. No such
retry shipped with this investigation.
