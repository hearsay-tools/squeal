# Main test snapshot (032-102)

Private scratch seam. D reads and maps, H plans and renders. No connection,
receipt, side-store read or writes here. No consumer means no plan.

## Assembly

1. Pin the consumer, turn, server and engine. Outside SQL get 101's complete
   nonquiet `Handle::evidence(deadline)`. Build `test_news::Proof` with the
   worktree id, revision, **required** `growth` (extract `Some`, never default)
   and a slice of `FileProof` for every inventory member. Supply `project`,
   `path`, the actual live `key` (`None` when unkeyed), `current`, `phase`
   and `known: Option<RunProof>`. Copy producer worktree, run id and revision
   from the known run, not the live revision. Pass its optional historical key
   and all `CheckProof { check: &outcomes::Check, outcome }`, including File.
   `hook_status` is not that proof. `None` instead of `Some(proof)` is an
   explicit history-only read, never a fallback for a torn attempt.
2. In the **same short Main transaction** as the other main-store decision
   reads (e.g. `writer::snapshot`), return
   `test_news::read(tx, &pin, at_ms, Some(proof))?`. It checks the inventory
   stamp in that transaction. An error is not an empty set. Do not retry with
   fewer files or keep a partial patch. Release SQL before external work.
3. Plan exactly once. Use explicit temporary roots, not paths from the client.

   ```rust
   let snap = read.snapshot(&roots);
   let plan = news::plan(&snap, None); // or Some(&keep) for peek / idle
   let installed = plan.dependencies_installed(read.installed);
   // Consume borrowed entries, build context and render while read is alive.
   let patch = plan.patch;
   let test_news::Prepared { view, updates, advance, guard } = read.prepare(patch)?;
   ```

4. Recheck engine evidence (`recheck(&before, deadline)`) and outer pins
   after projection. Discard changed attempts. For **immediate** writes only,
   call `guard.revalidate(tx)?` before any change in the writer transaction
   (`read.guard().clone()` if no patch). False or error refuses the write.
   The digest covers the durable decision read including growth, keys,
   witnesses and markers. Sibling changes in shared JSON can also invalidate
   it. This is not a turn, process lifetime or side-store guard.
5. For 103 set `bundle.tests = Some(Tests { view, updates, advance })`.
   `advance` is the prepared epoch ms, **not** the mark. On `Some(at)` call
   `view.commit_complete(tx, &updates, &patches, at)?`, otherwise
   `view.commit(tx, &updates, &patches)?`. H omits first passes under a mark.
   The adapter restores them for 87 to compress using the captured high mark.
   **Never** rerun the state guard or replan at a held vote. Compare only the
   prior consumer evidence and required outer fences. A newer result must
   remain owed. Drop rejected, expired or unvoted patches.

## Evidence and bounds

- Exact D5 scratch schema with armed birth triggers. Ordered identities come
  from the union of known and explicitly told checks. A missing check, birth,
  damaged recorded witness or ambiguous TEXT identity/fingerprint refuses the
  read. Display summaries and location paths can use the original JS units
  restored by `results::load`. This reads all admitted files, not a selection.
- 2,048 inventory members, 16,384 current rows and 16,384 stored view entries,
  131,072 charged rows and 8 MiB cumulative charged text including repeated
  lookups and key copies. These are admission limits, not a bound on SQLite's
  own work or an exchange cap. The newest 50 results per failing check are
  the attribution window, not a limit on the check set. Use a separate
  bounded reservation and deadline in the caller.
- Current requires a settled, keyed, complete match to the verified local
  result witness. Setup has no such proof here. Inherited/imported evidence
  without that witness can supply history, not currentness. The shared
  `results` row can change independently. TS records `failure-keys` for stack
  lookup. The private Rust result writer records `dev.results` instead, so
  use its verified key and require the exact producer and run for the frame.
  A peer overwriting the same key cannot supply the local passed retry.
- `tests/test_news.rs` and `tests/test_news/` cover direct scratch decisions,
  including real results and two consumers, seeded registration, baseline,
  inherited frame and retry metadata, mark compression, torn proof, overflow
  and delayed votes. They do not prove the live service, receipt manager,
  producer coverage for seeded data, launcher performance or TS text parity.
