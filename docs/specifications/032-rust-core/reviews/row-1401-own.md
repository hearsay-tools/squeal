# 032-1401: watched names and shared walks

PASS `e2a53471e6..1cc7f68d19aefed34be1c1c9f0a4c19ed6c14b66`. No blockers, should-fixes or nits. The named task page was absent at this head. I used the three commits, review brief and 032 D3/D15.

## Checks on the clean head

- `pnpm run lint` (5,696 files, 22 warnings, 2 infos), `pnpm run typecheck` and `pnpm run build` exited 0 with the prepared dependencies. `squeal status --wait 60000`: stopped at revision 0, no affected results. Private material passed, Rust parity cancelled, no full CI result.
- `cargo test --locked` with three test threads: `-p squeal-watch -p squeal-wire` passed 63 and 59. Three ignored wire bundle tests passed separately with Node; the fourth is a helper. `-p squeal-engine --lib` filtered to `walk keying` passed 55 plus one run separately. `--test keying` with ignored tests passed 76 of 78 initially. The two external-link fixtures under the process temp path counted as temporary. Both passed with the process temp directory beside the fixtures, not above them. `--test assembly` with ignored tests and `shared_walks:: walks_again:: kept_walks::` passed 59. `-p squeal-daemon --features squeal-daemon/daemon-allocator --lib` filtered to `walks::tests` passed all 8 cache tests, including pruning and concurrent writers. One separate registration test needs a second Node.

## What could have gone wrong

**Lost names.** I compared real Linux watch batches on 2,048 generated trees (seed 1401269). Each had `a/b` beside `a-b`, `a.b` and `a b`, deep descendants and two links sharing a target. I moved folders out and back or replaced them, retargeted links and removed and rebuilt subtrees. All expected writes arrived. The base and head gave identical paths and reconcile flags across 19,387 lines. Changing `Names::forget_below` in `watched.rs` to equality left a ghost write after move-out on tree index 2. That broke the random unit test too. Making the same mistake in `is_below` broke the neighbour test. Path order compares components, so neighbours do not split a subtree.

**Wrong walk.** `walks.rs:134-176` skips replacement only if every offered file matches its newest row, print and ordered lists included. `assembly/shared_walks/mod.rs:140-166` checks prints locally and takes the first match per file, not across files. Disabling the shortcut failed the inode test. Reversing encoded imports failed the byte fixture.

I ran `start`, `status --wait 45000 --json` on four Vitest files and `stop` in two real worktrees per side. I changed an import to fail, changed it back, split the trees, restarted both together and repeated with the walk files moved aside while stopped. All 17 status calls per side matched on keys, current verdicts and exits (12 zero, 5 one). The head confirmed four borrowed walks when equal and refused two when split.

I also switched versions on one store: beta.267 from its tag, head, stable 0.1.812, head, beta.267. I repeated with base replacing head, then both sequences starting and ending on base. Each pair matched across 23 calls per side (15 zero, 8 one). Store integrity checks passed. Stable changed all four keys and the result run count rose from two to four **on both sides**. Rust restored its keys without adding runs.

**Order.** `runner/shared.rs:59-61` sorts module rows stably, not roots, edges or packages. Keying pairs hashes with rows in that same order. Impact follows roots and each module's static then dynamic edges. The fixtures included a mock and setup imports whose execution order mattered. Removing the sort failed the wire test.

## Not tested

No full suite, macOS or independent timing run. The supplied minute after edits in run 53221192267 used 19.5 vs 30.5 daemon CPU seconds, then 50.7 vs 32.7 (head vs base). This does not establish a speedup or a delay in results. Measure both rounds again before claiming a saving.
