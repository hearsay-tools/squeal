# Beta.7: silent Stop without End (032-463)

**Hold for a live Slow entry control.** The installed Fast hook received
Busy, not a successful silent decision. No idle scope was saved. The
waiter kept polling the original owner. Neither waiter repair supplies
that missing turn end.

## Answers (2026-12-21)

| Question | Finding | Evidence |
|---|---|---|
| Did the driver send Stop? | Yes. Both misses sent an unguarded, inactive main Claude Stop for A. `p7` lost Preflight. `f3` got a stamp but lost Admit. Both received replies. | verified by experiment, installed R3 |
| Did End commit? | No durable End observed. `p7` never sent Fast Admit. `f3` never got an Answer. Neither acquired a saved title. Silence on both output streams did not establish success. | verified by experiment, installed R3 |
| Was the waiter armed? | A's Stop waiter won its lock and got rotating Pending replies, but never had an idle title to select. Not a second owner, a missing test or a daemon replacement. | verified by experiment, installed R3 |
| Which collision fits? | First live Slow compares a stamp under raw clone exclusion. It can reject even unrelated live requester reads before Slow decides it has nothing to do. | inferred, R3 from `p7` and source below |
| Do 460 or 461 cover it? | No. They address a wake observation and a Wait admission during settlement, not Fast entry. | read in source code, `cdeaf1621f`, `ce5a84db58` |

## Installed comparison (verified by experiment)

One disposable `--no-env` Linux x64 Boat. [Workflow 50903736497](https://github.com/hearsay-tools/squeal/actions/runs/50903736497),
`529546820ab91b362ce43aed4ea965ea0bfafab0`, 0.2.0-beta.7, not the repair tree.
`sha256sum -c` passed archive and descriptor. Descriptor commit matched.
`cmp` matched the staged installer to that commit's `install.sh`. SHA-256:

```text
3538395c7e6c1ea567fc0a86ab52a0858f9257e2133072e6934fa4dcf7b043f9  squeal-linux-x64.tar.gz
7b18f04e0bce112919cf42c022ea25ad69beba0911a77ead1fa37e860d115e84  extracted and installed bin/squeal
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  git archive squeal--v0.1.812 plugins/claude-code
62463988d96f5e178e0254c56248fca07a4fceeacd4b82934b0cdeadd286df48  repro-458.tgz
```

Used [458's procedure](beta-7-idle-first.md#installed-comparison-verified-by-experiment),
`bash setup.sh`, `bash scripts/runner 26 setup`, `bash scripts/run NODE LABEL r3|stable --delay SECONDS [--prior]`.
Fresh isolated homes, XDG, temp and linked A/B per case. Long-lived synthetic
attended hosts, installed commands, no remote or real client. Added a pre-Stop
read-only sample, A identity and worktree IDs, and traced all three native
Stop commands (`strace -D -ff -ttt -T`, flock/sendto/recvfrom). Sent all
before awaiting Fast. No extra Stop. Waited 0.45 + 1 s after gate release
before the final named wait and two Read batches. No raw captures retained.

| Node, gated title | Stable `ace84ed8f3`, untraced | R3 client trace | R3 with daemon tracing |
|---|---|---|---|
| 26.13.0, first FAIL, rev 1 `b0da25fd…` | `stablef` idle, wake +363 ms | `f1` idle, wake +291 ms; `f2` wake +296 ms despite Slow Busy | `f3` Fast Admit Busy, no idle |
| 22.19.0, prior PASS, rev 2 `88e819c9…` | `stablep` idle, wake +191 ms | `p1` idle, wake +283 ms | `p6` idle, wake +359 ms; `p7` Fast Preflight Busy, no idle |

Delay 1.48 s for `stablef` and `f1`, 0.72 s otherwise. Wake means exit 2
with title, no batch replay. Stable and `f1`/`p1` saved the matching key;
Fast returned a silent Answer in both native controls. `f4` and `f5` failed
baseline listing before Stop and are excluded, not passes. No rate estimate.

### Two missed ends (verified by experiment, R3)

- **`p7`**, normal SessionStarts. As in `p6`, attached strace to the verified
  fixture daemon only around Stop (one second, open/openat/close/sendto/recvfrom).
  In `p7` only, staggered waiter/Fast/Slow host starts by 0/50/56 ms and used
  `-e inject=open:delay_exit=25ms:when=29` per traced thread. Delay only,
  no error or data substitution. Relative to the pre-Stop sample, daemon
  received A Wait Admit +54 ms, Fast Preflight +89 and Slow Admit +105.
  Wait returned Pending +105. The thread returning Slow's silent Answer
  (+152) opened the Main WAL at +110, +114 and +150. Its second open was
  delayed, fd closed +141. Within that span B Poll and Cancel arrived
  (+116/+119), two Busy replies went out (+118/+121), then Fast received
  Busy +133. No Fast Admit. B's SessionStart waiter exited silently. Fast
  and Slow exited 0 in 134 and 153 ms. This schedule also perturbs other
  server threads. WAL intervals are not direct lock or SQL commit probes.
- **`f3`**, no injected delay. Also traced A SessionStart descendants with
  a store-path filter. A SessionStart hit the driver's 30 s timeout, so this
  is supporting evidence, not a clean startup. Registration was present by
  baseline. Fast got Preflight stamp +54 ms, waiter Pending +60, Fast sent
  Admit +63 with that generation and got Busy +68. Slow Admit spanned
  +43 to +80 and returned a silent Answer. Fast/Slow exited 0 in 69/81 ms.

In each miss A's SessionStart waiter had already exited. The same A main
session, registration time, generation, durable epoch `:1`, serving stamps,
daemon PID/start ticks, engine and wire incarnation persisted across Stop.
The title was running before Stop, after Fast and before release. At each
sample through both Reads the turn was exactly `in-turn` without title.
The full running key matched the failure recorded +136 ms (`p7`) or +378 ms
(`f3`) after release. A still got Pending at +1,317 or +1,900 ms respectively.
No title view at the end sample. `status --wait 60000 src/title.ts` exited 1.
Only A's first Read delivered the failure, leaving one FAIL view. No sibling
report. This establishes a missed idle window, not a waiter lifetime timeout.

## Entry audit and smallest control

**Read in source code, R3**, paths under `rust/crates/squeal-daemon/src`.
`socket/{mod,message/response}.rs`: refusal 0 is Busy. See also
`squeal-hooks/src/shell/mod.rs` for silent faults. `service/hooks/drive/fast/decide.rs`
separates null contact from the later guarded `Write::End`. Preflight alone
cannot do that write. `drive/idle.rs::has_scope` needs an idle obligation;
without one the waiter polls empty. Stable `src/harness/shared/stop.ts:221`
calls `endTurn` before normal silence.

- 263 (`37d27a9623`), `service/hooks.rs:249`: live requester bind, including
  Preflight and Poll. 311 (`9911d55c2c`), `service/hooks/native.rs:196`:
  live Admit prior comparison. Both take `Owner::live_requester`, which
  serializes reads before one `exclusive` attempt (`lifecycle/mod.rs:73-116`).
- First live Slow returns early at `native.rs:208`. Its second read,
  `drive/slow/admission.rs:28`, takes `exclusive` directly. This precedes
  the policy check even with no required groups. No RecordWait needed here.
  No other equivalent live-engine entry bypass found. Direct exclusions in
  history, recorded Fast, JS history and private paths are not live entry;
  `observations::record`, legacy changes, open and departure involve writes.
- 460 changes `drive/idle/wake.rs` after claim. Provisional 461 retains
  serialized bind and prior comparison in `engine_event` and `compare_for_entry`.
  `native/admission.rs` can park Wait on a receipt writer, not a lifecycle
  refusal. Neither changes Slow's stamp read.

**Recommendation (inferred, R3).** Test just that read under the existing
live requester rule. In `tests/service/pin_entry.rs`, obtain a Fast stamp,
bind unguarded Slow with no required groups, then arm `PIN_ENTER` **after
bind** inside Slow's exclusion before SQL. Race real Fast Admit and observe
`PIN_WAIT` versus immediate Busy. Release on either outcome. Require Fast
silent Answer, durable idle key and one voted wake. Reverse the read order;
retain deadline, replacement and actual mutation refusals. Keep policy,
RecordWait and End outside the read gate. Do not retry an uncertain effect.

**Open:** the exact losing line in `f3` and the earlier debug `tr4` and
`p22green` is not determined. `p7` supports the clone-wide collision but
does not identify a Rust stack frame. Confirm with the deterministic cut.
[012 CC3](../../012-claude-code-adapter/spec.md#cc3-idle-waiter) requires
the saved scope. [032 D15](../spec.md#d15-which-differences-matter-2026-12-13)
allows delay across replacement only. Neither installed miss had one.
