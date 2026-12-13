# Wave 5: patch impact (032-51, R3 B1 only)

Use /worker. Shape: repair. Read `reviews/wave-5-r3.md`, D3, D12, D14,
`tasks/wave-5.md` constraints and `tasks/wave-5-repair.md` test setup.
Own `squeal-engine` install and keying, their notes and focused tests.
Start with both real-host reproductions in `tests/assembly/reverted_inputs.rs`.

Give `Index::impact` one rule for matching a project's rooted patch evidence
against **all** observed deltas: changes, touches and `Pass::moved`, even
without a revision or a direct listing reader. Check ancestors and descendants,
links and intermediate components. When a missing or non-directory component
cannot bound the traversal, conservatively bar that project's readers on
uncertain edits. Never normalize through missing components, follow outside
the root or change logical key bytes. Preserve acknowledgement ordering.

Both cases on both Node pairings: stale, no states or transitions, failing
retry at original key. Cover unchanged reconciliation, unrelated resolved
siblings, nested/multi-hop and ambiguous targets. Keep direct reverts and
B2–4 green. No changes to wire, store, scheduler, executable or restart code.
Ask before widening. Commit and report red/green, focused Cargo gates,
affected status and limits. Launcher comparisons remain Wave 10 on boat.dev.
