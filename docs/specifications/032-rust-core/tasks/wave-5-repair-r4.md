# Wave 5: patch file identity (032-51, R4 B1 only)

Use /worker. Shape: repair. Read `reviews/wave-5-r4.md`, D3, D12, D14,
`tasks/wave-5.md` constraints and `tasks/wave-5-repair.md` test setup.
Own `squeal-engine` install and keying, focused assembly/keying tests and
notes, plus a minimal revision accessor if needed. Ask before widening.

First reproduce both write spellings in `tests/assembly/reverted_inputs.rs`.
Keep physical identity from the rooted file handle that supplied each patch's
bytes in `DiskInstall`. In `Index::impact`, match changes and touches against
project patch evidence using prior and staged records. Consider new aliases
after selection, removal, replacement and metadata-only touches. Link count
at selection is insufficient. Conservatively bar that project's readers when
aliasing cannot be excluded. Keep evidence bounded, out of key bytes and off
the wire. Preserve moved listings, acknowledgement order and restart semantics.

Both Node pairings: stale, no states or transitions, queued, then failing
retry at original key. A separate inode with identical bytes and a no-op
must stay clear. Keep R3 cases and B2–4 green. Commit and report red/green,
focused Cargo gates, affected status and limits. Launcher comparisons remain
Wave 10 on boat.dev.
