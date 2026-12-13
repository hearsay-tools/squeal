# 032-245: What an irreducible Fast Stop pays

**Keep 234 first; on unavoidable size loss reproduce TS's two cuts and its original payment.**
Refusing the action is not parity. Neither is guaranteeing an intact remedy TS did not send.

All tags refer to [fe1aa43e42, TS 0.1.811](https://github.com/hearsay-tools/squeal/tree/fe1aa43e42767bcfd9f452bd777a5da561726d5c).
D/H = `rust/crates/squeal-{daemon,hooks}/src`, F = D `service/hooks/drive`.
Lengths are UTF-16 units before compact JSON. This extends [169](wave-7-debtless.md)
and [196](wave-7-envelope.md). It measures hook output, not installed clients' displays.

## What reaches the client? [verified by experiment]

Main, non-active Stop, `waitMs:0,maxHolds:1`, no prior waiting entry, Code off.
Use `test/harness/helpers.ts::squealRepo`, `r.apply(r.fail())` at revision 1,
`src/math.test.ts > math > adds`. Add one manual Vitest group named `w` × 8000,
with its own keyed, unrun `test/0.test.ts`. `readPolicy` kept it. Even
`squeal run NAME --wait 60000` alone exceeds 8000. Hold display constant at
`squeal` (Claude default, injected for X = Codex and A = Antigravity).

| Fast Stop | X block reason | Claude Code | A continue reason |
| --- | --- | --- | --- |
| First failure | 261, exactly below | context 10000 | 10000, same text |
| 100 manual groups instead | 7881, 26 intact run commands then cut | context 10000, 33 intact | 10000, same as Claude |
| First failure, required group, stopped until start | 402, stopped header, counts, cut | context 10200, explicit no-hold suffix after why | 409, like X |
| Stopped, required, no failure, `requireFullSuite:true` | 750, policy, notice, status through counts, cut | block 16856, full status | 757, like X |
| Registered PASS -> FAIL, manual | 145, changed headline, revision, cut | context 10154, why then known failures | 152, like X |
| Registered, required only | 8000, partial policy then cut | block 56661, policy, last hold, status | silent |
| Registered, required and PASS -> FAIL | **identical** to required only | block 50461, policy, last hold, delta | 152, as manual delta |

```text
SQUEAL · registered at revision 1
Revision 1 (changed src/math.ts).
Known failures: 1 (1 test); 1 of 2 test files is current (run on the files as they are now), and `squeal status` counts the rest.
SQUEAL · cut to fit a Codex hook; `squeal status` has the rest.
```

- Before host capping the first body has the label, `squeal run `, 1661 `w`s,
  `...`, blank line and `Full output: squeal why 'src/math.test.ts > math > adds'`.
  Neither FAIL block nor `Not shown` survives even there. The many case used
  `g000` through `g099` each plus 76 `x`s, 100 distinct keyed paths and 100
  open header tiers. Same loss, partial `g033` label and why. X loses why in both.
  Even a visible why need not resolve: two failures named `same` × 90 plus A/B
  gave one 300-unit query ending `...`; `readWhy` returned `found:false`, two
  candidates, both views paid (`src/core/{delivery/collapse,status/why}.ts`).
- Required means `at:stop`. Remove daemon and `markStopped(...,Date.now()+1,null,true)`.
  X and A retain `start`, `stop --until-start`, no restart on edit and results
  as of revision 1, but lose the 200-unit no-hold suffix including LF and why.
  With `r.apply()` instead, no registration news: `run --all` policy and no-hold
  notice naming `test/0.test.ts` and `start` **precede** the blank and status.
  X and A keep those, zero failures, 0 of 2 current, not the group tier.
- Registered: silent PASS Stop before adding the group key, then revision 2.
  X/A manual keep `SQUEAL · 1 check changed (1 test) at revision 2` and the
  changed path, not outcome, identity, failure count, omission disclosure or why.
  X required starts `Squeal policy checks puts the ` plus 7906 `w`s, LF and
  cut line. No ellipsis, run, last hold, status body or change headline.
  A's waiting entry owns required checks (`src/harness/antigravity/traits.ts`).

**Payment is not in the bytes.** `HandOff` + `writeThenCommit` with a failed
write callback: first failures already in-turn, FAIL, no registration owed,
no pending receipt, zero holds. Stopped status also zero. Registered policy
alone already spent one on Claude/X. Delta or combined still PASS, zero,
pending at write. A spent no Fast hold. On X repeat unchanged twice with good
writes: first failures and policy-only silent both times; stopped status repeats;
delta and combined reoffer identical text once, accept FAIL with respectively
zero and one hold, then silent. Do not infer settlement from `block` or cut.

## Can the display command itself exceed 8000? [verified by experiment]

Yes. `src/harness/{codex,antigravity}/command.ts` with an existing disposable
`PLUGIN_DATA/bin/squeal` placeholder: 2119 path bytes including ten components
of 196 apostrophes each. `shellWord` adds 3 per apostrophe plus 2 quotes: 8001.
With just group `tiny` and a failure, shared 10000. X's cut reserves 8059.
JS `slice(0,-59)` counts from the end: **10007** out, partial status ending
`...`, then complete cut/status line, no why. A keeps 10000 including why.
Ordinary `PLUGIN_ROOT=/opt/squeal` fallback gave 74 units and X 397 in the
original long-group case. H Prepare accepted 8000/8001/8192, rejected 8193.
Not a claim about a real plugin installation or running giant group names.

## What can be reused? [read in source code]

1. `src/core/delivery/format.ts::assemble` reserves the end including why,
   400 extra for nonlast blocks. At overflow `text.ts::cap` cuts head plus
   omission notice with `...`, then appends the end. No blocks, no such cut.
   `src/harness/shared/stop.ts::{newsText,decideTurn}` adds the delta failure
   line **after** formatting, orders reasons/notice, uses status without news.
2. Claude `hooks/stop.ts` does not recap. X/A `output.ts::capContext` and H
   `shell/output.rs::{cap,render}` reserve LF and adapter cut/status (no Stop
   skill), slice, retreat to last LF only if index > 0, append cut. A says
   `cut to fit an Antigravity hook`. Apply once, before JSON, not to each part.
3. TS `src/core/daemon/policy-checks.ts` and `squeal-policy/src/checks.rs`
   restrict name syntax, not length (200 is for descriptions). TS
   `src/core/slow/slot-files.ts` embeds names in a path component. Display
   is separate: `squeal-cli/src/hook/fixture.rs::display` and H `codec/request.rs`
   allow 8192 units, not an 8000 bound on either command.

**Replay [verified by experiment].** Per Node, H `header::Registration::render(d,10000)`
matched all 13 standard registration bodies from TS inputs. `news::render(plan,cmd,10000,ctx)`
matched six delta bodies with equivalent transition and header (detail omitted);
`render_complete` returned None. All five X registrations and all many-group
cases gave `Incomplete` in standard and recorded strict forms at host room.
The single group **does** fit 234 at 10000. H shell given the pre-host decision
matched 24 spoken stdout byte strings on both write outcomes, empty stderr,
exit 0, commit/abandon only for held replies. Not a D end-to-end test.

## Narrow boundary [inferred]

- Only for validated Fast Stop size overflow after complete forms fail, use
  the same seed's TS preview at **10000**, not the reduced host room. In F
  `fast/first.rs::First::decide`, D `stop_text/envelope.rs::admit_fast` must
  reach this choice even when the frame alone exhausts room. Keep visible
  lines and confirmation from `delivery/registration.rs::render_visible_complete`,
  real pin, checked `report:None` before effects. No change to owed registration.
  H `header/recorded.rs::RecordedRegistration::render` is strict. A recorded
  preview would need validated `view()` and `Scope::Recorded, Form::Preview`
  in `header/registration.rs::report`. Never promote history or catch all
  `Incomplete`: even a later failure returns it. Fresh bytes prove no historical match.
- D `delivery/render.rs::delta` currently requires complete news; `status` and
  `stop_text/recorded.rs::{fallback,recorded_lines}` bound status/tails at 10000.
  Preserve the observation, side warnings and planned effects. For fitting wire
  replies let H cap the TS frame once instead of `fast_answer` rejecting host
  overflow. Keep F `fast/output.rs::speak`'s held `bundle.count_at_stop` vs
  immediate `Write::CountHold`, encoding and revalidation. No replay on ambiguous
  transport loss. F `slow/report.rs::block` has a separate guard and takeover.
- Assert these bytes and effects in H `../tests/shell.rs::replay`, D
  `../tests/stop_text/envelope.rs` and `../tests/service/fast/envelope.rs`.
  The latter's four overflow refusals (lines 15,28,68,110) conflict for fitting
  wire cases. Preserve invalid/transport rollback, lost-vote and
  `first_paid_loss_is_quiet_twice_then_a_new_fingerprint_needs_a_vote`, H
  `../tests/header/{compact,recorded_limits}.rs` including later-failure rejection.

## Independent limits and open questions

**[verified by experiment]** A hard 8000 ceiling contradicts the quoted-path
result. Double capping is unsafe: 9000 `a`s, 8001-unit display with LF at
index 100, X gave 17000 then 17136. Separately, a 155000-`w` registered
policy-only case gave Claude reason 1085661 (1085700 stdout bytes), X 8000,
both spent one. H encoded ASCII Block lengths 10007 and 56661 but rejected
1085661 as `TooLarge`.

**[read in source code]** D `context/external.rs` checks the policy file at
1 MiB, above this single-name config. `context/seed.rs` separately limits a
serialized registration to 1 MiB. H `lib.rs` and `codec/reply.rs` bound the
**encoded reply** at 1 MiB, before shell projection. **[inferred]** No earlier
policy-file exclusion here; full native evidence admission not established.
The Claude result cannot cross that wire in one reply. Even X's small final
size does not prove its unprojected frame fits. Keep safety bounds; this
parity path covers fitting replies only. Historical and over-wire parity remain unproved.

**Checks [verified by experiment].** Disposable archive, synthetic SQLite,
stub alive daemon, real `runHook`, `runCodexHook`, `runAntigravityHook`.
Node 22.19.0 and 26.13.0 each: `pnpm --config.verify-deps-before-run=false exec vitest run <file> --reporter=verbose --no-color`,
`irreducible245.test.ts` 25 passed, `conflicts245.test.ts` 3 passed. From its
`rust/`: `~/.cargo/bin/cargo test --locked -j 2 -p squeal-hooks --test shell host_limit_245 -- --nocapture`
2 passed, 18 filtered (`host_limit_245`, `host_limit_245_codec`). Probes temporary only.
