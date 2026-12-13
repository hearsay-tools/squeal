# Stop report text (032-126)

Pure formatting for 119 (fast) and 120 (waiting). `J` below is
`squeal_json::JsString`. `Result` is `rusqlite::Result`, as for
`delivery::status`. No SQL, host, policy decision, mutation or vote here.

## Call order

* Use one paired 122 observation. Keep its `stop_facts::Facts` and
  `context::Status`, and the `squeal_hooks::header::Display` for the same
  root. Supply the **same already quoted command** to side probes, news and
  display. 115 captures complete code and blocking lint reasons with their
  commands. Use all ordered subjects, not the five visible lines of a delta.
  Recheck the side probes, observation and pin before acting. A revision
  match alone cannot do this (same-revision edits, replacement, side changes).
* For `FastAction::Speak(report)`, `stop_text::fast(&report, &facts, &status,
  &display, news) -> Result<J>`. Pass `Some(&text)` only for admitted Stop
  news (or the admitted first-registration report) and `None` otherwise.
  `report.news` must agree. Reasons mean **block**, otherwise **news**. For
  the third guarded miss use `End::moved()`'s report with its **last decided**
  facts/status and `None`, not another read. Apply count/child flags outside
  the renderer. Don't call for silence. Never charge a report not shown.
* For `SlowAction::TakeTurn(hold)`, **before** the guarded takeover call
  `stop_text::slow(&hold, &facts, &status, &display, &step.untold)
  -> Result<stop_text::Decided>`. `step.untold: Vec<news::CheckId>` comes
  from 122 in `facts.untold_indices()` order in that paired snapshot. Not
  delta order, all failures or a second acquisition. Keep the owned decision
  only on successful takeover and hold count. Then prepare news restricted
  to the decided revision, never advance its receipt on a miss.
  `decided.finish(Some((news_revision_i64, &text))) -> J` substitutes admitted
  same-revision news for the fallback. `finish(None)` keeps the decision's
  own reason and status if delivery failed or had no text. Different revisions
  or empty text also retain the fallback. Neither case authorizes settling
  discarded news. No caller-supplied replacement status.

## Limits and D15

* TS `stop.ts` and Rust put reasons first, then a blank line and **one** news
  or status body. A requested-stop notice goes after news alone, or before
  the blank line on a block. An outage alone adds no such line. Waiting Stop
  has no extra stopped line (`stop-slow.ts`), including when a found failure
  still holds. Fast open files omit the listing sentence; waited open files
  add it after any pending-before sentence. Refinement alone names all
  required test groups. Reasons show ten names then a count. Keep the JS
  wait rounding and UTF-16 units. No prose or command exception requested.
* TS takes a further read for `stoppedText`; Rust uses the Stop decision's
  captured evidence, never appending a younger revision to an older decision.
  TS uses `news ?? statusText(...)` for a waiting block. Rust captures the
  fallback eagerly so a lost later delivery cannot erase an accepted hold.
  On missing evidence for a named reason, inconsistent revision, unavailable
  sides or a refused status, fail preparation, not a clean answer. Tests cover
  stopped vs down, mismatches and late delivery. No claim of atomic snapshots.
* `delivery::status` and prepared news retain their own limits. Drivers
  still check transport and own the exact shown effects. No launcher
  benchmark before Wave 10.

## Fast envelope (032-201)

* For **first** Stop `Speak`, call `stop_text::admit_fast(harness, &report,
  &facts, &status, &display, |room| ...) -> Result<squeal_hooks::Answer>`
  in the guarded Main preview. Set `registration_failures` from the original
  seed. The closure runs once only for `report.news`, with positive UTF-16
  room. Call that seed's `render_complete` with the same display, visible
  Code and Lint lines, and `room`. No primer or skill. A policy-only block
  uses paired status. Encode the exact reply with this pin before commit.
  Propagate refusal to roll back. Return that answer, never a second render.
  This is the preview seam, **not** wiring into the old post-open reader.
* `fast` is still text only. Fast `Driver::reply` and `admit_fast` share
  `fast_answer` before offering a delta or counting, including a third
  revision miss. Keep the whole ordered policy, last-hold commands and
  notice. Reject instead of clipping. Match H `shell/output.rs` on Codex
  (8,000) and Antigravity (10,000), including its paragraph-break handling.
  Claude has no shell cut; Pi/OpenCode have no shell. The registration
  body itself still has the shared 10,000 limit. Claude news is context,
  policy is block. A suppressed Codex child still has its silent vote.
* **Unresolved D15:** [196](../../../../../docs/specifications/032-rust-core/research/wave-7-envelope.md)
  found TS 0.1.811 and the Rust shell both cut the 8,001-unit Codex reason
  and lose `sq why` after a successful exchange. At 8,000 both preserve it.
  Rust admission now refuses the larger report, which can lose a block or
  continuation. No equivalent lookup is approved. Never pay an omitted
  remedy. `tests/stop_text/envelope.rs` checks the shell and D9 bytes,
  including a non-BMP manual name and both sides. `--lib fast::live::envelope::`
  with `--features daemon-allocator -- --include-ignored --test-threads=1`
  exercises registered holds, refusal and both votes. No first-open
  rollback, host write, or cross-store atomicity proof in this row.

## Focused proof

From `rust/`, use `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon`
with `--lib stop_text::` and separately `--test stop_text -- --include-ignored`.
The latter needs `pnpm install --frozen-lockfile` at the repository root and
`SQUEAL_NODE` set to an absolute Node path. Run with 22.19.0 and 26.13.0.
`tests/stop_text/oracle.rs` compares five complete reports against TS
`stepReason`, `fullSuiteReason`, `statusText`, `lintFindingsReason` and
`withLastHold` on the same synthetic inputs. Includes a lone surrogate,
quoted command, 1,250 ms, a sixth lint failure and both bodies. The header
and admitted news are inputs, not an independent proof of their producers.

## Recorded Stop (032-152)

`fast`, `slow` and `Decided::finish` keep the call order and signatures above.
`Mode::RecordedStop(env)` with `Plan::Facts` or `Plan::Both(News { event:
Event::Stop, .. })` supplies `Facts.recorded`. A match is against recorded
keys, not a check of the workspace. A same-key retry can leave the file
pending but its checks matched. Report checks excluding setup, their file-level
subset and listed files separately. The waited failure join uses untold state
indices, class and check identity, not display names. Missing observation
revisions stay unknown. Fresh text still uses the original header and reasons.

### Delivery integration still needed

Only for a recorded Stop delta, pass the paired `r: &stop_facts::Recorded`
from `facts.recorded.as_ref()` into `delivery/render.rs::delta`. With `s =
&d.status`, use both substitutions **before** admission:

```rust
// Same Headline, notice and change inputs as the normal context call.
let head = stop_text::recorded_header(s)?
    .context(req.display, d.news(), true, &d.changes, headline, d.notice.as_ref())
    .map_err(invalid)?;
// Keep the normal delta rendering. Replace header::known_lines at the end:
let lines = stop_text::recorded_lines(r, s, req.display)?;
text = js![text, "\n", js::join(&lines, "\n")];
```

`recorded_header(&Status) -> Result<header::Header>` uses raw presence before
consumer start grace, preserves delivery's install evidence and defers counts
and tiers to `recorded_lines(&Recorded, &Status, &Display) -> Result<Vec<J>>`.
Do not use the display header to plan marks or effects. For later news after
takeover use a new paired `Plan::Both` restricted to the decided revision,
not `Plan::News` or old facts with a new status. Keep the original `Decided`.
Admitted news is opaque. Never strip its lines or settle discarded news.
`tests/stop_text/recorded.rs` composes both helpers directly on a scratch
projection and exercises same-revision substitution and fallback. This does
not wire the driver, registration, other news or historical seed marks.
Without integration the ordinary delta can still append `Known failures: 0`.

### Unresolved D15 differences from TS 0.1.811

* With retained validity while down, TS `currentFilesText` says `2 test files
  are current (run on the files as they are now).` History demotion instead
  gives zero known failures and can count matches as not run. Neither proves
  the disk after an unwatched edit. Rust says `Recorded at revision 2;
  workspace not verified.` and `Listed test files: 2 matched`, with listed
  and pending tier counts instead of a demoted not-run count.
* TS `requiredFailuresReason` says `the later group ran at revision 2` for a
  failure observed at 1. Rust says `Recorded for the later group at revision
  2: 1 matched failure: [app] a > red0 (failed at revision 1).` Keep policy
  order, subjects, last hold and quoted commands. A remembered start must not
  override raw requested-stop evidence in this report.
* Awaiting installation, TS `fullSuiteReason` denies completion at 2 then
  names 2 as last completed. Rust explains why it cannot count, preserves
  that completion and gives the install and checkpoint commands.
* `tests/stop_text/oracle.rs` pins TS observations and compares the required
  subjects and remedies. `recorded.rs` covers checkpoint, grace, withdrawal,
  mixed classes, retries and limits. These are private wording choices, not
  approval for a parity exception. Show ten names per reason group, five
  across the recorded tail (300 UTF-16 units per name before observation).
  The recorded tail and whole fallback are outside the 10,000-unit delta
  budget (032-250). Keep attribution and uncertainty in full through wire
  admission. Reject malformed evidence. The driver owns the 1 MiB encoded
  reply check and revalidation. Only the shell applies the host cut.
