# Pinned hook inputs (032-111)

Private scratch only. This module owns neither an action nor a vote. Errors
mean unavailable, not no news or a reason to spend. Do not copy raw input,
registration settings, policy or diagnostics onto the wire.

## Service, delivery (110) and Stop (115)

1. Pin server, engine registration, consumer generation, reservation and turn.
   Retain the **original** handle and literal `socket::Settings`. Drop locks.
   `let owner = hook_read::Owner::bind(&scratch, &handle, &settings, registration)?;`
   checks that handle's incarnation, liveness, complete settings and scratch
   root. `owner.environment()` uses the engine's actual registration temp,
   Node, git, home and variables. Use that temp for `news::TempRoots`.
2. For pending work only use `owner.inspect(end)?` (`Handle::hook_status`).
   Read `ready`, `quiet`, `refining`, `conflict`, `omitted`, `hold_until`,
   `files[].phase`, `tier`, `owner` and `required`. Not a current proof.
   For history only use `owner.external(at, process, live, end)?`,
   `test_news::read(tx, &pin, at, None)` and `external.status(tx, &pin, None)`.
   Do not fall back to history to salvage a failed current projection.
3. For each fresh attempt `let cut = owner.fresh(end)?;` reconciles or,
   during a flight, verifies the publication against disk and binds the
   ledger (136). Both paths force a final peer check. Recheck outer
   pins. `end` is the original absolute deadline throughout. Supply `at` in
   epoch ms, `process: Option<&squeal_hooks::Process>` and worktree-specific
   `context::Presence` from the owner, **not** from a hook or from readiness.
   Acquire these at the decision boundary. The service owns their validity.
4. `let (value, guard) = cut.project(&pin, at, process, live, |tx, i| { ... })?;`
   calls a `rusqlite::Result<T>` callback in a single short main read. Give
   110 `tx`, `i.external`, `Some(i.evidence)` and `Some(i.closures)` together.
   `i.read: test_news::Read` and `i.status: context::Status` are already
   verified there. They include history, told retirements, installed lockfile
   evidence and recorded failures. `i.evidence` (also `cut.evidence()`) has
   101's group, lane, omissions, policy, run, closure digests and withdrawals
   for 115. Current can include failures. Make no external calls inside SQL.
5. For edit existence or an owned 115 input, use instead:

   ```rust
   let (value, guard, external) = cut.project_with_external(
       &pin, at, process, live,
       |ext| ext.existing(&scratch, &pin, end), // or |_| Ok(())
       |tx, i, existing| { /* pass Some(&existing) into the same read */ },
   )?;
   ```

   The first callback returns `io::Result<P>` **before** the decision
   snapshot. It sees the same `External` as `i.external`. Move the returned
   original into the immediate job if needed. No duplicate acquisition.
6. Both forms recheck after releasing SQL. Call `guard.recheck(&owner)?`
   again immediately before submission, outside all locks. Recheck outer
   pins under the 103 submission gate. Inside the immediate main writer
   job, before changes, require `guard.revalidate(tx)?` plus caller-specific
   slot, turn, side and action guards. False or error refuses. This checks
   deadline, handle liveness, 102's generation, view, history, ledger, keys,
   growth and result digest, plus worktree, install, refinement, hold and
   trusted closure facts. It is not a service retirement gate or a recheck
   of filesystem, PID, HEAD, coverage existence or presence. Recheck those
   as required by 105. Never run this state guard at held vote: compare the
   exact prior consumer marks and outer authority so newer news stays owed.
   One exception: the guard of a tool hook's news passes a file whose walk a
   peer took away under another key (032-571). The walk that was read stays
   true while our key holds, and a peer that edits would else refuse each
   read. A publisher without a key (its edit is not listed yet) passes while
   the text is the one read. A walk under our key with other text, and any
   movement of our own keys, revision, claims or ledger still refuse.
   When a peer publishes under our key and then under another between two
   comparisons, only the second is seen.

## Before-tool (106)

For early routing use `commands::Source::read(owner.environment(), session,
harness, event)` and `source.plan(...)`. For a test with an available
consumer, use `cut.command(&pin, at, process, live, hook_read::Command {
session, harness, event })?`. `session` is the absolute session cwd, not the
root inferred from the tool. Selection and matcher run outside SQL. `Some((d,
guard))` is a candidate only. `commands::Proposal::confirm` follows full
live equality and verifies policy, recognition and matcher again. Missing
or changing evidence cannot authorize a denial. `installed` here means no
recorded install wait, not the Node failure hint. Check reply size and outer
pins. After `guard.recheck(&owner)?` submit 103's immediate denial with
`move |tx| Ok(guard.revalidate(tx)? && d.guard.check(tx)?)`. Only a committed
winner can emit `d.reason`. Never replay an ambiguous write.

## Evidence and limits

- Red before 101 extension: `current_failure_is_the_same_run_across_both_proofs_and_loses_the_guard_on_withdrawal`
  failed post-projection with `durable evidence changed`. The test shows
  `handle.recheck` returns true on unchanged keys but rotates the inventory
  stamp. **Do not** use that second full refresh with a captured SQL guard.
  Use `owner.fresh(end)` for acquisition, `handle.confirm(&proof, end)`
  for comparison (both wrapped here). The latter drives a step, forces the
  journal peer check and compares complete evidence, including withdrawals
  and fingerprints. No weaker SQL guard or pending-status shortcut.
- Since 032-125 each confirmation compares the ready publication with a
  full disk pass, including listing, HEAD and environment, even before a
  watch event arrives. Stable input does not republish the inventory. On
  drift the owner can refuse before journal acknowledgement. Discard and
  reacquire after waits; never cache a cut. This does not close the final
  disk-to-submit race. See [registration costs and limits](../../registration/NOTES.md).
- D14 `Node24_21` for 105. Existing engine fingerprints are copied as-is.
  102 checks the exact local result witness, producer, revision, run, checks,
  outcomes and keys. 105 compares current SQL identities and fingerprints.
  No JSON status roundtrip. Unrepresentable current TEXT identities refuse.
  The engine releases path ids at inventory ack. Use captured closure paths
  only for this publisher or a peer with the same non-null key. Unknown is
  `None`. No live overrun producer, so no overrun claim.
- 101/102/105/106 bounds still apply. In addition, at most
  128 MiB extra metadata and 512 MiB of streamed closure JSON. Above 4 MiB or 65,536 decoded paths, omit optional
  walk facts (no uncovered warning, loader counts or command denial), but
  still hash and revalidate the entire walk. No truncated proof. Synchronous host I/O is cooperative,
  not interruptible. The focused real-owner tests supply explicit presence;
  no service, socket, host acceptance, full Stop or launcher test here.
  No D15 exception. Launcher comparisons wait for Wave 10.

## Same-seed registration (032-165)

For an already saved registration, **before** any new Main read, use
`owner.published(end)?` on the bound engine outside SQL and locks. Unlike
`fresh`, this never asks for discovery, even when idle. A missing, unready
or quiet last observation can reject early but cannot supply proof. Busy,
unstable or incomplete publication (`WouldBlock`) gives `Ok(None)` under
that still-live handle. No proof: only a separately authorized recorded
presentation is possible. Lost authority, timeout, excess and other errors
are **not** absence. Do not retry on a successor or downgrade an error.
Evidence that moved under the read (`hook_read::moved`) allows a registration
to discard it and start again from `published` on the same owner (032-521).

On `Some(cut)`, recheck outer pins, take actual presence and compare 163's
original seed in the same short read as the live read:

```rust
let (matched, guard) = cut.project(pin, at, process, live, |tx, i| {
    saved.confirm(tx, pin, &i)
})?;
```

Only an exact match and successful return (including post-projection disk,
peer, engine and Main rechecks) support current wording. Never substitute
`i.status` or re-seed on mismatch. Keep original registration, generation,
turn, debt and patches. Recheck guard and outer authority again after any
intervening work before offer. Use the existing immediate writer and held
vote rules above. This API does not open, pay or render a registration.

The only mailbox request is `Confirm`, not `Run`, `Groups`, `Nudge` or a
refresh. An idle comparison pins the same ledger digest as a flight, plus
whether the engine was running. A full refresh that rotates the nonce at
identical revision, keys and results invalidates this cut. Stable projection
adds no writer submission. Changed inputs still go through 125's withdrawal
path: do not suppress invalidation. An ordinary owner step can independently
advance due work. The original deadline and 101/111/125/136 limits apply,
including per-comparison Git work, synchronous owner delays and the final
filesystem race. No wait for JS test completion, atomic disk snapshot or
new D15 exception. See `tests/published.rs` and `tests/published/races.rs`.
