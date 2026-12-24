# Delivering one pinned observation (032-110)

Private scratch only. This module reads and renders. It neither owns a hook
loop nor makes a host, engine, lifecycle or settlement call. Use the same
validated scratch, installation command, zone, roots, harness and absolute
deadline throughout. Reserve before projection. Keep the receipt pin `p`
and its matching consumer pin `c` under the same registration. Release the
reservation on an abandoned prepare, including any error below. No open SQL
transaction or registry lock over a wait, engine call or side read.

## Registration

- After a fresh open and ensure, on the **original** generation, call
  `Prepared::registration(tx, &c, harness, &display, inputs, budget)?`
  and revalidate the returned admission in a short Main
  snapshot. This loads 105's retained seed, primer choice and 104's retained
  lines, not current SQL results. A missing record is a miss. A seed is
  historical even if its revision still matches. As in TS `codeAndLintLines`,
  hide only lines explicitly marked `in_progress` at capture. Off, unreadable and
  failed lines are not progress. No substitution inside a diagnostic.
- On a **kept** compact/reload, use `header::at_start(harness, source,
  true, true)`: `Start::Primer` emits `header::primer(harness, display.command)`
  alone, `Start::Keep` emits nothing. Do not prepare a new header or disturb
  the prior debt. On a later prompt/tool first check `delivery::debt(tx, &c,
  harness, handed)?`. `Debt::Repeat` requires releasing the old reservation,
  `lifecycle::Open::Repeat(&c)` with the lifecycle fence, a new enrollment
  and a new reservation. Prepare `registration` against the **new** pin and
  convey the renewal explicitly. Never retarget an old vote. A peek, idle
  poll or Stop does not by itself cause a repeat. One exception (032-545): a
  registration that no hook has shown is told from its record, see the
  [boundary notes](../service/hooks/drive/boundary/NOTES.md).
- `handed` is `None` or the Pi worker's validated, exact `&Generation`.
  `Debt::Suppress` goes through `read` below, with the real owed clear and
  both record deletions held alongside the delta. `Prepared.pi` is `Included`
  for Pi registration, `Cleared` only for an observed absence of debt, `None`
  during suppression. Do not infer clearing from a sent verdict. A negative
  vote on a silent suppression still leaves the header owed.
- For a missing nonquiet main at Stop (032-249), use the **original**
  registration inside `FirstStop::decide`. Only known failures are news.
  Pass `seed.render_first_stop(&display, lines, confirmed, room)` to
  [first admission](../stop_text/NOTES.md#fast-envelope-032-201-249).
  Use the planned side lines and the same visibility filter as owed
  registration. A live driver alone does not confirm the seed. Validate
  the recorded view before attempting to pack it: a later observation can
  itself return `Incomplete`, never permission for a preview. Do not infer
  marks or provenance from clipped text. No primer, debt or vote. Owed
  registration remains strict.

## Delta

1. Acquire `ext: context::External` and 111's whole observation outside SQL.
   Use `hook_registration::sides(ext.policy())?` (114) for the enabled,
   seeded `lifecycle::Sides`. For a live edited tool with uncovered notices,
   get `existing = ext.existing(&scratch, &c, deadline)?` first. Use the
   same observation ms `at` as `ext`, not the original hook entry time.
2. In 111's **one Main snapshot** callback, `from_read` takes the already
   verified `(i.read, i.status)` plus `Some(i.evidence)` and `Some(i.closures)`.
   Both report alternatives and edit warnings borrow that single status.
   For a standalone read without a previous projection:

   ```rust
   // Construct req outside the callback. It outlives the Draft.
   let req = delivery::Request {
       pin: &c, harness, handed, event, edited, existing: existing.as_ref(),
       at, at_revision, display: &display, roots: &roots, sides: &sides,
   };
   // Inside: require c.current(tx)? first. Use 115's adjusted start-scan
   // and gap bound, not a raw registration, no-edit bound or current rev.
   let since = stop_facts::code_seen_up_to(tx, c.key())?;
   delivery::read(tx, &req, &ext, evidence, closures, since)
   // After callback and SQL release:
   let delta = draft.finish(&scratch)?;
   ```

   Types: `Option<&Evidence>`, `Option<&[Option<Vec<JsString>>]>`,
   `Option<squeal_store::repos::Registration>`. `None, None` for the first
   two is an explicit history-only decision, not a retry after a broken read.
   For historical idle selection see [129](HISTORY_WAKE.md).
   Matching files, keys, phase, current classifications,
   check identities, outcomes and durable run evidence matter. Not just a
   count, stamp or readiness. Missing bound means **no recorded bound**.
3. `context::Event::{Tool, Prompt, Stop}` use unrestricted plans. Only Tool
   can be edited. `at_revision` is an optional Stop revision guard. `Peek`
   selects actual PASS -> FAIL only. `Idle` uses the captured idle turn and
   94's `waited_for` at the live keys, with separate missing and null keys.
   `Without` leaves out files that moved since the read (032-584), and
   `Failures` holds the files whose passes the hook has proven (032-607).
   Only a spoken wake retakes idle. Neither restricted plan advances a birth
   mark. Trimming, timeout contact, prompt reset, interruption policy and
   Stop decisions belong to callers, not the renderer.
4. `Draft` retains 102's immutable input and the possible side-only Main
   projection. H's entries borrow that input: its pure planner runs for
   admission in Main and again over the same frozen rows and predicate for
   rendering outside SQL. The latter plan supplies both text and patch.
   There is no second test read, no replan at verdict and no cross-store
   snapshot. Lint then Code have independent read cuts. Only admitted lines
   count as news. Commit-only Stop can carry clean lint but not lone code.
   Test blocks and `why` precede code, lint and the standing reminder. Edit
   warnings come last. `Code.side_notes` and `Lint.side_notes` are title
   words recorded at source for uncounted news, not parsed from output.
5. A missing side has no patch. `Delta.missing` records it alongside any
   independent report. Do not infer passing or an uncluttered Stop from that
   result. Missing with no report is an error, not silence. For Stop use
   `delta.status` with 115, `delivery::status(&delta.status, &display)?`
   for the fallback, H `header::{known_failures_reason, full_suite_reason}`
   for remedies. Handle `delta.forget_rest` separately. Blocking policy is
   not a delivery side read.

## Submission and limits

- Recheck engine evidence after projection, route, server, registration,
  generation, turn, deadline, policy and any path/coverage evidence before
  offer or immediate submission. Reject torn or over-budget attempts. Apply
  the separate wire and host limits to the **whole** wrapped answer. Do not
  clip it. No inference from output text for charging, denial or Pi state.
- `Prepared { text, vote, pi, bundle }`: when `vote`, even with `text: None`,
  `book.offer(lease, bundle)?`, then `book.verdict(&p, &report, accepted,
  actual_ms, deadline)` on the host verdict. Nest silent effects under a held
  outer report too. Compare generation, prior consumer view, mark and told
  slots, and each side's own prior. **Do not** guard today's test results at
  a held verdict: a recovery after display must remain owed. Negative vote,
  abandonment and expiry do not pay debt. No replay on ambiguity.
- Standalone silence only: `book.silent(lease, bundle, actual_ms, deadline,
  check)`. Require `delta.guard.revalidate(tx)?` plus 111's transaction-local
  checks and the same adjusted bound, budget and decision-specific guards
  before immediate writes. The guard covers the Main test evidence, not the
  live engine, clock, files or independent side stores. Keep `Settled.pin`
  (an idle takeover rotates it), check Code and Lint results independently.
- 102's 8,192 files, 16,384 checks/view entries and 8 MiB charged read,
  105's retained seed and 103's 2 MiB held admission limits still apply.
  Loader paths have an additional 8 MiB budget including per-path charge.
  Unknown/unkeyed closures do not prove zero loaders. Inputs must be bounded
  upstream too, particularly seeded side rows. These are not RSS limits.
- `tests/delivery*` uses synthetic scratch, real local result witnesses,
  lifecycle, writers and receipts. No service, 111/114/115 binding, actual
  host or producer parity proof here. Side producers and launcher comparisons
  follow in Waves 9 and 10. No live stores or public path.

## Strict report admission (032-124)

- Use H `news::render_complete` only on the spoken path. Here `None` is
  refusal. `Warning::append_spoken` must not turn it into a warning alone.
  For registration use `context::Registration::render_complete` inside
  `header::with_tail`. For first Stop see Registration above. H checks the
  uncut head, blocks or overflow disclosure, and tail before accepting.
  The plain renderers still reproduce TS text, not authority to settle.
- Price in UTF-16 units. Reserve the primer or warning first. Keep the TS
  400-unit reserve before non-final blocks. Exactly 10,000 is allowed.
  Example: 21 failures plus Code and Lint fit at 9,999 and 10,000. One
  more unit switches to `Not shown` (9,640). Stop adds 96 units of known
  status in this fixture **after** `formatDelta`, without a second cap.
  The separate D9 1 MiB success and shell context limits still apply
  (Codex 8,000, Antigravity 10,000, no such cap for Claude Code). A fit
  here does not prove a wrapped answer fits or a host accepted it.
- A complete `Not shown` count and remedy cover omitted checks. The
  40-failure fixture shows 20 individually and discloses 20 more. A
  positive receipt pays the 40 views and both sides. In the 21-failure
  case a negative receipt leaves the same report owed. No partial patch.
- **Non-prose differences:** TS can cut the `status` remedy at 10,000
  while leaving `why` intact. TS also returns an uncut 10,001-unit
  registration with no failures. H reproduces those texts. D refuses both
  before offer: no charge for a clipped disclosure or an over-budget
  retained line. Release the reservation and keep the debt. Neither case
  is a D15 wording exception.

`tests/report_limit*` compares synthetic scratch projections with production
TS formatters, not a live host. After `pnpm install --frozen-lockfile` at
root, from `rust/` run `SQUEAL_NODE=/absolute/path/to/node ~/.cargo/bin/cargo
test --locked -j 2 -p squeal-daemon --test report_limit -- --include-ignored`
with Node 22.19.0 and 26.13.0. Only the TS oracle requires Node and `tsx`.
