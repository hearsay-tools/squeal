# Wave 5 R5 review: FAIL

**FAIL c9194a9b3716972a527575d4b6fb5c07f727a00b**. One proven blocker, R4 B1. Both original write spellings now go stale. If the patch takes a new inode after selection, acknowledged edits to that inode through a new hard link can still produce a current pass at a failing key. No other findings, should-fix items or nits.

`cand/032w5r5`, `2bb42a403477bffce9e214970e0e6d394c1428f2..c9194a9b3716972a527575d4b6fb5c07f727a00b`. Only `reviews/wave-5-r4.md` B1 and `tasks/wave-5-repair-r4.md`.

## Verification

Clean Linux tree, scratch git and the committed host. From `rust/`, Cargo and rustc are under `~/.cargo/bin`. Host runs set `SQUEAL_NODE` and `SQUEAL_PEER_NODE` to the absolute paths expanded from `~/.nvm/versions/node/v22.19.0/bin/node` and `~/.nvm/versions/node/v26.13.0/bin/node`, then swapped them. Both `-v` outputs matched. Local tests ran under `~/.codex/plugins/data/squeal-hearsay/bin/squeal hold --`.

| Command or exact-head check | Result |
| --- | --- |
| `git rev-parse HEAD origin/cand/032w5r5`; `git status --short`; `git diff --shortstat 2bb42a40..HEAD`; `git diff --check 2bb42a40..HEAD` | Both refs at requested head. Clean, 10 files changed, 305 insertions, 10 deletions. No whitespace errors. |
| `squeal checks`; `squeal status --wait 60000` | Revision 0 and revision 1 after the draft: `Returned on quiet`, edits affect no test file; tests not listed (remote dormant, no local dependencies). No Cargo verdict. |
| `cargo fmt --check -p squeal-engine` | Exit 0, no output. |
| `cargo test --locked -j 2 -p squeal-engine --test install --test keying -- --test-threads=2` | Install 7 passed. Keying 24 passed, 1 ignored. No failures. |
| `cargo test --locked -j 2 -p squeal-engine --test keying -- --ignored --test-threads=1` | `bundled_session_rekeys_after_host_invalidation` passed on each pairing. |
| `cargo test --locked -j 2 -p squeal-engine --test assembly -- --include-ignored --test-threads=2` | Each pairing `52 passed; 0 failed; 0 ignored` (21.28 s, 21.83 s). |
| External `rustc --edition=2024 --test` with Cargo rlibs via `--extern`, `--nocapture` | Eight real-host scenarios per pairing, one two-project keying probe. Observations below. Throwaways removed. |
| `gh run list --commit $(git rev-parse HEAD)`; `gh run view` jobs and logs | Rust 49090376468 passed Ubuntu x64, Ubuntu arm64 and macOS 26. Rust parity 49090376573 passed, including all three `patch_alias` tests twice. Private material 49090376581 passed. CI 49090403947: Node 24 lint/typecheck/version-sensitive and Node 26 version-sensitive passed; six Node 22 shards in progress at inspection. |

## B1 [proven, blocking] The flight compares moving aliases only to the old patch inode

The repair brief explicitly covers new aliases after selection and replacement. This violates 032-51/53/54: the ledger saw **both writes** on the inode that supplied the patch at completion. Paths below are relative to `rust/crates/squeal-engine/`.

1. Use `tests/assembly/patch_alias.rs`'s `overwrite` setup, but start **without** `peer`. Keep `other/*` ignored, `patches/linked -> ../other`, `flag.patch` containing `n`, runtime inputs off, no declared inputs. Wait for `started`, capture the key, hold until 10000.
2. Write `n` to `other/new`, rename it over `other/flag.patch`, then hard-link the replacement to `peer`. Leave that link intact. `reconcile`, `step(1,1001)`, inspect `pending`, reject `ack(token+1)`, then ack the exact token. Revision 1 adds `peer` with `n`.
3. Write `y` in place via `peer`. Repeat the pass at `(2,1002)`. Release `go` only after ack. Wait for `seen=true`. Write `n` via `peer`, repeat at `(3,1003)`, then release `done` and call `result(&mut e, 3)`. Repeat using `patches/linked/flag.patch` for both writes.
4. Both hosts, both spellings: tokens 6/7/8, revisions 1/2/3, sole changed name `peer`, not ignored. The staged inode equalled the patch inode each time and remained so through completion. Blob prefixes `ef073cc45ccc`, `e25f1814e515`, `ef073cc45ccc`. The ignored rename had no separate ledger row. The alias addition and both content changes did. This is not a transient change wholly between observations.

| Host | Selected -> replacement inode (peer writes) | Run/result 0/3 | Fresh `n` at original key | Fresh `y` |
| --- | --- | --- | --- | --- |
| 22.19.0 | 609931619 -> 609931627 | Completed, Accepted, `[Pass, Pass]`, current, Settled | Fail `8f03e4fedc8b` | Pass `e35df781223f` |
| 26.13.0 | 1168187104 -> 1168187072 | Same false pass | Fail `f289c0a64c09` | Pass `1ce8725ed563` |

No retry was queued. Fresh runs used a new engine with empty seed and gates open. A second variant starts with an independent `peer` containing `n`. Hard-link it to `other/new` and rename over the patch under hold. Ack the resulting unnumbered `peer` touch, then the two writes as revisions 1 and 2. Same false pass at 0/2 and fresh failure on both hosts.

**Isolation.** With `tests/keying/patches.rs`'s two projects, `work/app/patches -> ../../store/target`, ignored `store/target/*`, adopt `store/peer` as above. Compare `impact` on the selection index and on an index refreshed after each accepted pass. No moved listings. Both miss the initial touch. For `y` and `n`, selection returned `[]` twice, refreshed returned only `app:a` twice. A's key went `28bd086ccec3 -> 4572d822a24d -> 28bd086ccec3`. On the refreshed index, replacing the peer with an equal-byte independent file, relinking it and deleting it gave Touch, Touch, Delete, each only A. No-op affected neither. I held the original file open in this probe to exclude inode reuse after an initial run also hit the old index on replacement.

**Cause.** `src/keying/index.rs:69-95,116-129,265-276` checks both sides of the *ledger* movement, but only one set of *patch* identities. `src/assembly/drive.rs:92-107` defers rekey while the call is active. The old index therefore never matches the replacement. `src/assembly/writer.rs:164-175` latches no barrier. `src/keying/reads.rs:288-303` records the new inode on rekey, but `src/assembly/plan.rs:166-201` replaces the inventory without barring that project's flight on identity change. Completion compares logical keys, which reverted (`drive.rs:249-282`).

**One-worker repair.** Compare bounded project patch identity evidence across the flight, before replacing the index at publication and at final refresh. Latch a project-local barrier on changed identity or an observed delta whose aliasing cannot be excluded, even with equal logical bytes. Keep it through result acceptance. Do not retain an edit history or change D3 bytes. Require both variants above to go stale with no states or transitions, queue under hold and retry to failure at the original key. Keep the unrelated project and unchanged controls clear.

## What fits and limits

- Original R4 setup with the link present at selection, both hosts and spellings: tokens 7/8, revisions 1/2, `seen=true`, Completed, Stale, zero states and transitions, not current, Queued. Release gave Accepted Fail at the original keys above. Adding the link after selection **without** replacing the patch also worked (0/3). An equal-byte independent peer edited twice and two unchanged passes with a linked peer both gave `seen=false`, Accepted Fail, current, Settled, no spurious retry.
- `src/install/mod.rs:30-42,123-139,228-250` takes the inode from the descriptor supplying the bytes regardless of link count. At most 65,536 distinct inodes per project observation; zero or overflow falls back to conservative impact. Moving inode zero matches any nonempty patch set. Per-pass evidence uses changes and touches, not seeds or unchanged rereads. No key encoder, wire or store changes. Equal inode numbers on different devices can over-invalidate. Bound and zero branches inspected, not stress-tested.
- No claim about entirely unseen edits. No local macOS, pnpm gates, plugin build, full suite, live store writes or benchmark. `@scheduler`, `@ff`, `@worktrees` await the Wave 10 launcher on boat.dev. Wave 6 still needs prior-index impact before exact ack, including unnumbered passes, and only accepted evidence published after commit. No new polling or child budget.
