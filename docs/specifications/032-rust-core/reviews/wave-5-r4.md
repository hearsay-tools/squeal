# Wave 5 R4 review: FAIL

**FAIL 2bb42a403477bffce9e214970e0e6d394c1428f2**. One proven blocker, R3 B1. Both original reproductions are fixed. A write to the same physical patch observed under a hard link still yields a current pass where a fresh run fails at the same key. No other findings, should-fix items or nits.

`cand/032w5r4`, `7d42de6b7431ae6d1a26fce8ed2a563750482686..2bb42a403477bffce9e214970e0e6d394c1428f2`. Narrow review against `reviews/wave-5-r3.md` and `tasks/wave-5-repair-r3.md` only.

## Verification

Clean tree during probes. Linux, scratch git, committed runner bundle. From `rust/`, `cargo` and `rustc` mean `~/.cargo/bin/{cargo,rustc}`. N22 and N26 are `~/.nvm/versions/node/v{22.19.0,26.13.0}/bin/node` respectively. `squeal` is `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. Local test commands ran under `squeal hold --`.

| Command or exact-head check | Result |
| --- | --- |
| `git rev-parse HEAD origin/cand/032w5r4`; `git status --short`; `git diff --shortstat 7d42de6b74..HEAD`; `git diff --check 7d42de6b74..HEAD` | Both refs at requested SHA, clean. 12 files changed, 426 insertions, 64 deletions. No whitespace errors. |
| `squeal checks`; `squeal status --wait 60000` | Revision 0, `Returned on quiet`, tests not listed (remote dormant). Revision 1 after drafting: `the edits since revision 0 affect no test file`. Named `status --wait 60000` on the review: no verdict at 60 s, remote dormant. No Cargo verdict. |
| `cargo fmt --check -p squeal-engine` | Exit 0, no output. |
| `cargo test --locked -j 2 -p squeal-engine --test install --test keying -- --test-threads=2` | Install 7 passed. Keying 23 passed, 1 host case ignored. No failures. |
| `SQUEAL_NODE=$N22 SQUEAL_PEER_NODE=$N26 cargo test --locked -j 2 -p squeal-engine --test assembly -- --include-ignored --test-threads=2` | `49 passed; 0 failed; 0 ignored` (18.99 s). Swapped roles: `49 passed; 0 failed; 0 ignored` (19.84 s). |
| External `rustc --edition=2024 --test` with Cargo rlibs via `--extern`, `--nocapture --test-threads=1` | `review_alias` both pairings, each write spelling; `review_edges` keying fixture. Probes asserted setup and controls and printed the decisions below. Removed before commit. |
| `gh run list --commit $(git rev-parse HEAD)`; `gh run view` jobs and logs | Rust 49084810463 passed Ubuntu x64, Ubuntu arm64 and macOS 26. Rust parity 49084810500 passed, including both new reverts, ignored keying case and `linked_worktrees_follow_edits` on both pairings. Private material 49084810423 passed. |
| CI 49084844548 | Node 24 lint/typecheck/version-sensitive passed. Six Node 22 shards and Node 26 version-sensitive in progress at inspection. |

## B1 [proven, blocking] An acknowledged patch edit through another name escapes `PatchDelta`

032-51/53/54 require rejecting reverted edits. This is the linked patch from R3, with **two numbered observations of the edited file**, not a transient between observations. Paths below are relative to `rust/crates/squeal-engine/`.

1. In `tests/assembly/reverted_inputs.rs`, use `linked_patch("../other")`, `.gitignore` containing `other/*`, `other/flag.patch` containing `n` and `fs::hard_link(repo.join("other/flag.patch"), repo.join("peer"))` before registration. Leave the links intact. In `NEED_FLAG` replace `fs.existsSync('INPUT')` with `fs.readFileSync('INPUT', 'utf8') === 'y'`. Use `start(&t, "patches/linked/flag.patch", None)`, runtime observation off, no declared inputs. `wait_started`, then `hold_until(Some(10000))`.
2. Overwrite `patches/linked/flag.patch` **in place** with `y`. `reconcile()`, `step(1,1001)`, inspect `pending()`, reject `ack(token+1)`, then ack the exact token. Release `go` and wait for `seen=true`. Overwrite with `n`, reconcile, `step(2,1002)` and ack as above. Only now release `done` and call `result(&mut e, 2)`. Writing `peer` instead reproduced the same result.
3. Both hosts: token 7 revision 1 and token 8 revision 2 each changed `peer`, `ignored=false`. The update's `record.stat.inode` matched the patch's inode at both writes (159732119 on N22, 1150128868 on N26 for direct patch writes, link count 2). The observed blob hashes were `e25f1814e515` then `ef073cc45ccc` (prefixes). Run/result revisions 0/2: `Completed`, `Accepted`, **Pass, current=true**.
4. Shut down and start fresh with gates open: `seen=false`, `Accepted` **Fail at the original key** (`8f03e4fedc8b`, `f289c0a64c09` in N22, N26 order). Leave `y` on disk and start fresh: `seen=true`, pass at **different keys** (`e35df781223f`, `1ce8725ed563`). The patch is keyed. Only its spelling under `other/` is ignored, not the file's changes.

**Isolation.** Remove the ignore: both names reach both revisions, `Stale`, no states or transitions, failing retry at the original key. Keep the ignore but make `peer` a separate file with identical initial bytes and edit only `peer`: `seen=false`, accepted failure, no spurious barrier. In `tests/keying/fixture.rs` with `bun.lock`, `add("a", &[])`, `patches/linked -> ../redirect -> <absolute store/target>`, ignored `store/target/*` and `store/peer` hard-linked to `store/target/flag.patch`, call `stage`, `impact`, `accept`, `index` after each operation. Setting the peer mtime to the Unix epoch gave `touches=["store/peer"]`, then `y` and `n` gave revisions 1 and 2. All three had `moved=[] affected=[]` even though the key changed and reverted. Without the ignore all three affected A. A separate sibling and a no-op affected none.

**Cause and repair.** `src/install/mod.rs:22-27,135-147` traces directory walks. Ordinary patch files go straight to `read` in `../squeal-keys/src/packages/mod.rs:230-245`. `src/keying/index.rs:57-94,200-205,227-239` matches names and prefixes only. No `peer` match reaches the ack latch at `src/assembly/writer.rs:164-175`. Keep physical identity evidence from the rooted patch file reads, not just directory paths. Match changed and touched aliases against old and staged file evidence, or conservatively bar that project's readers when aliasing cannot be excluded. Keep identity out of D3 bytes. Require stale, empty states and transitions, then failing retry on both hosts. Keep distinct-inode sibling and no-op controls.

## What fits and what remains

- **R3 case 1:** `../missing/../other`, then empty `missing/`, native add/delete, `seen=true`, revisions 0/2. **Case 2:** ignored `other/*`, only B names `other/`, two acknowledged passes without changes, touches or numbers, revisions 0/0. Both hosts: stale (both files in case 2), no states or transitions, queued under hold. A retried at its original key, failed and stayed current on unchanged reconciliation.
- `src/install/root.rs:33-53,113-159` keeps pending suffixes across links and marks interrupted walks unbounded without normalizing past an obstruction. Missing and non-directory hops, cycles, escapes, logical digest names, parent replacement and multi-hop redirects passed. `src/keying/index.rs:175-186` includes moved listings without direct readers. Root, ancestor and nested moves affected the patch project, not its peer. Resolved sibling listings stayed clear. Direct reverts, unchanged, unrelated and shared-tier controls passed. B2–4 stayed green in assembly, not re-reviewed.
- No claim about changes wholly unseen by ledger and listings. No local macOS pairing, pnpm gates, plugin build, full suite, live store or heavy run. `@scheduler`, `@ff`, `@worktrees` await the Wave 10 launcher on boat.dev.
- Wave 6 inputs unchanged: compute impact on the prior index, commit even unnumbered updates before exact ack, retain flight barriers through rekey and publish only accepted keyed results. Preserve `inventory_inputs()` with matching complete rows. Durable association and crash recovery remain Wave 6 work. No new polling or child budget.
