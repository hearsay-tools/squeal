# History-only Idle selection (032-129)

This supersedes “No history-only waiter” in [110](NOTES.md) for **selection**
only. No waiter loop or engine-less route is installed. Disposable initialized
scratch only. Do not query or migrate live stores.

## Call

1. Choose history deliberately at admission, **not** on a failed or incomplete
   fresh attempt. No scheduler inspection or simulated engine. The caller must
   fence the owner, root, consumer generation and turn through the vote and
   keep exclusive waiter ownership. Reserve with `book.reserve(&p, by)?` or
   claim the poll first. Do not hold a reservation between polls.
2. Prepare `External`, display, temp roots, policy and sides as in 110. Use
   `delivery::Request` with `event: context::Event::Idle`, `edited: false`,
   no handoff generation, edit probe or revision guard. In **one** short Main
   snapshot, with `req.pin` the current consumer:

   ```rust
   let since = stop_facts::code_seen_up_to(tx, req.pin.key())?;
   delivery::read(tx, &req, &ext, None, None, since)
   ```

   Both proofs absent means history. For live validation pass **both** from
   one fresh observation. Mismatched proofs still fail. The two empty options
   do not distinguish a pending inspection from intentional history: the
   driver must enforce the choice. Never retry a failed projection as history.
3. Release SQL before `draft.finish(&scratch)?`. Recheck authority, policy,
   output budget and deadline. Release abandoned reservations on errors or
   silence. Silence here does not trim, touch the consumer or take the turn.
   For a wake, offer the exact `delta.prepared.bundle` and vote only on its
   actual handoff via [103](../settlement/NOTES.md). Use the returned pin.
   Do not revalidate `delta.guard` or replan at verdict. Result movement is
   allowed; movement of the prior consumer view or idle turn is not. Never
   replay an ambiguous mutation.

## Evidence and limits

`settlement::idle` preserves the turn's saved keys. `test_news::Read` retains
only the inventory identities and optional keys from [102](../test_news/NOTES.md)'s
already charged history inventory, not a second query or the results' keys.
`Idle::waited_for` matches a recorded null only to a present null row. An
unsaved legacy key is unrestricted. A rekeyed owed file cannot fall through
to the new-file rule. That rule needs pending refinement at end, no prior
after birth and transition history, no retirement, and observation through
the saved revision if present. No unrestricted view advance.

TS `delivery/turn.waitedFor` selects even without a live engine; `delta.planDelta`
carries stored validity. Rust selects the same events but 102/105 demote
stored current without proof. A matching inventory key proves eligibility,
not currency. `tests/history_wake.rs` checks pending and stale provenance,
key distinctions, birth, retirement, loss, rekey before rendering and a raced
turn at vote. No claim of parity for stored-current wording or Stop policy.

The bounded whole Main read can refuse where TS reads only owed rows. Keep
102's 2,048-file, 16,384-state/view and 8 MiB read limits, 103's 2 MiB held
budget and the separate reply limits. Refusal is not a quiet poll. For
trim and timeout use [115](../stop_facts/NOTES.md)'s same-observation facts
and immediate guards. Transport, continuous history ownership across polls,
process exit, waiter locking and host handoff remain integration work.
