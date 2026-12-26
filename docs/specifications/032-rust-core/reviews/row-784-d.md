PASS d3b78967276216faa2f78a6c4174b90f4e7ef259

- Invariants set before testing: idle worktrees must stop making runs and marks; forgetting a name must never leave a current pass in any worktree when the missing file appears.
- Linux, Node 26.13.0, Vitest 5.0.3 and Jest 30.2.0; rebuilt bundles and checked live daemon SHA-256 prefixes: `808d4d5b7b` → `89eb062d72f2`, `f8f61308c2` → `9b48198ba71b`, `d3b7896727` → `7ce99cac1028`, beta.136 → `d1e1ecb55c80`.
- Replayed row 784-c with 257 misses per tree: in 15 idle seconds the base reached 53 Vitest runs and 28 marks, 70 Jest runs and 35 marks; `f8f61308c2` ran once per tree, kept 514 or 771 names across two or three trees and made no marks.
- Names changed on every run: both runners settled in two and three trees, including after upgrading beta.136 stores; two edits produced two marks on upgrade and all results were current by 15 seconds.
- Verified drops in the stored observations, including a peer asking for the same names. Creating name 257 locally or in the peer live, during downtime or after restart failed only the affected tree, matching plain runs; removing it cleared the failure.
- On fresh and upgraded stores, waited for real removal of the second registration. After restart the sole survivor dropped both old sets in one mark. Simultaneous starts with the recreated peer caught the file in one tree, then both.
- Rollback to 0.1.812 preserved detection, fixes and further failures; SQLite integrity checks passed. Changing names returned unknown on stable just as on fresh stable stores.
- On `d3b7896727` both runners saw a transient root file behind 4,500 writes; the daemon discarded that pass and reported failure. Ten create/delete pairs wholly inside ten watcher reads all surfaced along with every queued path.
- With 91,690 nonstop create/delete pairs over four seconds the slowest native root read took 101 µs. Status responded during nonstop test writes; the writing tests themselves could end unknown on both revisions, also with 4,500 pairs in Jest. No false pass or hang.
- Lint, typecheck and build passed; 5 many-tree, 12 native and 7 moving-folder/root tests passed with rebuilt artifacts (four root tests failed with the stale checked-in bundle). Affected status timed out dormant; no exact-SHA CI found. No full suite or macOS run.
