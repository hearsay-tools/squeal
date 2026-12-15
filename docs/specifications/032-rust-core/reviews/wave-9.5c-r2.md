# FAIL b2c7d28344822ce4e40720ef2a28e85afe817ca1

Wave 9.5c R2, `cand/032w9.5c`, rows 032-297 through 032-300. **2 proven blockers, 0 should-fix, 0 nits.** The six [R1](wave-9.5c.md) reproductions are addressed under normal registry I/O. The [repair](../tasks/wave-9.5c-repair.md) still loses a successor's lease on a failed read and can publish or abandon an unrecorded machine on a failed write. Both are lifecycle failures, not D15 wording differences.

## Verification

`GIT_NO_REPLACE_OBJECTS=1`. Reviewed `dfdcf2edba..b2c7d28344` (36 files, +848/-114) against R1. Checked the full slice from `bfab4156ef`. Clean review worktree and independent Linux x64 boat.dev checkout at the same commit. Output excerpts:

```text
git rev-parse HEAD                      b2c7d28344822ce4e40720ef2a28e85afe817ca1
git diff --shortstat bfab4156ef..HEAD   113 files changed, 15349 insertions(+), 23 deletions(-)
git diff --check bfab4156ef..HEAD       exit 0
git diff --check dfdcf2edba..HEAD       exit 0
git diff --name-only bfab4156ef..HEAD -- src plugins   (empty)
pnpm install --frozen-lockfile          exit 0, pnpm 12.15.0
pnpm run lint                           Checked 5490 files. No fixes applied. 3 warnings, 2 infos, exit 0
pnpm run typecheck                      exit 0
pnpm run build                          exit 0
git status --short                      (empty)
pnpm run check:board                    161 files, 330 open and Triage rows, ok
pnpm run check:private                  15349 added lines in 113 files over bfab4156ef12a59525eda597e0850f4b59d75440, ok
cd rust                                 rustc 1.100.1
~/.cargo/bin/cargo fmt --check          exit 0
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings   exit 0
~/.cargo/bin/cargo tree --locked -p squeal-remote   host 239 lines
  --target x86_64-unknown-linux-musl     239 lines
  --target aarch64-unknown-linux-musl    241 lines
  --target aarch64-apple-darwin          253 lines, security-framework 3.7.0
grep -Ec 'openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper'   0 on each tree
rg 'rustls-native-certs|openssl-probe|schannel' Cargo.lock    no matches
~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
Node 26.13.0  real TMPDIR               318 passed; 0 failed; 0 ignored; 14.30s
Node 26.13.0  symlink                   318 passed; 0 failed; 0 ignored; 13.23s
Node 22.19.0  real                      318 passed; 0 failed; 0 ignored; 12.29s
Node 22.19.0  symlink                   318 passed; 0 failed; 0 ignored; 12.47s
```

Fresh scratch `HOME` and `TMPDIR` per cell. All four boundary tests passed in each. Target trees are dependency checks, not musl builds. `check:private` also passed with explicit base `bfab4156ef`; local denylist empty. `squeal status --wait 60000 $(git diff --name-only bfab4156ef..HEAD)` at revision 0: `test/policy/board-layout.test.ts` current, no known failures. No closure for Rust, briefs or review. Worktree: 1 unknown of 2892. No local full Vitest suite. No benchmark: unshipped library, no running daemon, store, scheduler, harness hook or delivery change.

### Exact-commit CI

`gh run view <id> --json name,headSha,status,conclusion,attempt,jobs` and `gh api repos/hearsay-tools/squeal/actions/jobs/<job>/logs`:

- Private material `49575550078`: success, attempt 1.
- Rust `49575550473`, attempt 1 failed: Ubuntu x64 passed. Ubuntu ARM job `152652476246` failed before `remote`: `squeal-daemon --lib`, `marked_child_wait_cannot_follow_an_engine_but_can_cancel_after_arrival`, `tests/service/fast/dispatch.rs:84:66`, `unwrap()` on `Err(Conflict)`. 265 passed, 1 failed, 126 ignored, exit 101. No daemon diff or demonstrated link to the repairs. This is separate CI evidence, not a third finding.
- macOS 26 `152652476396` passed. The log shows `Compiling security-framework v3.7.0`, `providers_core::proxy::launcher_certificate_overrides_cannot_change_system_roots ... ok`, and `314 passed; 0 failed; 0 ignored` for `remote` (40.06 s). This exercised native discovery, not a live corporate endpoint.
- Rust parity `49575549693`: attempt 1 failed. Parity tests passed. Job `152652460647` then failed in the unchanged daemon `store_and_engine` test `hook_read::first::fresh::changed_revision_refuses_even_with_identical_keys` at `tests/common/engine/journal.rs:141:61`: `DatabaseBusy` (261), `database is locked`. 76 passed, 1 failed, exit 101. No link to the remote delta established.

## Blockers

Paths relative to `rust/crates/squeal-remote/src/`. Independent scratch programs compiled with `rustc --edition 2024` against the candidate's test-build rlibs. Real `share_machine` and `command` hooks, separate worktree roots, one temporary home, unprivileged user. No live machines. The hook answer was `{"v":1,"id":"box","destination":"box","sleepOnIdle":true}`. Gates were files outside the worktrees. No product or test changes.

### R2-B1 · proven · 032-300: a refused wake still erases the successor's lease

`machine_share/loss.rs:110-130`, called from `machine_share/acquire.rs:129,196-202`. The new `edit_owned` returns `false` for a missing row, but **false does not cancel the write**. `registry/store.rs:31-44,157-183` returns empty rows plus `problem` on a read error. `Registry::change` ignores the problem and renames a new file over the original even on refusal. A read failure with a writable directory therefore replaces the live registry with an empty one. The new ownership check fails the reach but violates the B1 requirement to leave the successor untouched.

Reproduce with the default 60 s heartbeat, well before its first tick. At clock 1 acquire `a`, then either detach it and have `b` claim it, or sleep `a` and reach it again. Block the actual wake hook. Transfer the row with `Registry::claim_lease`, same group, `next` in scope `foreign`, `now = LEASE_TTL_MS + 2`, liveness unknown. Save the valid registry bytes. Make only that file unreadable (`000`, parent still writable), confirm `Permission denied`, then resume. Restore `0600` after reach and inspect before and after `release()`.

```text
                              reach       bytes unchanged   rows before/after exit
claimed,  0600 control        lease lost  true              1 / 1
retained, 0600 control        lease lost  true              1 / 1
claimed,  000                 lease lost  false             0 / 0
retained, 000                 lease lost  false             0 / 0
```

**Fix:** use a checked registry transaction for ownership-sensitive edits. Under the existing lock, propagate read problems and abort without a rename on refusal. Distinguish an absent file from an unreadable one. Keep legacy `record` recovery separate. Exercise both handoffs and exit, asserting the original bytes and successor lease survive. Inject a read error where permission tests would run as root.

### R2-B2 · proven · 032-297/300: failed fresh publication allows use without a lease and loses cleanup

`machine_share/acquire.rs:131-156,167-171`, `machine_share/owner.rs:118-121`, `machine_share/exit.rs:50-55`. The new collision guard rejects `Ok(false)` only. `track(Err)` logs and continues to `hold` and publication, even though no locked edit confirmed ownership. The new exit check then discards an unrecorded allocation as a lost lease. The release hook never gets its ID, even after registry access recovers. This breaks 026 D15.3 and the B1/B3 handoff between provisioning and exit.

Gate `a`'s fresh acquire after it logs `allocated`, before its JSON answer. For one run, let `b` register the same ID while `a` waits. For another, omit `b` and start `a.release()` on a second thread, waiting for `ending()` before resuming the hook. Make the registry directory `0500` just for publication. Restore `0700` in the `remote machines file not written` callback, before exit checks ownership. The original claim, hooks and exit all have normal access.

```text
b holds cmd:box, normal       a: already registered, awake=false, registry=[b]
b holds cmd:box, EACCES       a: Ok("cmd:box"), awake=true, registry=[b]
no b, EACCES                  a: Ok("cmd:box"), awake=true, registry=[]
exit during acquire, normal   reach refused, calls="allocated\na:daemon-exit\n", 1 row
exit during acquire, EACCES   reach refused, calls="allocated\n", 0 rows
```

**Fix:** require a committed positive result before holding or exposing a shared ID. Keep the pending fresh answer separate from a machine known to have lost its lease. Reconcile a transient failure under the lock within a bounded budget, even during exit, without rerunning provisioning. On collision never release another owner's machine. When an unused ID can be recorded safely, finish normal exit exactly once. Surface unresolved cleanup with the ID if ownership cannot be established. Test both recovery and collision. A bare `?` that drops the only ID is not sufficient.

## What fits

- **B1:** With readable state the new locked check requires a unique provider/ID, non-deleting row and matching lease worktree and scope. The three handoff tests cover claimed acquire, retained retarget and `MachineGone`, including exit. The two real-hook controls above corroborate rejection. R2-B1 and R2-B2 remain.
- **B2 closed:** `providers/command/mod.rs` selects registration temp for release if root is not a searchable directory. One spawn, explicit cwd and `PWD`, original root, ID and state retained. The removed-root test forgets the row after `worktree-removed`; the inaccessible parent (`ELOOP`) test uses `daemon-exit` and detaches.
- **B3:** `providers/hook/process.rs` checks cancellation before spawn. Only fresh command provisioning drains the answer after spawn, still with the pump deadline. Reuse/wake remains cancellable. The pre-cancelled marker stays absent. The gated private test and shared control release once during exit. See R2-B2 for the registration failure.
- **B4 closed:** `exec_host/lanes.rs:96` takes checked serial entry before generation check and open. `machine_share/mod.rs` checks exit under the guard; teardown uses the raw lock. Barrier tests show no queued open, the exact refusal, token cleanup and drain of an open already inside.
- **B5 closed:** Acquired Agent37 `Parts` and Proxmox `Login` retain the request logger for sync and wake. Prune reattachment constructs silent loggers separately. Both acquired-machine tests exercise SSH 255 twice, check destination and safe warnings, `git_current=false`, then successful retry and `true`.
- **B6 closed:** `providers/proxy/roots.rs:31-72` reads User, Admin, System directly via `security-framework`, first DER occurrence winning, independent of daemon certificate variables. Bundled roots and both registration files keyed by content remain. Child snapshots compare unset, empty, missing and unrelated ambient file cases with a distinct registered CA. No change to HTTP, pin-before-write, proxy routing, SSH or tunnel framing in this repair.

## Should-fix and nits

None. No new D15 exception requested.

## Inputs for the next wave

Repair the registry boundary before daemon wiring. Preserve slot-before-machine ordering, heartbeat 60 s, expiry 10 min subject to liveness, and the 20 s exit eviction budget. Never hold the registry lock across provider I/O. Re-review both failures and their controls on the repaired SHA. Retain R1's integration order: reach, refresh Git, checked serial open, Git read lease during use, drain before release. Resolve exact-SHA CI separately.
