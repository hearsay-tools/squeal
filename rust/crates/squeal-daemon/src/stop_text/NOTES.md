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
* No independent clipping or admission. `delivery::status` and prepared news
  retain their own limits. The combined report can be longer. Drivers must
  still check transport and harness limits and own the exact shown effects.
  These checks don't exercise real wire delivery, clocks, extension hosts,
  concurrent authority or Wave 9 production. No launcher benchmark before 10.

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
