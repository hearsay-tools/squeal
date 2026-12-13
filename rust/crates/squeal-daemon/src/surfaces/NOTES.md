# Seeded side stores (032-89)

Private, trusted D5 scratch only. No path, SQL or database handle from a
client. Use `Writers` and `Scratch` from the lifetime owner, and one stable
worktree id for writer FIFO and all three retirement fences. No producer,
launcher, transport, wait loop or new schema here.

## Calls for assembly

1. Under the lifecycle gate make `Target { consumer, generation }` from
   `squeal_store::repos::Consumer` and 87's `squeal_hooks::Generation`.
   Use the **new** generation for each replacement, including same-ms.
   A real registration, not compact/reload, seeds each enabled side once:
   `writers.writer(StoreKind::Lint).submit(seed_lint(target.clone(), at, command.clone()))`
   and the Code writer with `seed_code(target.clone(), at, complexity,
   command.clone(), not_measured)`. `Complexity { threshold, max_file_bytes }`
   uses integers. `not_measured` lists configured non-recording runner display
   names. Each `Job<String>` returns that side's registration line on commit.
   These are immediate writes, not held news. Order replacements under the
   same authority as main: seed is an authorized replacement, not a vote.
   Never re-seed on a missed header. Retain the committed lines for header
   assembly. Only use a seeded side. Missing/mismatched stamp is an error,
   not a silent or current result. The caller owns enabling a side mid-session.
2. Before any side read finish the main snapshot. Pass `Read { target: &target,
   at, since, boundary, command, blocking }` separately for each side. `at` is
   epoch ms. `since: Option<&squeal_store::repos::Registration>` must include
   the `codeSeenUpTo` start-scan adjustment to `since` and every gap's end.
   No recorded bound: every transition eligible for news, none for blocking
   or changed-file notices. `command` is the explicit UTF-8 display command,
   never executed. Set `blocking` for the relevant policy when probing Stop.
   Do not call for a disabled side, registration-only event or edit peek.
3. `prepare_lint(&scratch, read) -> io::Result<Lint>`, then
   `prepare_code(&scratch, read, complexity, Alongside { lint_news,
   test_entries, loaders }) -> io::Result<Code>`. Each is one read-only
   `writer::snapshot`. Handle errors separately. An unavailable side supplies
   no patch, no block and no passing evidence. Do not lose the other side.
   `lint_news = !lint.lines.is_empty()`, **not** `lint.patch.is_some()`.
   `test_entries` requests the standing code tail, including on waiter news.
   `loaders` is an optional borrowed `HashMap<String, usize>` of test file
   counts by path captured before opening code. Never consult another store
   inside these calls. TS admission (`delivery.ts:325-350`):

   | Boundary | Lint | Code changes |
   |---|---|---|
   | `Tool` | yes | yes |
   | `Stop { ride: true }` (test transition or gated news) | yes | yes |
   | `CommitOnlyStop` (other news only) | yes | if lint speaks |
   | `Stop { ride: false }` | hold a lone clean N to 0 | if lint speaks |
   | `Waiter` | no | no |

   `Code.blocking` is independent of `Code.lines`. `Lint.untold` holds all
   failure entries, not just the first five. `lint.findings_reason(revision,
   |tool| required_group(tool))` takes an `Option<&str>` per tool. Use
   `lint.blocking_reason(command, |tool| required_group(tool).is_none())`
   for ordinary blocking and `.is_some()` for required holds. A required
   blocking reason can hold every required lint group. Otherwise use groups
   of `untold` in order. 94/assembly owns group selection, currentness,
   pending checks, hold budget and turn control. Probe only: drop patches.
4. Render test blocks, `code.lines`, `lint.lines` (`JsString`, including lone
   UTF-16 units), then `code.standing` with test entries. Without test entries,
   side news outside full Stop form can instead need `Tests: N known failures;
   <command> status lists them.` (`format.ts:otherSideLines`, main facts).
   `code.title` then `N lint change(s)` if `lint.changes > 0`. Count actual
   changes with each `.changes`, not line counts. Pass `String` facts only
   when losslessly representable. Apply answer caps before offering a report.
5. Keep each `Option<Patch>` with the exact report (95). A silent standalone
   step can still have a patch (including a clean 0 to 0 summary). Submit
   that immediately, unless nested under a held report. Negative verdict,
   expiry or abandonment: drop, no write. On acceptance under the live
   server/root/registration/consumer submission gate, compare `p.target()`;
   submit `writers.writer(p.side().store()).submit(p.acknowledge())`.
   `p.prior_mark()` borrows the exact TS `seeded` or `lint-told` text.
   The job compares all marks, prior failure views, generation and scratch
   sequence, then applies only the shown diff. It never advances to the
   producer's latest state. `Committed(false)` means superseded. No ticket
   wait under the gate, no replay after ambiguity. Main, code and lint can
   succeed independently. Fence all three before reusing a registration.
6. For each departed or swept consumer, including children in other roots,
   submit `cleanup(side, old_target)` to `side.store()` under lifecycle
   authority. It checks the generation and deletes only that slot, including
   old pass rows. Explicitly supply **all** departures: no inference about
   siblings from a partial live list. Retain code's once-per-session hints
   and standing summary. The extra `dev-surface:` meta row binds the TS
   colon-delimited slot to session, agent, generation and serial. No receipt
   survives restart. Do not assign colliding colon keys to different IDs.

## Evidence and limits

`cargo test --locked -j 2 -p squeal-daemon --test surfaces` uses synthetic
scratch writers. Tests pin lines from `test/code/delivery/{hooks,delivery}`
and `test/lint/surface/{states,race,clean-summary}` scenarios. The concrete
five `no-alert` lines plus overflow, clean config summary, `selectTier` FAIL,
threshold 22 recount and three-measure block match TS `lintLines` and
`codeLines` run directly with the corresponding entry facts on Node 22.19.0
and 26.13.0. No intentional D15 text exception. This is not a continuous
TS drift test, a live hook or proof of Wave 9 production. The code view uses
TS's timestamp and revision rules; lint uses transition ids even when the
producer clock is earlier. Inputs assume well-formed producer records and
stable check ids. Keep prepared effects bounded at admission: displayed
changes cap at five per side, but view sizes, full Stop evidence, warnings
and held diffs depend on fixture size. No cross-store atomicity.

## First main Stop (032-176, assembly pending)

Only for a missing, nonquiet main. In `lifecycle/open.rs` inside the same
`Owner::exclusive`, after canonical root and eligibility checks, revoke and
drain, then use this **instead** of the ordinary Main job and `seed_sides`:

```rust
let plan = self.plan_stop_sides(&key, at, policy, end)?;
let result = plan.register(command, move |tx, lines| {
    // Check the original absence, authority and Stop evidence here too.
    let result = mode.register(tx, &key, None, &seed, forget)?
        .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
    // Admit the original captured header with lines here, or return Err.
    Ok(result)
})?;
timely(end)?;
fence.bind(&result.opened.consumer)?;
```

`surfaces::StopSides<'_>` borrows this owner. Do not retain it outside the
exclusion. The busy flag is a misuse check, not a transferable lease. Pass
`at` from the exact Main seed, the same settled `lifecycle::Sides`, the
original deadline, and the validated display command as `&str`. No external
work in the `Fn(&Transaction, &lifecycle::Lines) -> Sql<Registered<T>>`
callback (`Send + 'static`, as is `T`). The callback gets the unfiltered
lines from `plan.render(command)` with only typed command holes filled.
`hook_registration` must use the same progress visibility, known-failure
condition and renderer as delivery, carry only the admitted result out,
and prevent bypass via generic `Open::AtStop`. No text debt or later seed.
The plan checks absence from planning through Main, not the earlier event's
absence. Do not replace an earlier 172 check with this one.

Planning takes separate Main, Code and Lint snapshots. Disabled sides are
not opened. An empty producer is progress, not absence of the side store.
A damaged/unavailable enabled side refuses. Each side caps producer rows
and prior views separately at 16,384 each, with 8 MiB of text per read
including metadata. These limit copied input, not SQLite aggregate work,
JSON expansion, RSS or stalls. The two typed lines together must encode in
64 KiB. Command, identity and runner-name inputs are separately bounded.
The callback owns the smaller complete UTF-16 output and action limits.

On admission error Main rolls back before either side writes. On commit,
apply only the frozen records to the new generation, Code then Lint. Guard
all marks, exact stamp, and a typed digest of all views including passes.
Code `awaited` also checks the old `awaited` and `pass` before writing.
Later judgments do not enter these seeds. Save the original line record
in Main last. **No cross-store atomicity**: a mismatch or failure after
Main can leave an incomplete prefix. Never bind or replay on error. Use
existing lifecycle quarantine on ambiguous tickets. Restart handling,
whole-response admission, host output and the driver join are not here.
`tests/lifecycle/stop_*` use a synthetic admission callback, not a shell.

### First Stop decision (032-202)

In the lifecycle preparation callback on `plan: &StopSides<'_>`, finish
external checks, then `let evidence = plan.decision_evidence(scratch, command)?;`
(`Result<surfaces::StopEvidence, socket::Refusal>`). Use the same `Scratch`,
policy, time and original display command throughout. This reads enabled
Code then Lint in separate snapshots. Compare each seed, destination prior
and SHA-256 of the typed producer inputs read under its Stop budget. This
includes the source of each blocking decision, not just the rendered first
five. A mismatch refuses; do not retry on a new plan. Counts text and
pending/open rows also spend the per-side producer budget on each read,
including repeated reads. Aggregate work in SQLite is not bounded by that cap.

Move this owned evidence into the same plan's Main decision callback. After
opening and projecting on the actual uncommitted pin, call
`facts.attach_sides(&evidence)?` (`rusqlite::Result<()>`). This uses the
real adjusted registration bound, including resumed gaps. No external I/O.
Lint starts at the frozen maximum transition without deferred subjects, so
no failure is untold there. Current blocking failures and open groups can
still require action. Keep the 1 MiB open-subject limit. Do not call
`probe_sides` or `recheck_sides` inside Main. The key/time check does **not**
prove absence, generation or authority: lifecycle must do that. The last
side read is not a lease. A later judgment stays outside the frozen seed;
only the existing destination guards run after Main. No atomic snapshot
across stores, new debt, receipt, retry or D15 exception.
