# Main test snapshot (032-102)

Private scratch seam. D reads and maps, H plans and renders. No connection,
receipt, side-store read or writes here. No consumer means no plan.

## Assembly

1. Pin the consumer, turn, server and engine. Outside SQL get 101's complete
   nonquiet `Evidence` through `owner.fresh(deadline)`. The reader borrows
   it directly, including the peer growth stamp and all files. Keep the
   known run's producer, revision and historical key distinct from the
   current worktree, revision and verified key. `hook_status` is not that
   proof. `None` is explicit history, never a fallback for a torn attempt.
2. In the **same short Main transaction** as the other main-store decision
   reads (e.g. `writer::snapshot`), return
   `test_news::read(tx, &pin, at_ms, Some(i.evidence))?`. It checks the inventory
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

4. Recheck engine evidence (`guard.recheck(&owner)`) and outer pins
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
  from the union of known and explicitly told checks. A missing check, birth
  or ambiguous TEXT identity/fingerprint refuses the read. Display summaries and location paths can use the original JS units
  restored by `results::load`. This reads all admitted files, not a selection.
- A recorded witness that does not match its rows marks that file's states
  `unproved` (032-545). The stable release leaves one behind when it records a
  newer result. An unproved state is neither news nor an answer to earlier
  news: what was told stays told until a run writes a new witness. A file with
  no witness at all is the same, also without an engine. Its recorded failure
  does not hold a Stop and is told when a run confirms it.
- 32,768 inventory members, 262,144 current rows and as many stored view entries,
  1,048,576 charged rows and 128 MiB cumulative charged text including repeated
  lookups and key copies (`sql_budget.rs`, shared by every reader of a whole
  worktree; about five times the largest one measured, 032-545). Over a limit
  every hook of the worktree is refused. These are admission limits, not a bound on SQLite's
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

## Unchanged Main snapshots (pre-Wave 11 WS3)

- Main keeps a query-only observer for its writer lifetime. Compare `PRAGMA
  main.data_version` only on that connection, sampling before a read-only
  `writer::snapshot` or `Job::guarded` transaction and again **after**
  schema validation pins it.
  An external commit, a changing Main writer commit, rollback, ambiguous
  completion or idle shrink retires the epoch. An old reader cannot publish
  into a newer epoch. A busy observer or a different connection forces SQL.
- Inside a writer transaction only the explicit pre-mutation proof can reuse
  the epoch. SQLite `query_only` blocks writes. The authorizer also refuses
  to turn it off, change the transaction or prepare mutations. Both the
  restriction and pin end before `apply`. Even the first statement there
  must use SQL: `RETURNING` can expose a write before `total_changes` moves.
- Retain at most one successfully budgeted projection, keyed by consumer pin
  and exact engine evidence (or history). Obtain the consumer view again at
  the new time. Only a matching epoch can replace the test guard digest and
  durable inventory comparison. Context shares the unmodified SQL tallies
  and keys, and can reuse a successful current-set comparison for the same
  evidence. It still applies phases, policy, host facts and slots anew.
- No disk or engine check, side check, deadline, immediate action or held vote
  is cached. An edited Tool news step can confirm the launch of one Edit
  flight from its queued files only when the draft does not clear the last
  told hold. That line reports queued and running separately and requires an
  exact phase match. Both cuts must bind the same ledger nonce, keys,
  withdrawal count, policy, growth, results and inventory.
