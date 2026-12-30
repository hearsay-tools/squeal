# Stop facts (032-115)

Private scratch projection for `squeal_hooks::stop`. No service, continuation,
request, writer submission, renderer or vote here. Never derive these inputs
from a packet, an inventory count, a new handle or a younger consumer.

## Assembly order

1. Pin the server, root, engine incarnation, `consumers::Pin`, receipt pin,
   harness and original clock/budget. Acquire 105 `External` with the actual
   presence, producer pattern and worktree environment. Outside SQL call
   `let policy = Policy::read(&env, &ext, &sides)?;` using 114's
   `hook_registration::sides(ext.policy())` for this loaded policy. Policy
   resolution can probe the root. `wait_ms` and `slow_wait_ms` feed the fast
   and slow entries. Keep `policy` alive through `Facts` and borrowed reports.
2. In **one short main snapshot**, use 111's matching 105 `Status`, 102
   `test_news::Read` and 101 `Evidence` for the very same pin, projection and
   revision. `Read` does not expose identity, so the caller owns this pairing.
   Use explicit producer temp roots. `endpoint` means an actual request route.

   ```rust
   let mut facts = stop_facts::read(tx, &policy, stop_facts::Inputs {
       pin: &consumer, turn: receipt_pin.turn(), harness, endpoint,
       external: &ext, status: &status, tests: &tests, roots: &roots,
       engine: evidence.as_ref(),
   })?;
   ```

   Only pair a complete fresh proof with fresh reads. For inspection or a
   deliberately historical read, pass the inspection or `None` and both
   readers' historical projections. `facts.fresh == false` never vouches for
   a current failure, required completion or a current checkpoint. Listed
   required files without proof remain open. A failed, torn or oversized read
   is not absence. Do not recover by downgrading that attempt. No consumer:
   route lifecycle separately. `edit_proof(tx, &key)?.edits(clean_head)` can
   supply `View.edits` even after expiry; keep the proof alive, pair with the
   same transaction's revision and recheck before use. It grants no pin.
3. Release SQL. Call `facts.probe_sides(&scratch, at, command)` and require
   `facts.recheck_sides(&scratch, at, command)?` before a side-dependent
   decision. False discards the read. Missing enabled evidence is an error,
   not a clean side. `facts.sides` retains independent errors and reasons,
   ordered open subjects and all required untold failures, even beyond five.
   Lint open states use a separate validated snapshot. Only decision evidence
   is compared, not every producer field. No atomicity across stores or across
   snapshots. No probe applies a patch. 110 owns delivery, admission and the
   exact prior-mark patches. For its `surfaces::Read.since`, use
   `code_seen_up_to(tx, &consumer_key)?.as_ref()` (bind the owned option
   first) or `facts.code_bound()`. Capture with the other main inputs, recheck
   for immediate decisions. Only code and lint include an unscanned start
   after `since` and each gap end. Never use that adjustment for no-edit.
4. Poll with `facts.view(clean_head.as_deref())`, `facts.required()` and
   `&facts.fast`. Set `fast.news` only for actually admitted news. On missing
   first registration use its **seeded** known failures for
   `fast.registration_failures`, not later observations. `open_files()` is
   parallel to `open_tests`, `untold_indices()` indexes the exact news
   snapshot's states. Retain `status.header.runners` and `status.known` for
   rendering. Pass `pending_before(group)`'s pair to `Hold::pending_before`.
   Use `facts.end_turn(pending_only, handoff_ms)` for guarded End. Idle uses
   `facts.idle`, `facts.files()` and `facts.entries()` from the same read.
   Wake indices refer to unrestricted `news::plan` order, not state indices.
   Never keep a connection-local marker across polls.
5. Recheck the original handle (`recheck` for fresh evidence), policy,
   presence, service, generation, turn and deadline after outside work. Use
   new observations after waits. For immediate actions only, move the owned
   `let guard = facts.guard.clone();` and the original `External` into
   `Authority::immediate` or `immediate_reserved` as
   `move |tx| guard.revalidate(tx, &ext)`. This checks the durable test guard,
   slots, registration, daemon, scan bounds, holds, refinement and checkpoint.
   Only recorded Stop also pins the durable prompt stamp against identical
   slot bytes. Always fence the receipt turn through submission. False/error refuses the action.
   **Never** repeat the state guard at a held vote. Keep exact shown patches.
   No reservations, registry locks or transactions across polls or Git.

## Explicit recorded Stop (032-143)

- Before reading holds or sides for an eligible registered main StopSlow,
  use `policy.begin_slow(harness, started, turn)?`. On `Some(slow)` record
  the wait first. This only uses the resolved policy, not a decision read.
- Use [122](../hook_read/NOTES.md) `Mode::RecordedStop` for the decision.
  One test read retains each stored validity before queue substitution or
  demotion. A match requires an actual nonempty inventory key and the same
  key, local run, complete file and non-unknown outcome from the verified
  scratch result witness. The separate setup check (032-1177) has no key:
  require an own observation at this revision instead. A claimed match
  without proof refuses this decision, not a guessed open file or pass.
  No second query.
- `facts.fresh` stays false. Feed `facts.fast` to `Fast::poll` as policy
  inputs only: `current_failure` means a recorded match, `full_at_revision`
  means a qualifying completion at R without install wait. `view` uses raw
  daemon presence before told grace. A required file needs all checks to
  match; one matched failure still counts in a mixed file. A retry at the
  same key stays owed at idle without reopening the file. Use the original
  side, Git, immediate guard and held vote rules above on every new poll.
- `facts.recorded: Some(Recorded)` selects **recorded**, not live, speech
  even for `CurrentFailures`. `checks` excludes setup, `file_checks` is its
  file-level subset, `files` follows header classes (including queued
  retries). `failures` carries identity, observation revision, state index
  and `RecordedClass` for each failure. `step.untold` and `untold_indices()`
  identify only selected required failures, not all matches. Do not equate
  observation and Stop revisions. Text, routing and timing are separate.
- TS can report current files while down. An unwatched edit leaves the same
  ledger, so private Stop uses its decisions without asserting present state.
  `tests/recorded_stop*` compares History, recorded policy and demoted status,
  including missing proof, same-revision races and lost output. No D15 waiver.

## Limits and differences

- On `ReadTree` only, cache `clean_head(&scratch, &env, deadline)` once for
  this call (including `None`). As in TS `no-edit.ts`, use porcelain status
  including untracked files, ignore submodules and read HEAD second. TS
  buffers status, times out status and reads refs. Here the first output byte
  disqualifies status, then `rev-parse --verify HEAD` must return one 40/64
  hex oid within the **same** remaining budget (at most 1 s). This bounds
  copied bytes and avoids extending a late call. Errors/timeouts never prove
  no edit. Tests cover dirty, expired, changed daemon, HEAD mismatch and an
  actual stalled child with private umask. Neither path proves ignored edits
  while unwatched or an atomic filesystem snapshot. Scratch trust and
  non-stalling filesystem assumptions still apply.
- TS can use stored current rows. Rust live claims need paired engine proof,
  including current keys and outcomes. The real-owner test reads the same
  failure as historical under inspection, current only on fresh proof. A
  normalized prior stays told, a changed prior holds and a same-revision key
  withdrawal invalidates the writer check. Checkpoint means recorded at the
  revision, not a result for each file. TS missing lint reads can yield no
  files. Scratch returns uncertainty rather than prove absence. Tests seed
  both sides and change a prior behind unchanged subjects. These are private
  evidence constraints, not parity waivers.
- Inherit 101/102/105 limits. Refuse over 4,096 registration gaps and over
  16,384 required open lint entries or 1 MiB of their path/tool bytes. The
  side readers have their own costs. This is not a bound on SQLite work.
- `tests/stop_facts*` exercise actual scratch jobs, including the fast/slow
  waiting record, trim/rekey and guards. The paired Node test builds the
  proof pair directly, not via 111. No socket contention, process/receipt
  races, producer completeness, output parity or launcher timing claim.
  Assembly owns those checks. Lint requests and side producers await Wave 9.
