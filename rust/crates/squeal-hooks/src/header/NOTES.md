# 032-93: hook registration and context

Pure, private `squeal_hooks::header` API. Integrate 86's H manifest and
lock (`42cf1eee1443b0c6826199bedad6bf9f86cdab08`) first. No database,
filesystem, launcher, engine, subscriber write or receipt here. These are
server projections, **not** JSON fields to accept from a hook client.

## Assembly calls

1. `at_start(harness, source, main, registered)` assumes a usable store.
   `Start::Keep` says nothing. `Primer` says only `primer(harness, command)`
   and owes no registration. `Register` supplies sweep, `atStart` and the
   ordinary `owesText.primer` bit. Sweep the other session consumers only.
   For an explicitly unprimed run use `owes_primer(harness, resumed,
   unprimed_run)`; for a replay use the **recorded** bit. Missing store,
   root routing, ensure (also after registration error), `startingSince`,
   generation, handover and replay are lifecycle/assembly responsibilities.
2. `Header::decode(&projected_status_header, fresh)` consumes the TS
   `StatusHeader` fields used here. Pass the actual listing bit, revision,
   counts, tiers, daemon, installs and slots from one pinned projection.
   Paths are relative JS strings in first-change order since the last
   told revision, with the newest ignored/installed-lockfile facts. Resolve
   path ids in the projection, not in this renderer. `fresh` means rechecked
   keys, outcomes and withdrawals, even when the revision did not move.
   False rejects current counts and current failures, own/edit claims and
   late/caught-up notices. Supply historical failures as pending/stale, not
   current. `RenderError` propagates time errors or missing proof. Never
   promote history or infer a pass from absence. Use `Display { command,
   zone }` with the installed command (already shell-spelled) and explicit
   local zone. `now`, timestamps and durations are milliseconds.
3. For registration use `Failure::decode` in delivery order, including
   recorded facts and trusted changed imports, then
   `with_tail(harness, command, bit, |max| registration.render(&display, max))`.
   To clear debt use `render_complete` instead. `RenderError::Incomplete`
   refuses an over-budget head or clipped disclosure after the bounded
   alternative below (032-124, 032-177).
   `Registration` takes the worktree id and visible code and lint lines
   from the surface owner. Omit counting and linting progress, but keep
   lint off, unreadable or failed even while linting. Supply
   `squeal_text::detail::config::ignored_config_lines` with the explicit
   runtime version. `registration.status(&display)` is Stop with no delta.
   `known_lines(..., true)`, `known_failures_reason` and `full_suite_reason`
   supply Stop text, not policy decisions. Registration proposals:
   `header.registration_mark(spawned_slot)` (pass `{startingSince}` or None),
   `hold_mark(ids)`, `slow_mark()`, `group_mark()`. Null clears. The last
   two are optional encoded strings, not parsed arrays. Revision, counts
   owed, consumer views and registration obligations are assembly's.
4. Supply decided presence, **not** a PID or merely a heartbeat. Apply
   `header.with_told_start(prior_live, at)` to the header view before
   rendering. `header.changes(&display, Boundary { ... })` expects the news
   projection (TS `newsView` with start state), not the status view. Use a
   separate projection if they differ: news reads the told start before
   lock/stop facts, excludes a death under stop and reads quiet/overdue rest
   separately. The producer owns heartbeat/start mark evaluation, slow or
   stopped start, death, handoff, rest and feed facts. Supply the actual
   `short.of`, unique hold ids parallel to `header.holds`, raw prior slots,
   queued/running counts and whether Stop has test transitions. Holds are
   compared only with an engine that answers. The settings are the exception:
   the hook reads them itself, so with `alone`, or while an engine starts,
   their hold is still told and ended, without counts (032-908). `Changes` gates both marks together. `forget_rest`
   is independent housekeeping, even if both changes stay untold.
5. `header.late_notes(prior_slot, delivery, &edits, at, command)` needs the
   latest revision, all own files owed in source order, first edit revision
   and creation time per file, trusted unknown count, and the measured
   timings. Use the maximum of file duration and summed check durations,
   None if absent. Width defaults to 1, part to empty. Pass first starts
   and completed tiers only. `overrunning` is live, past bound and not ended
   for this file. `Delivery::Tool` alone may speak. Use `Failed` for a new
   failure actually delivered on any path, `Other { shown_all }` otherwise
   off the tool boundary. An open notice with no affected files can clear
   silently. `Edits::count(spans)` supplies `News.own`; the producer owns
   re-key tracking, the saw-edit bit, advancing `since` and pruning.
   During a listing there is no such count. `News.open` stands in its place
   (032-1076): "at least N test files that recent edits affect are still to be
   checked". Not "have not run": bytes from before can bring back a result.
6. `header.context(&display, news, full, &changes, headline, notes.line.as_ref())`
   supplies the uncapped delta head. Pass `notes.late` and `notes.caught_up`
   in `News`. Set `full` at Stop. `Headline` carries the optional complete
   test title, side title words, side notes and abbreviated commit label.
   The test title wins, then live, then first hold, then content words.
   The remaining holds precede edit lines. `header.parts(&display, Some(news))`
   exposes `shows_own`; None is full. Do not send a head on its own unless
   a change or another admitted line actually speaks. Test blocks, code/lint
   delta and final delta cap are outside this module.
7. `warning(edited, unavailable, death_told, command, &coverage)` prefers
   Not validated (`editLineView` down fact) over uncovered. `death_told` is
   `header.restarts()` only for a header being shown. Supply existing changed
   paths after the registration gap filter, prior told paths and every
   listed test's trusted closure including itself. No listing, missing proof
   or any unknown closure suppresses the warning. `Warning::append` gives
   the delta its remaining UTF-16 budget. For expected speech use
   `append_spoken` so refusal cannot become a standalone warning.
   Recheck coverage before appending
   `append_uncovered` to the consumer slot.

For `Changes` and `LateNotes`, None keeps the slot, Some(null) clears it.
Only propose the exact displayed snapshot to the appropriate immediate or
held effect group. The writer must fence generation, registration, prior
slot and current evidence. No write on a dropped held report. No new schema,
wire protocol, D15 exception or KNOWN.

## Evidence

`pnpm exec tsx test/contracts/hooks-header/generate.ts` regenerates the
ordered JSONL from production TypeScript on synthetic facts. The targeted
Vitest test detects drift. `cargo test --locked -j 2 -p squeal-hooks --test
header` compares the Rust text/marks and checks proof and hold guards.
These are private projection checks, not a process, launcher or store proof.

## Recorded registration (032-164)

For 163's **verified original** `Some(recorded)`, decode
`RecordedHeader::decode(&recorded.header)?`. Use `slow_mark()` and
`group_mark()` on this view, not on the demoted status. Construct
`RecordedRegistration { header: &h, known: &recorded.known, worktree, now,
code, lint, ignored_config }` with the same seed's worktree id, time,
attributed failures and visible lines. Call `render_complete(display, max)`
inside `with_tail` (or without primer for a missing main at Stop).
`render` also refuses incomplete output. `status(display)` is the uncapped
no-delta head only, not a way to pay registration.

This decoder checks projection shape, listed counts, lane totals and
observation ranges. It cannot verify results, keys, their local witnesses,
the listing or seed generation. The owner must bound and validate those
before rendering, including actual observation revisions (`known_failures`
can substitute the header revision for a missing one). No conversion to a
public `Header`. Legacy demoted seeds cannot recover the distinction: use
the existing historical path. Keep Fresh behind exact same-seed confirmation
and recheck. Do not retry a failed proof with these methods.

**D15 comparison.** TS 0.1.811 `delivery/header.ts` says “run on the files as
they are now” even when down. Here counts describe recorded inputs and the
workspace is explicitly unconfirmed. The tier legend scopes the original
revision-specific TS terms. The same lane figures control ordering, paths,
commands and suppression of all-run groups. A recorded match keeps its
failure count and shows `observedAt` separately from producer provenance.
TS folds unknown validity into its stale count and can say “no results”
beside failures before listing. This form names unknown separately and says
files are not listed, keeping wait/start advice. No change to fresh text,
policy, marks, actions or fixtures. This is a truthfulness distinction for
integration review, not a parity waiver.

`cargo test --locked -j 2 -p squeal-hooks --test recorded_header --test header`
checks the mixed TS vector, original byte comparisons and 155's 21 failures.
At 10,000 UTF-16 units those 21 fit even with a closed 5,000-character
manual group. An actually open name that long cannot fit twice. A smaller
budget may disclose fewer blocks; a clipped disclosure, head or remedy is
`Incomplete`, never payment. Keep ordinary debt on refusal. **Before**
committing a debtless AtStop view, integration must check the complete
report fits or risk losing the only failure speech. This renderer does not
own later shell caps, primer/skill reservation, delivery or acceptance.

## Registration overflow (032-177, D15)

Call `Registration::render_complete(&display, max)` for confirmed or
conservative fields, or `RecordedRegistration::render_complete(&display,
max)` for verified recorded fields. Same types and facts as above. `max`
is remaining UTF-16 room, not bytes or a request to cap after payment.
For Codex, start from 8,000, not the shared 10,000 (Claude). Deduct later
skill, primer, separators, policy and other text exactly once. `with_tail`
reserves the primer and separator from **10,000**; deduct the host difference
and other text from its closure argument too. Neither `with_tail` nor the
renderer knows the later adapter inputs. `Incomplete` means **do not pay**.
The caller still owns first Stop preflight, side admission, final envelope
and votes. No fallback from proof or time errors, no remedy for lost I/O.

[155](../../../../../docs/specifications/032-rust-core/research/wave-7-registration.md)
and [169](../../../../../docs/specifications/032-rust-core/research/wave-7-debtless.md)
measured TS 0.1.811. With the 5,000-unit unrun manual group, TS Claude
keeps `why` but loses the end of the run command and failure detail. Codex
still blocks, with count and cut/status pointer but no `why`. Old H refused
and could lose the action altogether. `tests/header/recorded_limits.rs`
compares the unchanged TS-compatible preview (`Registration::render`) with
admission. `tests/header/overflow.rs` also calibrates 169's 9,978-unit
intact disclosure plus a 53-unit Code line. The over-budget cases now fit
both 8,000 and 10,000 with the full run command, side warnings, FAIL and
`why`. These are projection tests, not new process or action comparisons.

Admit the ordinary complete layout first. Only if it fails, drop redundant
group labels, not groups. Show the name in each exact `run NAME --wait
60000` action. For an idle manual wait, say “waiting for a request” rather
than repeating the bare `run NAME` condition. Keep counts, pending paths,
not-queued distinctions and Stop waits. Preserve active and requested
wording including alternative commands. Never infer a different mark.
Allow only a prefix of whole failure blocks, with the original count by
kind and exact `status` pointer for the remainder. The TS 400-unit reserve
can itself be smaller than that pointer, so try all blocks first, then
reserve a full disclosure. Status alone does not replace a group remedy,
side warning or the first `why`.

TS `collapse.ts`/`format.ts` also cap check names and summaries at 300 and
shared import lines at 1,000. Even a shell-quoted `why` can then carry half
an astral pair. Paid rendering retains these fields whole, so overlong
fields can change the number of blocks shown or force refusal. Preview,
Stop status, ordinary uncapped fields and test vectors are unchanged. This
is not byte parity for overflow or permission to change the host action.

For the exact recorded fixture (revision 7, one matching failure, one
not-run file, `sq`, no sides or primer), the 177 fallback takes
516 units plus the name. Names of 7,484 / 9,484 units fit Codex / Claude;
one more needs 234. Other fields change that cut. 65 open groups fit the
8,000 fixture with ordered commands and disclosed omissions; 500 cannot.
An 8,000-unit first failure path refuses at 8,000 even if the ellipsized
TS prefix would fit. A caller that supplies 10,000 then lets Codex cut to
8,000 still risks loss. These D15 limits need integration review.

## First answer packing (032-234, D15)

[196](../../../../../docs/specifications/032-rust-core/research/wave-7-envelope.md)
joined the recorded fixture with a 156-unit full-suite reason and separator.
At N=7,329 the resulting 8,001 units lost disclosure and `why` through
both TS and Rust Codex caps. At N=7,484 the cap also lost the group action.
Giving 177 the **remaining** 7,844 units instead refused both answers.
These are same-input cap comparisons, not TS generation of recorded prose.

`render_complete` takes the same arguments. After both earlier layouts
refuse, a third keeps the unconfirmed scope on the title, shows partial
counts as a fraction and shares one `status` pointer with the omission
count by kind. No tier legend for unobserved groups alone. Only an entirely
unqueued manual group with no Stop wait gets the short run-and-wait line.
No change to the actual commands, warnings, sides, shown failure blocks,
shared advice, preview or Stop policy. No payment or host decision here.

`tests/header/compact.rs` pins 305 units plus the name for that fixture:
7,329 and 7,484 give 7,790 and 7,945 including policy. The last fit is
7,539, or 7,486 with 196's 53-unit Code cost. Charge actual line lengths
including separators. `tests/shell/registration.rs` also checks standard
scope and an intact Codex block with a quoted launcher and astral text.

**Remaining action gap.** One unit above these new cuts is still
`Incomplete`, not authority to replace any command with a lookup. This is
a layout limit, not a proof that no shorter wording exists. A command
alone larger than the available room, too many distinct actions, or an
indivisible warning or first `why` over budget cannot fit even without
prose. Refuse before payment. A lost block or continue remains a separate
D15 decision, not a wording exception.
