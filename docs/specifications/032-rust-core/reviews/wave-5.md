# Wave 5 review: FAIL

**FAIL 5b05364aede083efc5aebc0e16f73b3a204f98f0**. Four proven blockers, one nonblocking should-fix, no nits. Two paths publish a current pass where a fresh run at the **same key** fails. A clean install can start work under `lookup-only`. A lost flight can remain open without a batch for the writer.

`cand/032w5`, `72d00fb392818be94e986875bcc2b82e947bb995..5b05364aede083efc5aebc0e16f73b3a204f98f0`, rows 032-43 through 032-55. Review only.

## Verification

Clean candidate during checks. `cargo` below is `~/.cargo/bin/cargo` from `rust/`. `N22` and `N26` are the absolute `~/.nvm/versions/node/v{22.19.0,26.13.0}/bin/node` paths, respectively. `squeal` is `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or exact-head check | Result |
| --- | --- |
| `git rev-parse HEAD origin/cand/032w5`; `git status --short`; `git diff --shortstat 72d00fb392..HEAD`; `git diff --check 72d00fb392..HEAD` | Both resolved to the requested tip; clean; 132 files changed, 17591 insertions, 314 deletions; no whitespace errors. |
| `squeal checks`; `squeal status --wait 60000` | Revision 0, `Returned on quiet`, `tests not listed: remote dormant`. After writing the review: revision 1, `the edits since revision 0 affect no test file`. No affected-test verdict on the candidate. Did not wake a remote. |
| `SQUEAL_NODE=$N22 SQUEAL_PEER_NODE=$N26 cargo test --locked -j 2 -p squeal-engine --test live --test assembly -- --include-ignored --test-threads=2` | Assembly 23 passed, 0 failed. Live 1 passed, 0 failed: `linked_worktrees_follow_edits`. |
| `cargo test --locked -j 2 -p squeal-scheduler --test promoted_contract --test promoted --test deferred` | 1 + 8 + 9 passed, 0 failed. Includes `promoted_remote_contract`. |
| External `~/.cargo/bin/rustc --edition=2024 --test` probes, linked to the above build's rlibs, `--test-threads=1 --nocapture` | Scratch git and committed host. Observations below, not assertions that the observed behavior is correct. B1 declared case, B2 and B3 reproduced with each host. Patch variant, B4 and S1 on Linux with Node 22.19.0. Probes removed. |
| `gh run list --commit $(git rev-parse HEAD)`; `gh run view` jobs and logs | Rust 49050313131 passed on Ubuntu x64, Ubuntu arm64 and macOS 26. Rust parity 49050313224 passed on Ubuntu: CLI parity on 22.19 including `status-pin.test.ts` (3 tests); `linked_worktrees_follow_edits ... ok` twice, with the two Node roles reversed. Private material 49050313166 passed. |
| CI 49050313135 | Node 24 lint/typecheck/version-sensitive, Node 26 version-sensitive and Node 22 shards 1, 3, 4, 5, 6 passed. Node 22 shard 2 still running at inspection. |

Unverified, not findings: no independent Node 26 **Rust CLI** parity result here. The parity job switches Nodes after CLI checks. macOS evidence is from Cargo CI, not a local live pair. No local pnpm gates, full suite, live store or heavy runs per brief. No `@scheduler`, `@ff` or `@worktrees` comparison: `tasks/wave-5.md` defers those to the Wave 10 launcher on boat.dev.

## Blockers

Unqualified Rust module paths below are relative to `rust/crates/squeal-engine/src/`. Tests are relative to the engine crate. To reproduce, reuse `Scratch`, `pump`, `until`, `result` and `block` in `tests/assembly.rs`. Start at monotonic 0 with `Seed::default()`, use the real bundled node:test host, inspect `pending()` and ack each token, including no-op passes. Fresh controls use no known state. Hashes below are prefixes.

### B1 [proven] A new declared input or npm patch can come and go during a passing run (032-51, 53, 54)

032-53 requires rejection “including edits reverted mid-run”. Both edits **reached the writer**. No dropped hint, unobserved timing window or writer failure is necessary.

1. Keep the fixture's warm baseline. Add `"inputs":["*.txt"],"observe":{"runtimeInputs":false}`. Start without `flag.txt`. Replace the test with `need flag`: signal `started` in TMPDIR, await `go`, save `ok = fs.existsSync('flag.txt')`, write `String(ok)` to `seen`, await `done`, then throw `Error('no flag')` unless `ok`. The markers are outside the worktree.
2. At `started` call `hold_until(Some(1000))`, as in the live test to suppress preemption, not observation. Create `flag.txt` with `y`. Advance `pump` by 5 ms per turn until revision 1. Release `go` and wait for `seen=true`. Delete the file. Pump to revision 2. Release `done` and take the result. No `reconcile()` or synthetic hints. Both runs reached revision 2 at 210 ms.
3. Observed `run.revision=0`, `revision=2`, `Completed`, `Accepted`, `Test("need flag") Pass`, `current=true`. Restart fresh on the unchanged final tree, gates open: `Accepted`, same key, **Fail**. Keys `3e060cc81e79` on 22 and `73569c7fb1f3` on 26. Explicit full reconciliation at both edits reproduced it too.
4. Independent install variant: drop `inputs`, keep runtime observation off, create `node_modules/.package-lock.json` containing `{"lockfileVersion":3,"packages":{}}` and an empty `patches/` before startup. Use `patches/flag.patch` instead. Same current pass and fresh failure at `c4524b0c6553`. With the patch left present a fresh pass had **different** key `42b319d2ba12`. This is a real dependency input.

`keying/index.rs:153-184` identifies the affected readers, including declared membership and patch changes. `assembly/writer.rs:145-165` remembers only `listing_readers` in `flight.barred`. `affected` can cause cancellation at `assembly/drive.rs:91-99`, not rejection. The new path was not a selected input. Equal endpoint keys therefore clear `assembly/run.rs:238-256` and the selected-id epoch check in `outcomes/mod.rs:175-196`. The existing reverted directory test covers a different set of readers.

**Fix (one worker):** retain a per-flight barrier for acknowledged impacts not captured by the selected ids, including changed declared membership and install evidence. Apply it even under a hold or with unaffected tier siblings. Test both reverts, no accepted states or transitions, retry after release and an unrelated-edit control. No key-format change.

### B2 [proven] The keyed project Node can differ from the Node that ran the test (032-51, 54, D3/D14)

1. Keep the host, PATH and policy fixed. Set `nodeTest[0].node` to `./tool`, a symlink in the scratch root to `$N22`. Import `n` from `./n.mjs`. In test `which`, write `process.version` to `TMPDIR/version` and throw if `n === 2 && !process.version.startsWith('v26')`. Baseline `n=1`: accepted on v22.19.0.
2. Repoint `tool` to `$N26`, write `export default 2;` to `n.mjs`, then `reconcile()` and drive at 1. Both `Write::Inventory` records showed `projects["app"].environment.descriptor.runner_version = v22.19.0`. Actual result: `Accepted`, ran **v26.13.0**.
3. Restore only `tool` to `$N22`, reconcile at 2 through `ready`. Observed revision 2, `Settled`, `current=true`, pass from revision 1. A fresh registration with `n=2` failed at that exact key: `2bf1bb562dd5` with host 22, `a8ba51134572` with host 26.

`assembly/config.rs:27-32` compares settings, not the executable behind the project command. `assembly/drive.rs:166-191,243-273` can keep the same session through both changes. `assembly/scan.rs:47-88` asks for the environment again, but that is not a new successful probe. The host contract matters: `src/runners/node-test/adapter-project.ts:65-76,141-160` retains the first good probe across invalidation. `adapter-environment.ts:94-107` supplies the keyed build/version. `keying/reads.rs:237-248` consumes it. D14's verified **host** identity is correct and is not proof of the **project executable**.

**Fix (one worker):** bind project executable evidence to selection and completion. Invalidate the cached project probe/session when resolution or target identity changes, including link replacement. Bar an intervening change or an unprovable identity. Test the switch and restore with a fixed host. Keep the D14 host fields and existing wire/encoding.

### B3 [proven] An unchanged ignored lock fabricates edits and bypasses lookup-only (032-46, 52, 54)

Use the stock fixture without `baseline`, add `.gitignore` containing `node_modules/` and the npm lock from B1. Commit the tracked files in scratch git. `git status --short` printed nothing. No edits or requests after start.

- The only numbered change was `Some(1) Ok("node_modules/.package-lock.json") ignored true`. At ready the test was `Some(Queued)`. One more step admitted `kind: Edit, allocation: Unleased` at time 0. `rust/crates/squeal-policy/src/defaults.rs:27` says `lookup-only`.
- Separately stop at first ready before launch. Restore the acknowledged `ledger.number()` and `present()` path/record pairs with a fresh incarnation. No disk change. The same lock produced revision 2 (present to absent), then 3 (absent to present), the same key and another edit admission. This is not a real install change or a missed edit while stopped.

`listing/mod.rs:147-179` seeds only the first pass, and can declare an excluded restored path absent before the extras are registered. `keying/plan.rs:29-55`, `keying/mod.rs:87-110` add lock candidates later. `keying/reads.rs:269-279` includes them in shared inputs. `assembly/writer.rs:125-128` records the synthetic edit and `assembly/plan.rs:167-196` lets it through the baseline guard.

**Fix (one worker):** distinguish first observation during key expansion from an edit (`revision/batch.rs:41-47`, `revision/mod.rs:200-213`). Keep restored ignored evidence through initial discovery until membership is known. Exercise cold and restored clean starts, real lock change/removal and a real edit during discovery. Do not blanket-ignore changes before ready.

### B4 [proven] Loss cannot produce a terminal write when the root disappears (032-53, 54)

`block(&t, Seed::default())`, rename the scratch `repo` to `moved`, then create `tmp/done`. Pump at 0 until `last_loss`. No host kill needed. At 1001, 2002, 3003 and 4004 ms every pump returned no result: `No such file or directory (os error 2)`, `hosts=[]`, `running=true`, `executing=false`, `Running(RunId(2))`. Rename back. The next pump at 5005 immediately yielded `End::Lost`, `Decision::Stale`, no states. Also reproduced by killing the test host as in the recovery test and moving the root after loss but before settlement.

`assembly/drive.rs:23-39,60-65` deliberately tries to settle without recovery. But `assembly/run.rs:238-246` opens `Disk` unconditionally (`revision/disk.rs:35-43`), before `outcomes/mod.rs:175-180` can skip disk for no results. The same error repeats while the root is gone. Loss is visible, but there is no batch to persist or ack, the tier remains owned and `idle_due` cannot fire (`assembly/status.rs:125-134`). This breaks the bounded loss path, not a request to track a renamed root. See `outcomes/NOTES.md:43-53`.

**Fix (one worker):** open the source lazily for reports requiring reobservation. Let explicit no-report loss finish once without disk. Require a retryable token, no accepted evidence and tier release after ack while the root is still absent. Keep ordinary verification fail-closed.

## Should-fix

**S1 [proven estimate drift, plausible placement impact]** `assembly/plan.rs:130-137` sums every state. `outcomes/project.rs:73-83` already carries whole-file time. `src/core/scheduler/files.ts:194-202` uses `max(file, sum(tests))`. With one async 80 ms test importing `n.mjs`, the observed case/file were `80.590957` and `123.776158` ms. Edit the helper, reconcile and launch at 10: `estimated_end: 215.0`, counting 205 ms rather than 124 rounded up. Use the same max rule when making work and test from acknowledged states. `squeal-scheduler/src/width.rs:10-32` consumes the estimate. An earlier half-timeout cut is plausible, not a demonstrated promoted fixture failure. No remote execution attempted.

No nits.

## What fits

- `WorktreeEngine::step_with` drains events and polls the run before the pending-write gate. It can defer one native batch, not apply a second pass over an uncommitted ledger. Impact uses the prior index. Exact-token ack publishes revision and listing together. Discovery invalidates, relists, obtains environments and closures, fences with a full pass and waits for newly registered inputs. Only inventory ack publishes the plan. A terminal reply leads through learning, reobservation, rekey and post-writer comparison before outcomes. Result ack advances known state and releases the tier and private logs. Event notices and cancel replies are not results. The holes above survive that ordering.
- `tests/live.rs` drives two real linked git roots without injecting hints. The test checks cwd, temp, environment and executable inside the child, distinct keys, a real second failure with no repeat transition, atomic recovery, completed old pass rejected at 4 to 5, unrelated state, peer relisting and teardown. That stale pass had **different** endpoint keys, unlike B1. Native create/edit/replace/delete/subtree passed on macOS too (job 150877567069). No inference of macOS live-host coverage from that test.
- D3/D14 and Wave 4 follow-ups: no new wire or key format. Ordered UTF-16 import/error evidence, Node 26 fingerprint rules, native identity and package unknown versus empty have separate tests. `keying/reads.rs:282-286` drops lazy readers then checks `source.finish()` before publishing (Q2). Disk install uses rooted link traversal and logical patch names. This protects one observation, not the interval in B1. The wire pump tests cover late reaping (S1 from Wave 4), deadline and loss during decode (Q1). Listing uses bounded `Tree` calls and stdin for `check-ignore`, not a path argv.
- D10: `squeal-status/src/snapshot/shared.rs` resolves a mismatch after the read, not on agreement or absent ref. The scratch WAL test requires a successful truncate while the shim blocks and the original revision in output. The pin search uses replacement env, root cwd, bounded probes and no install. This is separate from B2. Pure scheduler tests exercise clocks, refusal, holds, quiet release, mixed placement, remote grant sizing, no local lease and the shared contract. Assembly refuses remote dispatch rather than silently running it locally.

## Wave 6 inputs

1. Use one owner per canonical root, fresh incarnation, absolute bundle/git and explicit environment, executable and private temp. Restore one trusted snapshot of rows, known provenance/fingerprints and merged observations. Start the feed before discovery. Do not reuse path ids across registrations.
2. Drive `step_with(monotonic_ms, epoch_ms, offer, event)` on input, ack and absolute wake. Bound same-time turns. Poll runs within 5 ms between other work, native queue within 25 ms, periodic reconcile 30 s. Defaults: git 5 s per call, discovery call 30 s, close budget 2 s, null runner timeout still has a one-hour transport cap plus grace. Pin search 5 s total, 2 s per candidate. Local disk work is synchronous. Offers are not leases. Account for `active_tier()` through result ack.
3. Copy `pending()` outside transactions, resolving ids against this ledger to raw paths. Serialize one token at a time: revision updates including no-ops, full replacement inventory including removals, then verified or lost results. Merge `learned()` idempotently. Commit before ack or notification. Retry the same token on rollback, restore on ambiguity. Only accepted outcomes write keyed results. Preserve both revisions. Never infer currentness from commit or `known` alone.
4. Wave 6 owns clone registration, socket, shared capacity and durable writer. One active tier per registration today. Resolve pending writes before shutdown. Direct host ownership is not ownership of detached test groups. Native runners, graph replacement, launcher comparisons and shipping belong to later D12 waves, not this repair.
