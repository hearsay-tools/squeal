# Wave 4 preparation: quality scan

Use /quality. Shape: survey. Scan the landed Rust workspace at `6f7c9acee5`
(Waves 0 through 3c, 032-01 to 032-23 except open 032-09). Read spec D1,
D3 to D5, D8 to D12, status and the active board's carried notes. Start
at `rust/Cargo.toml` and trace the status assembly into policy and states.

Which crate boundaries, duplicate decisions or helpers should disappear
before the daemon depends on them? Locate the leaked per-root policy and
repeated state reads. Distinguish prerequisites from optional work. Keep
byte parity for keys, store and wire; don't carry Node runtime workarounds
into the daemon. Do not propose a rewrite. Cite file and line, one owner
and testable scope per proposed row. Reserve 032-30 onward for proposals.

Done when `quality/2026-12.md` under this spec records the drop candidates,
rows and small slices, prioritised for the coordinator and human. Commit
only that file. No board, product, fixture or other edits. No builds,
benchmarks, evals or test runs needed.
