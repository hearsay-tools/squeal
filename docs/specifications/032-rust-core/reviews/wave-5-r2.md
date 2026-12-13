# Wave 5 repair review: FAIL

**FAIL b8fe6cf15bf494cb5562bd0652c52c9f58a6367c**. Three proven blockers. B1 and B2 can still report a current pass at the exact key that fails fresh. B3 can lose a real edit across restart, without claiming a false pass. B4 closed. No new should-fix or nits. S1 estimates stays with Wave 6.

`cand/032w5r2`, `5b05364aede083efc5aebc0e16f73b3a204f98f0..b8fe6cf15bf494cb5562bd0652c52c9f58a6367c`. Only the repairs in `tasks/wave-5-repair.md` against `reviews/wave-5.md`. No later commit reviewed.

## Verification

Clean candidate during checks. From `rust/`, `cargo` and `rustc` below are in `~/.cargo/bin`. `N22` and `N26` are the absolute paths to `~/.nvm/versions/node/v{22.19.0,26.13.0}/bin/node`, respectively. `squeal` is `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or exact-head check | Result |
| --- | --- |
| `git rev-parse HEAD origin/cand/032w5r2`; `git status --short`; `git diff --shortstat 5b05364ae..HEAD`; `git diff --check 5b05364ae..HEAD` | Both refs at the requested tip. Clean. 18 files changed, 1178 insertions, 31 deletions. No whitespace errors. |
| `squeal checks`; `squeal status --wait 60000` | Revision 0, `Returned on quiet`, `tests not listed: remote dormant`. After drafting, `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/wave-5-r2.md` timed out at 60 s without a verdict. Pathless wait at revision 1: `the edits since revision 0 affect no test file`, remote still dormant. No affected Cargo verdict. |
| `SQUEAL_NODE=$N22 SQUEAL_PEER_NODE=$N26 cargo test --locked -j 2 -p squeal-engine --test assembly -- --include-ignored --test-threads=2` | `40 passed; 0 failed; 0 ignored` (13.91 s). Same command swapping the paths: `40 passed; 0 failed; 0 ignored` (14.69 s). |
| External `rustc --edition=2024 --test` with `--extern` pointing to those Cargo rlibs; `--test-threads=1 --nocapture` | Real bundled host in scratch git, Linux. B1, B2, B3 restart and uninterrupted control below with each host. Additional removal and combined B2/B4 probes with N22. Probes printed observations, not assertions that this behavior is correct. Removed before filing. |
| `gh run list --commit $(git rev-parse HEAD)`; `gh run view` jobs, `--log`, `--log-failed` | Rust parity 49054409037 passed, including the four modules and `linked_worktrees_follow_edits` in both pairings. Private material 49054409024 passed. Rust 49054409067 passed Ubuntu x64 and arm64. macOS 26 fmt and clippy passed, Cargo test failed: `squeal-watch/tests/native.rs:90`, `exclusions_can_change_and_never_grant_a_symlink_or_nested_checkout`, `["escape", "nested", "ignored/input"]`. Proven CI failure outside the repair diff, not counted as a repair blocker. |
| CI 49054429498 | Node 24 lint/typecheck/version-sensitive and Node 26 version-sensitive passed. Six Node 22 shards pending at inspection. |

Unverified: no macOS real-host pairing here. No local pnpm gates, plugin build, full suite, live store or heavy runs. No `@scheduler`, `@ff` or `@worktrees` comparison: `tasks/wave-5.md` defers those to the Wave 10 launcher on boat.dev. The old red observations come from the prior review. All observations below are on this candidate.

## Proven blockers

Paths below are relative to `rust/crates/squeal-engine/`. Reuse `tests/assembly.rs` helpers, default seed unless specified, and ack each token including no-op passes. Key prefixes are in host order N22, N26.

### B1 [proven] A reverted patch through a linked directory still passes (032-51, 53)

1. Use `tests/assembly/reverted_inputs.rs`'s `reverted_install_patch` with the same npm lock, runtime observation off and no declared inputs. Create empty `other/` and `patches/linked -> ../other` before startup. This is the supported in-root alias from `reviews/wave-4-r2.md`, B1.
2. Call `start(&t, "patches/linked/flag.patch", None)`. At `executing` hold until 10000. Call `revert(&t, &mut e, "other/flag.patch")`. The test reads the logical path. Create and delete the physical file. Native events only. Both revisions reached the writer, with `seen=true` between them.
3. Both hosts at 210 ms: run revision 0, result revision 2, `Completed`, `Accepted`, `Pass`, `current=true`. Fresh registration on the same final tree with gates open: `seen=false`, `Accepted`, **Fail at the same key** (`2e60cc646b7b`, `b4bd555acc14`). Leave the patch present and start fresh: `seen=true`, pass at a **different** key (`ad735cb37e33`, `ec75dd54c983`). This is keyed install evidence, not an arbitrary test read.

`src/assembly/writer.rs:146-157` now latches affected tier members, but `src/keying/index.rs:153-175` sees neither a selected path nor a `patches` component in `other/flag.patch`. `../squeal-keys/src/packages/mod.rs:202-249` follows the link for hashing. The install comparison at `src/assembly/drive.rs:263-276` sees only the restored endpoint. No barrier reaches `src/assembly/run.rs:252-257`.

**Repair:** retain physical patch dependencies from the rooted install observation for invalidation, including directory membership under an empty linked target and the links themselves. Keep logical names for D3 hashes. Latch their readers on ack. Require this case to go stale with no states or transitions, then fail on retry. Keep an unrelated-directory control.

### B2 [proven] The first executable on PATH need not be the one Node runs (032-54, D3/D14)

1. Use `tests/assembly/project_node.rs`'s `project(&t, "node")` and `which` test. Keep the warm baseline. Set the project `env.PATH` to `early:late` in the root. Create `early/node`, mode `0755`, containing just `#!/definitely/no/such/interpreter\n`. Point `late/node` at N22. Do not change the first file, PATH, policy or host.
2. Baseline `n=1`: accepted on v22.19.0. Atomically repoint `late/node` to N26, set `n.mjs` to `export default 2;`, `reconcile()` and drive at 1. Both inventories still reported `runner_version=v22.19.0`; `tmp/version` said **v26.13.0**, `Accepted`, pass. `node_version` correctly stayed at the fixed host version in each pairing.
3. Restore only `late/node` to N22. Reconcile at 2 through ready: revision 2, `Settled`, `current=true` at the revision 1 key. Fresh start: v22.19.0, `Accepted`, **Fail at that key** (`50003cafa78c`, `21ae49b5cfbf`). No swap between polls or changing wrapper backend needed.

`src/assembly/executable.rs:33-48,87-101` stops at a regular file passing `EXEC_OK`. The first file passes that check but its interpreter is missing. In both runs the actual launch falls through to the second candidate. The unchanged first stamp satisfies every check, including `src/assembly/writer.rs:47`. The retained host keeps the original successful project probe (`src/runners/node-test/adapter-project.ts:65-76,141-160` at repository root). A correct host handshake does not prove which command ran.

**Repair:** do not certify selection from the first permission check. Track the usable fallback candidates and precedence changes through completion and ack, or fail closed where resolution cannot be proved. Cover the missing-interpreter case with the two fixed hosts. Preserve D14 host fields, project build/version encoding and the unchanged wire. Avoid spawning a child per poll.

### B3 [proven] Recreating a previously observed ignored lock while stopped loses the edit (032-52, 54)

1. Start `tests/assembly/ignored_seed.rs`'s `clean()` fixture, default lookup-only. At ready remove `node_modules/.package-lock.json`, reconcile, drive through the accepted result and ack it. Ledger `Absent`, revision 1, `Settled`, `current=true`.
2. Save `Seed` with that revision, `present()` path/record pairs, the file and its acknowledged `Known`, and `learned()` captured at the result token. Shut down. Recreate the lock with `INITIAL` and `restart` with a fresh incarnation.
3. Ready: `Present`, keys changed from `cb9b9011d95f` to `1e745f61403d` and `49bb44fe697e` to `a501536b9f21`. Both stayed at **revision 1**, `phase=None`, `current=false`, old known key, no tier on the next step. The same recreation without shutdown, followed by reconcile, gave the same new keys at **revision 2**, `Queued`, then `Accepted`. The reverse direction, removing a present lock while stopped, did queue on restart (N22).

This breaks the repair brief's “changes while stopped” control. It does not publish an old pass as current. `NOTES.md:31-35` documents that absences are not persisted. The regression is the new choice to suppress the addition on that evidence gap, not the lack of a stored row. `src/revision/batch.rs:79-84` deletes the row on absence. `src/assembly/mod.rs:76-83` carries no exact absent membership. `src/listing/mod.rs:184-191` now seeds every excluded extra, so `src/revision/mod.rs:205-213` treats this acknowledged absence as never observed. No numbered change reaches `src/assembly/plan.rs:184-196`.

**Repair:** carry positive evidence of previously observed absent exact inputs across the registration boundary, for example from trusted prior inventory membership and its matching rows. Restore by raw path, not local id. Diff those absences; keep genuinely new ignored discoveries unnumbered. Add the paired recreation and clean-start controls. Do not infer prior absence from a missing row alone or change frozen storage silently.

## What fits and what remains uncertain

- **B1 original cases fixed.** Both direct reverts complete at equal endpoint keys but are stale without states or transitions. The retry stays queued under hold and fails at the same key on release. A subsequent unchanged pass stays current. The directory-only barrier, unrelated `other.md` edit and shared-tier sibling controls pass. `Index::impact` includes listing readers in `affected` before the new latch.
- **B2 original cases fixed.** Direct `./tool` switches and restores, relative PATH with project cwd and an empty component, unchanged host reuse, external replacement and a change inside grant pass. `drive` checks before the pending gate, at keying and completion; `ack` checks after token validation. A change seen during a delayed revision or at inventory ack survives a revert. Loss of the executable at result ack leaves history, not current evidence. No D3 format, protocol, schema or D14 fingerprint change in the diff.
- **B3 original cases fixed.** Cold and restored unchanged ignored locks stay lookup-only. A changed present row while stopped, live edit/removal and an edit between discovery read and ack with reconciliation do dispatch. Restored ignored rows remain unverified until membership resolves; `src/listing/views.rs:114-119` skips them in recursive expansion.
- **B4 closed.** `src/assembly/drive.rs:60-65`, `src/assembly/run.rs:243-260` and `src/outcomes/mod.rs:169-210` settle no-report loss before recovery. Completed evidence still calls `observe(flight)?` before removal. `lost_root` gets one `Lost`/`Stale` token at 1001 ms while renamed, same sequence and timestamp at 2002, no states or transitions, wrong and repeated ack rejected, tier released only on ack, recovery accepted. Extra N22 control: hold a revision token, move the root containing `./tool`, release the blocked child, then ack the revision. Still `Lost`/`Stale`, zero states and transitions, tier held then released, queued and not current, retry accepted after restore.
- **Plausible risk, not a finding of false current:** as `src/assembly/NOTES.md` notes, unchanged wrapper metadata or a swap entirely between observations can hide a different backend. No such race was needed above. No proof of atomic filesystem snapshots.

## Wave 6 handoff

Keep the original drive and writer order: step on input, wake and ack, including during writer waits (5 ms runner poll, 25 ms native queue, 30 s reconciliation). Copy a single pending token outside transactions, commit before exact ack, retry unchanged on rollback. Treat accepted history separately from current status. Preserve observed sets and resolve B3's restart evidence before relying on `Seed` for edit admission. Keep S1 separate. The macOS CI failure needs independent disposition before landing.
