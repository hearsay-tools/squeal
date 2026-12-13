# Wave 5: one owner for registration evidence (032-51, 52, 54)

Use /worker. Shape: repair. Read `reviews/wave-5-r2.md`, D3/D10/D12/D14,
`tasks/wave-5.md` shared constraints and `tasks/wave-5-repair.md` test setup.
Own `rust/crates/squeal-engine` only, including tests and notes. Start by
reproducing B1–B3 in the three existing assembly modules. Make the engine
consume the evidence its producers actually observed, not guesses from names.

- B1: `install` records physical patch membership and link dependencies,
  including empty targets. Feed `Index::impact` through ack and reverts.
  Preserve logical hashes, stale then failing retry, unrelated-edit control.
- B2: `assembly/executable.rs` must cover PATH fallback and precedence
  through completion and delayed ack, or withhold proof. Test missing
  interpreter, fallback swap and restore, unchanged reuse. No probe per poll.
- B3: `assembly::Seed` restores proven absent exact inputs by raw name.
  Demonstrate derivation from trusted matching inventory and rows, never
  missing rows alone. Compare stopped re-add to uninterrupted, unchanged
  and first discovery. Document the Wave 6 writer contract.

Keep key, schema, wire and TypeScript unchanged. Ask before widening. Commit
and report red/green on both Node pairings, B4 control, focused Cargo gates,
affected status and limits. Defer S1 and boat.dev comparisons as before.
