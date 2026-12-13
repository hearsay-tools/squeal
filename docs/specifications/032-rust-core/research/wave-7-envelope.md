# 032-196: Admit the first Stop, not just its registration

**Preview the whole decision on the original seed before Main can commit.**

All tags refer to [f299509d97, TS 0.1.811](https://github.com/hearsay-tools/squeal/tree/f299509d975e081b5371a2963a28f5a797efe6fb).
D/H = `rust/crates/squeal-{daemon,hooks}/src`, F = D `service/hooks/drive`.

## What still disappears? [verified by experiment]

Take [169](wave-7-debtless.md)'s missing nonquiet Codex main and
177's exact-fit recorded fixture (H `../tests/{recorded_header,header/overflow}.rs`).
Revision 7, `sq`, `failures(1)` (`x.ts > case0`), one matched file in
`suite`, one not run in a manual group named `w` repeated N times. No
required groups. Enable only `stop.requireFullSuite`, no checkpoint ever.
H `stop::enter` and two `Fast::poll` calls gave `PrepareNews { register:
true }` then `Speak` with registration news, `FullSuite`, no counted hold.
`header::full_suite_reason` plus two LF costs **156 UTF-16 units**.

| N without sides / with Code | Registration at 8,000 | Joined | Actual Codex reason | Lost |
|---|---:|---:|---:|---|
| 7,328 / 7,275 | 7,844 | 8,000 | 8,000 | nothing |
| 7,329 / 7,276 | 7,845 | 8,001 | 7,944 | omission count and `sq why 'x.ts > case0'` |
| 7,484 / 7,431 | 8,000 | 8,156 | 502 | also the manual run command and, when present, `sq code` |

Code adds LF and `Complexity: 0 functions over 20; sq code lists them.`
All six `Reply::Answer` encodings succeeded (8,090–8,247 bytes). `shell::run`
with a memory Port returned 0 and JSON `block`, preserving `sq run --all`.
The cut points to status, not the lost actions. One extra ASCII unit suffices.
Giving `RecordedRegistration::render_complete` **7,844** admitted only
the first pair. It cannot retroactively protect a paid view.

Temporary fixture in `git archive HEAD`, Rust 1.100.1: `~/.cargo/bin/cargo test
--locked -j 2 -p squeal-hooks --test recorded_header envelope_196 -- --nocapture`
(1 passed; first build lacked the `include_str!` contract, supplied unchanged).
Joined the reason and head as D `stop_text/mod.rs::fast` does. `node
$TMPDIR/compare196.mjs` on 22.19.0 and 26.13.0: extracted TS
`src/harness/shared/{text,primer}.ts` full-suite reason and trailing primer,
`codex/output.ts` cap and block. Same prefix and all six JSON outputs
byte-identical for the **same input text**. Not TS registration generation,
a daemon, database, end-to-end hook or broken-pipe test.

## Where is admission? [read in source code]

TS `src/harness/shared/stop.ts::{newsText,decideTurn}` registers in-turn
without text debt, then decides and counts a required hold before output.
D `consumers/lifecycle.rs::open_at_stop` likewise seeds views without debt.
F `fast.rs::register` still adopts before rendering. Even moving that render
into 176's `StopSides::register` would leave F `fast/{decide,output}.rs`
constructing reasons later. `checked` validates exchange, not H
`shell/output.rs::cap`. A refused side job after Main can also prevent
speech: D `lifecycle/sides.rs` commits Main, Code, Lint, then lines in Main.

## Which earlier cut? [inferred]

Prefer a **single guarded preview and commit**, not a second decision after
registration. Restrict to missing nonquiet main. Route all `Open::AtStop`
through this path, not generic `Owner::open`. Proposed internal result:
`AdmittedFirst { opened, reply, immediate }`, no report token.

1. Retain the **original** `Key::absence` through grace and cancellation.
   After winning, obtain fresh engine proof then presence, or explicit
   recorded authority, never downgrade. Resolve policy, display, time and
   any requested bounded HEAD read outside SQL. For `ReadTree`, predict need
   from prospective `take_up` including parked HEAD, then verify the same
   proof in Main. Keep the original clock. Under lifecycle exclusion,
   validate root and identity, revoke and drain. Use `Owner::plan_stop_sides`
   with the same `at`, command and deadline. Its later absence is additional,
   not a substitute for 172 (`consumers/absence.rs`).
2. Extend 176's plans with bounded decision inputs. Evaluate as **after**
   applying those exact seeds, not against empty views. D `stop_facts/side.rs`
   uses `prepare_lint`/`prepare_code`; `surfaces/patch.rs::Patch::read` needs
   a stamp not yet installed. Factor the calculations over the planned records,
   retained marks and producer evidence. Keep open, blocking and untold
   subjects distinct. Recheck side evidence, policy, presence, engine and
   deadline before submission. No SQL or map lock over probes or waits.
3. Inside `plan.register(command, |tx, lines| ...)`, require original
   `absence.current(tx,key)` and Main guards, open once, `capture_at_stop`,
   project paired status/tests and `stop_facts` on this **uncommitted** pin.
   Factor the transaction-local part of `hook_view::Cut::project_with_external`;
   today's outer reader needs a committed pin. Use actual resumed gaps,
   `code_bound`, holds and no-edit proof. Require matching durable keys,
   outcomes, withdrawals and checkpoint. Missing outside evidence or movement:
   roll back, never substitute B for A.
4. Run Fast once through its decision. Keep CurrentFailures, FullSuite,
   Required, Code, Lint order. Budget actual lines including last-hold advice,
   stopped notice before the blank line on blocks or after LF on news alone.
   No primer or skill. Give only remaining units (8k Codex, 10k shared) to
   177 with visible sides and original recorded scope unless confirmed.
   No known failures: no registration speech, check policy-only status or
   guarded silent End instead. Require complete `stop_text::fast`, exact
   action (Claude news context vs policy block, Codex block, Antigravity
   continue), D9 reply and unchanged host text through shared shell logic.
   Extract that pure check: normalized Prepare lacks Claude’s raw event
   name, so verify its wrapper at the caller, not by guessing it in D.
   Refuse before commit on any loss. Carry that reply, not another render.
5. Keep 176's actual destination guards (stamp, marks, all views including
   passes, Code `pass`/`awaited` when applicable). Apply frozen Code then
   Lint, save lines, bind and adopt only this generation. Keep guarded
   immediate hold/End effects before output. Recheck original authority,
   time, turn and evidence through finalization. Broken pipe after admission
   leaves payment intact. Existing held deltas still need votes.

**Partial commits.** Preview protects deterministic overflow, not a crash.
Fence unfinished generations with a private Main marker through finalization,
including restore; quarantine any incomplete prefix, drain on ambiguity,
never replay. That prevents reuse, not loss. If interrupted prefixes must
remain unpaid, stage the immutable seed privately instead, invisible to
all readers through restart. Stage side patches without changing real views
or `awaited`; require guarded activation and recovery for each store before
publishing Main. More machinery, still no cross-store atomicity. Ordinary
`RegistrationOwed` is unsafe: a later prompt can reseed; Stop does not repeat it.

Test rollback before Main (no g, view, side marks or hold), ABA during
planning, failure between each commit and restart, then EPIPE after success.
For the latter, two prompts must not repeat A. Change its fingerprint to B
after planning: A cannot pay B. Offer B once, accept, then quiet.

## Compact alternative and open D15 question

**[verified by experiment]** With the same prefix at N=7,484, this draft
(`NAME` expanded) survived TS block unchanged at 7,921 units:

```text
SQUEAL · registered at revision 7; workspace not confirmed.
1 of 2 test files matched recorded inputs. 1 known failure (1 test; details omitted): `sq status`.
1 manual file not run at revision 7 (not queued). Run and wait: `sq run NAME --wait 60000`.
Full output: sq why 'x.ts > case0'
```

**[inferred]** Try compact wording only after 177 fails, retaining every
applicable side and policy line. At N=8,000 the command alone cannot fit.
Can an unpaid block/continue point to a lookup instead? Preserve action,
counts, uncertainty and intact remedies; `sq checks` lists enabled run commands
in TS (`src/cli/checks-text.ts::groupBlock`), not this Rust CLI. A lookup
is not an equivalent frozen command. Without approved indirection, refuse
before payment. Never clip a name or silently pay a generic warning.
