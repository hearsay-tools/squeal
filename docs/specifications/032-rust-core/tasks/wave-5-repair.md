# Wave 5.5: repair the worktree engine

Use /worker. Shape: repair. Read `reviews/wave-5.md` (reproduce your B before
fixing), `tasks/wave-5.md` shared constraints, D3/D10/D12/D14 and
`rust/crates/squeal-engine/src/assembly/NOTES.md`. All paths below are in
`squeal-engine`. One owner per finding on the integrated candidate. Do not
change key or wire bytes, TypeScript, policy, other workers' files or the
board. No remote provisioning or live stores. Report a needed seam first.
Each worker adds its own `tests/assembly/<module>.rs` and only its two
`#[path]`/`mod` lines to `tests/assembly.rs`; coordinator combines them.
Use ignored real-host tests like `assembly/recovery.rs` in both CI pairings
(`SQUEAL_NODE` and `SQUEAL_PEER_NODE`, absolute 22.19.0 and 26.13.0 paths,
then swapped). Run focused Cargo tests, fmt and engine clippy with the Wave 5
bounds, and read affected status. No local full suite, builds of the plugin,
push or delegation. Commit and report red/green evidence and limitations.
Wave 10 launcher comparisons: `@scheduler`, `@ff`, `@worktrees` on boat.dev.

## B1 (032-51): hold invalidation through a revert

Own `src/assembly/writer.rs` impact handling and `src/keying/index.rs` if
needed, test module `reverted_inputs`. Start at `accept_pass`. Keep every
relevant acknowledged impact for the flight, independently of cancellation,
including added then removed declared members and install patches. Preserve
listing-only barriers and unaffected siblings. Prove the two real-host
counterexamples under hold become stale, with no accepted states or
transitions, then retry after release. Include unrelated edits and show why
ordinary unchanged observations do not produce endless retries. Coordinate
with B2 if both need `writer.rs` (B2 owns executable identity only).

## B2 (032-54): bind project executable identity

Own `src/assembly/{config,drive,mod,scan}.rs`, new assembly module if useful,
and launch controls in `run.rs` **above** `finish` only. Test module
`project_node`. Start at `Config::matches` and `prepare`. Follow actual
project command resolution with explicit environment and cwd, including
relative commands, PATH and symlink targets. Invalidate retained JS probes
on resolution or identity changes; fence selection, intervening changes and
completion including a delayed writer. Unknown identity cannot be proof.
Keep the verified host distinct from the project runner; don't key extra
metadata. Test the fixed-host switch and restore, a change during a flight,
missing/replaced targets, unchanged control and correct fresh-run answers.
Avoid per-step child launches or hashing a whole executable each poll.
Coordinate any needed writer hook with B1; don't touch loss settlement.

## B3 (032-52): initial discovery is not an edit

Own `src/listing/`, `src/revision/` and focused listing/revision tests;
test module `ignored_seed`. Start at `Listing::stage` and candidate seed
semantics. Keep first observations of previously unobserved ignored extras
separate from actual changes. Do not publish a synthetic absence while
restoring ignored inputs before discovery. Prove both B3 starts in a real
clean repository stay at the same revision without dispatch, but real lock
edits, removal, changes while stopped, and a real edit during discovery
are not lost. Keep unknown, absent and present distinct and preserve
acknowledgement ordering. No blanket suppression before first ready.

## B4 (032-53): terminate loss without a readable root

Own `src/assembly/run.rs` from `finish` down and `src/outcomes/` if needed,
test module `lost_root`. Start at the unconditional disk open in `finish`.
A lost run without a report needs no disk proof. Produce exactly one
retryable terminal batch while the root is gone, no accepted evidence,
release the tier on ack, and permit recovery. Prove B4 with a real host,
including repeated reads before ack and no duplicate after. Keep ordinary
reports fail-closed when observation fails. Leave launch/identity to B2.
