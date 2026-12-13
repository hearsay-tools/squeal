# Wave 5 R3 review: FAIL

**FAIL 7d42de6b7431ae6d1a26fce8ed2a563750482686**. One proven blocker: R2 B1 still allows a current pass where a fresh run at the same key fails. Two reproductions below. B2 and B3 closed at the Wave 5 boundary. B4 stays closed. No new should-fix or nits.

`cand/032w5r3`, `b8fe6cf15bf494cb5562bd0652c52c9f58a6367c..7d42de6b7431ae6d1a26fce8ed2a563750482686`. Narrow review against `reviews/wave-5-r2.md`, `tasks/wave-5-repair-r2.md` and the `fd9b93ecc0` test correction. No later code reviewed.

## Verification

Clean tree during checks. From `rust/`, `cargo` and `rustc` mean `~/.cargo/bin/{cargo,rustc}`. N22 and N26 are `~/.nvm/versions/node/v{22.19.0,26.13.0}/bin/node`, respectively. `squeal` is `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or exact-head check | Result |
| --- | --- |
| `git rev-parse HEAD origin/cand/032w5r3`; `git status --short`; `git diff --shortstat b8fe6cf15..HEAD`; `git diff --check b8fe6cf15..HEAD` | Both refs at the requested SHA. Clean. 21 files changed, 749 insertions, 102 deletions. No whitespace errors. |
| `squeal checks`; `squeal status --wait 60000` | Revision 0, `Returned on quiet`, `tests not listed: remote dormant`. After drafting: revision 1, `the edits since revision 0 affect no test file`. No affected Cargo verdict. |
| `cargo fmt --check -p squeal-engine -p squeal-watch` | Exit 0, no output. |
| `cargo test --locked -j 2 -p squeal-watch --test native -p squeal-engine --test install --test keying --test revision` | Linux: native 8, install 7, keying 21, revision 7 passed. No failures. One ignored keying host test. |
| `SQUEAL_NODE=$N22 SQUEAL_PEER_NODE=$N26 cargo test --locked -j 2 -p squeal-engine --test assembly -- --include-ignored --test-threads=2` | `47 passed; 0 failed; 0 ignored` (17.77 s). Swapped roles: `47 passed; 0 failed; 0 ignored` (18.46 s). |
| External `rustc --edition=2024 --test` with Cargo rlibs via `--extern`, `--test-threads=1 --nocapture` | Scratch git, assembly helpers and committed host on Linux, both pairings. Additional `keying::Fixture` impact probe. The counterexamples print decisions, not assertions that they are correct. Probes removed. |
| `gh run list --commit $(git rev-parse HEAD)`; `gh run view` jobs and logs | Rust 49082084906 passed Ubuntu x64, Ubuntu arm64 and macOS 26. Rust parity 49082084911 passed including `status-pin.test.ts` (3), the R3 host cases and `linked_worktrees_follow_edits` on both pairings. Private material 49082084940 passed. |
| CI 49082121302 | Node 24 lint/typecheck/version-sensitive and Node 26 version-sensitive passed. Six Node 22 shards in progress at inspection. |

Unverified locally: no macOS host pairing, pnpm gates, plugin build, full suite, live store or heavy runs. No `@scheduler`, `@ff` or `@worktrees` comparison: `tasks/wave-5.md` defers these to the Wave 10 launcher on boat.dev.

## B1 [proven, blocking] Physical patch changes can still escape the flight barrier

032-51/53/54 require rejecting edits reverted mid-run. The exact R2 case now goes stale. The new physical dependency set can still miss a **numbered, acknowledged** patch change. It also ignores a directory-only change already observed by listing. Neither repro needs a swap between polls or any Wave 6 persistence. Paths below are relative to `rust/crates/squeal-engine/`. Key prefixes are in host order N22, N26.

### 1. A previously missing link component becomes an empty directory

1. Copy `tests/assembly/reverted_inputs.rs::reverted_linked_patch`. Keep its empty `other/`, npm lock, warm baseline, runtime observation off and `Seed::default()`. Change only the link to `patches/linked -> ../missing/../other`. `missing/` does not exist. This is a relative, in-root link. Its first lookup fails before `..` can be traversed.
2. Call `start(&t, "patches/linked/flag.patch", None)`. Pump at 0 until `tmp/started`. Call `hold_until(Some(10000))`, then `create_dir(repo.join("missing"))`. Leave that directory empty. Call `revert(&t, &mut e, "other/flag.patch")`. No manual reconciliation. The link now resolves. No edit to the link itself.
3. On both hosts, token 6: revision 1 added `other/flag.patch`, `ignored=false`. Release `go`; `seen=true`. Token 7: revision 2 deleted the same path, `ignored=false`. Both acked before `done`. At 210 ms: run revision 0, result revision 2, `Completed`, `Accepted`, **Pass, current=true**.
4. Shut down. Fresh registration, gates still open: `seen=false`, `Accepted`, **Fail at the same key** (`2e60cc646b7b`, `b4bd555acc14`). Recreate the physical file with `y` and start fresh: `seen=true`, pass at different keys (`ad735cb37e33`, `ec75dd54c983`). This is a keyed patch, not an arbitrary untracked read.

`src/install/root.rs:103-110` records `missing` and returns on `ENOENT`. The prefix is not conservative when the remaining path leaves it. Git has no file row for the empty directory. Neither physical edit matches `missing` or `patches` in `src/keying/index.rs:158-168,190-205`. The writer therefore never bars the reader (`src/assembly/writer.rs:164-175`). Rechecking the restored endpoint cannot recover this evidence.

### 2. A directory membership change reaches only the explicit listing reader

Use the original `../other` link. Add `.gitignore` containing `other/*` and a passing `b.test.mjs` in `app`. Seed only `observed: [{testFile:{project:"app",path:"b.test.mjs"},paths:[],directories:["other"]}]` in the report shape used by `tests/assembly.rs::directory_only_pass_bars_even_a_reverted_listing`. This is supplied listing evidence, not a claim that node:test itself records `readdir`.

At ready `request` both files together until 10000. At `started` hold admission. Create `other/flag.patch`, `reconcile()`, `step(1,1001)`, ack. Release `go`, wait for `seen=true`. Delete the patch, reconcile, step and ack again. Release `done`. Both passes were unnumbered, zero file changes. Both hosts: B `Stale`, A `Accepted` pass and current. Fresh A failed at the same keys as in case 1. Leaving the patch present again changed A's keys to the second pair.

This is not speculation about an unseen ignored edit. In `tests/keying/fixture.rs` with the same install, link and ignore, `add("a", &[])`, `add("b", &["other/"])`, `pass()` and `index()`, staging each change printed `moved ["other/"]`, `affected [b]` both ways. A's intermediate key changed and reverted. `src/keying/index.rs:133-145` sends `pass.moved()` only to listing readers. It builds the physical patch prefixes **after** that loop, solely from changed or touched files.

**Repair scope:** one owner for patch impact. Keep unresolved traversal evidence when a missing prefix cannot bound the rest of the walk. Revalidate it against acknowledged passes or conservatively bar that project's readers when uncertain. Do not normalize through missing components or bypass rooted link checks. Match observed directory moves against physical patch membership too, independently of explicit listing readers. Preserve logical digest names. Require stale with no states or transitions, then a failing retry at the original key in both cases. Retain the unrelated sibling and unchanged controls.

## What fits

- **B1 direct controls:** declared and direct patch reverts, R2's empty linked target and an extra two-hop alias via an absolute in-root redirect all went stale, then failed on retry. Unchanged reconciliation, unrelated edits and unaffected shared-tier siblings passed. The keying tests also cover replacing a parent with a link and distinguishing a sibling of the target directory.
- **B2 closed:** `src/assembly/executable.rs:61-125,157-176,201-222` keeps negative candidates, executable metadata and direct interpreter chains. Polls recheck metadata and access, not child probes. `src/assembly/writer.rs:61-80` checks after token validation. Missing-interpreter fallback 22 → 26 → 22 gave pass, pass, fail with the expected project versions and constant host identity. Restored failure matched fresh. Unchanged reuse, direct command, cwd/empty PATH component, grant, delayed revision, inventory and result ack cases passed. Extra probe: make the missing early interpreter available only at inventory ack, remove before the next step. Stale, no states or transitions. Replace the early command with N26 at the retry's result ack. Known history, not current. Next inventory reported v26.13.0 and the next result became current.
- **B3 closed at the API:** `src/assembly/writer.rs:32-48`, `src/assembly/mod.rs:170-177`, `src/revision/mod.rs:83-99,214-249`. The pending inventory exports raw exact names. Matching membership plus complete rows distinguishes absence from no evidence. Restored absence is unknown until ack. Stopped recreation matched live at revision 2, queued then accepted. Unchanged presence and absence, cold start, discovery-time edit, removal and mismatched seeds passed. Extra revision-0 snapshot without the ignored lock: re-add reached revision 1 (`1e745f61403d`, `a501536b9f21`); same rows without membership stayed lookup-only at 0. Separately, add a new `cwd: "sub"` project while stopped. Revision 1 contained only config and `sub/test.test.mjs`. The genuinely new ignored subproject lock entered inventory through unnumbered updates.
- **B4 stays closed:** `lost_root` produced one retryable `Lost`/`Stale` batch while the root was absent. No states or transitions, no tier release until exact ack, no duplicate, recovery accepted.
- **Watcher:** `gh run view 49054409067 --log-failed` shows macOS `native.rs:90` rejected `["escape", "nested", "ignored/input"]`. `fd9b93ecc0` changes only `squeal-watch/tests/native.rs:89-96`. `until` still requires `ignored/input`; only the two exact boundary entries are also allowed, never descendants. The case passed on all three exact-head runners.
- **D3/D10/D14:** no schema, key format, protocol, fingerprint, TypeScript or status changes. Physical paths and executable stamps are invalidation evidence, not digest inputs. Verified host identity stays separate from the project probe and the CLI pin check. CLI parity ran on Node 22, not both host roles.

## Limits and Wave 6 inputs

An unchanged wrapper selecting another backend or a swap wholly between observations remains a plausible risk, not a demonstrated B2 failure. No new should-fix or nits. Original S1 (file versus summed case estimates) stays deferred.

1. One owner per canonical root, fresh incarnation, explicit executable, environment and private temp. Drive `step_with` on input, wake and ack, including writer delays. Bound same-time turns. Runner polls 5 ms, native queue 25 ms, reconcile 30 s. Git 5 s per call, discovery 30 s, close 2 s. Track `active_tier()` through result ack.
2. Copy one `pending()` token outside transactions. Resolve ids on this engine. Commit revision and updates together, even for stat-only passes. Ack no-ops too. Replace inventory, merge `learned()` idempotently and persist only accepted keyed results with both revisions. Retry unchanged on rollback. Commit before exact ack or notification. History alone does not establish currentness.
3. Copy `inventory_inputs()` **while inventory is pending**. Replace, never union, exact membership. Wave 6 must prove its association with complete `file_hashes` from the same commit sequence, including crashes between revision and inventory writes. Worktree and revision equality alone cannot prove this. Restore `Seed::exact=None` if untrusted; then a stopped ignored re-add may remain lookup-only. Durable association and crash recovery are explicitly deferred, not a B3 failure in this range.
