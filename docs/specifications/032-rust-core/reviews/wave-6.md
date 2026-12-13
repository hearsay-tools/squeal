# Wave 6 independent review: FAIL

**FAIL 5655d1733d37294621683772c2ff5f76c7173e2d**. Four proven blockers, one plausible follow-up, no nits. B1 is a test failure. B2 is a stale store read, not a stale socket reply. B3 loses a registration. B4 changes a key on recovery.

Entire `5665af2da9eceb7220953d50ba8a7a3ecf4ede2b..5655d1733d37294621683772c2ff5f76c7173e2d`, not just the process proof. `D/` and `E/` below mean `rust/crates/squeal-daemon/` and `rust/crates/squeal-engine/`.

## Verification

Linux, `export GIT_NO_REPLACE_OBJECTS=1`. Before the review file, `git rev-parse HEAD origin/cand/032w6` printed the requested tip twice. `git status --short` and `git diff --check 5665af2d..HEAD` empty. `git rev-list --count 5665af2d..HEAD`: 96. `git diff --stat 5665af2d..HEAD`: 140 files, +18,785/-114.

- `gh run list --commit $(git rev-parse HEAD)` and `gh run view` jobs/logs: Rust **49109456518 failed** Ubuntu x64 and macOS 26 (B1), Ubuntu arm64 passed. Private material 49109456400 passed. Rust parity 49109456402 passed: CLI, probes, bundled wire (3), and, per Node pairing, 70 ignored engine and 26 ignored daemon tests, including Linux crash recovery. CI 49109456409: Node 24 lint/typecheck/version-sensitive and Node 26 version-sensitive passed; Node 22 shards 1 and 3-6 passed, shard 2 pending at inspection.
- Coordinator reports 225 Rust, 96 live per Node order and 323 Vitest cases each clean. Not my runs. Earlier isolated Antigravity stop latency failure at an unchanged TS key is not evidence against this diff. No retries. No local install, TS gate, plugin build, full suite, live store or benchmark. `squeal checks`: 0 test files here, no Rust coverage. `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/wave-6.md` timed out at revision 2, selection unknown (remote dormant). Unfiltered `squeal status --wait 60000` returned on quiet: edits affect no test file, tests not listed. No affected-test pass claimed.
- From `rust/`, `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test launch --no-run` exited 0 (53.68 s). Ran the following targeted cuts with the committed bundle. Library: 1 passed, 18 filtered. Journal: 2 passed, 11 filtered. No failures. Separate throwaway Python process/SQLite and Node probes below.

```sh
export SQUEAL_NODE=$HOME/.nvm/versions/node/v22.19.0/bin/node
export SQUEAL_PEER_NODE=$HOME/.nvm/versions/node/v26.13.0/bin/node
~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator \
  --lib --test journal -- --ignored --test-threads=1 \
  panic_after_local_submission_holds_capacity_and_temp_until_fifo_fence \
  peer_commits_between_capture_and_retry_reconcile_the_union_before_completion \
  inventory_cut_and_peer_pass_cannot_change_local_provenance
```

## B1 [proven, blocking] A timeout client can kill the launch fixture

032-66, goal 1. `gh run view 49109456518 --log-failed`: `process::timeout_does_not_free_the_childs_lifetime_or_launch_again` at `D/tests/launch/process.rs:211` failed on the **next** probe. Ubuntu: `ConnectionReset` 104 (11 passed, 1 failed, 1 ignored). macOS: `UnexpectedEof`, `failed to fill whole buffer` (10 passed, 1 failed). The intended post-timeout join is not proven on these jobs.

`process.rs:37-41,99-108,201-218`: the last probe can connect with less than one accept sleep (5 ms) left in the 500 ms budget. It drops the stream on timeout. The stand-in unwraps its greeting write. Reproduction without rerunning the failed case:

1. `squeal-dev init` a new private git fixture. Run the built launch test executable `--exact process::server --nocapture` as a new session, with the fixture's two environment values, umask 177, locked lifetime file as stdin and null outputs, like `process::launch`.
2. Pause only this child once bound. Connect and close A. Connect B. Resume. B read `ConnectionResetError(104)`, child exit 101. Reaped before removing this fixture's socket under its lifetime lock.
3. Same disconnect against a separate foreground `squeal-dev serve`: B read 33 bytes, ping ready, shutdown `{}`, exit 0. `D/src/socket/desk.rs` discards a failed greeting. The fixture race is proven, not the exact hidden child stderr on CI or a production double launch.

**Repair:** handle disconnected clients per connection. Control the timeout after seeing Starting and force a dropped probe before the next handshake. Preserve held lifetime, same incarnation, one launch, no replacement and reaping assertions. Keep all three CI targets.

## Reproduction setup for B2 to B4

Separate disposable 0700 git roots (`git init -q`, child umask 077), empty `node_modules`, private sibling home. Use `D/src/service/NOTES.md`'s `init`, foreground `serve`, ready `ping`, `register`, pinned `status ... files` and `shutdown`; wait for process exit (0). Node 26.13.0, `/usr/bin/git`, committed `plugins/claude-code/dist/cli/squeal.mjs`, explicit PATH, HOME and `GIT_NO_REPLACE_OBJECTS=1`. Read the fixture's `.git/squeal-dev/store.sqlite` in read-only mode. Only B4 seeds synthetic evidence while stopped. Start B2/B3 with `import test from 'node:test'; test('works',()=>{});` in `x.test.mjs`. Wait for revision 0, current, pass count 2 including the file.

```json
{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"observe":{"runtimeInputs":false},"coverage":{"enabled":false}}
```

## B2 [proven, blocking] Committed revision 1 still exposes revision 0's pass as current

032-62/64/67, D15's stale/current distinction. Write just `{` to `squeal.config.json` and change the test body to `throw Error('wrong')` in the same debounce window. This holds discovery off after the revision commits. Wait for `revision:1, problem:true`. The socket correctly said `ready:false, current:false`. The ordinary store reader disagreed:

| Read | Actual |
| --- | --- |
| `SELECT number,changes FROM revisions` | 1, new hashes for both config and test |
| `SELECT revision,key,pending FROM test_file_keys` | 0, old key `41197ddb3b9f…`, NULL |
| `SELECT outcome,validity,observed_at FROM known_states` | twice `pass,current,0` |
| Node, read-only `Connection` as in `D/tests/results/read.mjs`, `classOf(key,tallyOf(own))` on `createTestFileKeyRepo(conn).list(wt)` and `createKnownStateRepo(conn).list(wt)` | `current` |

`D/src/journal/batch.rs:28-37,48-52` commits `ledger::apply` alone. `D/src/ledger/revision.rs:127-141` withdraws exact evidence, not the usable key or validity. Only the **next inventory** reclassifies. A crash or persistent discovery failure can leave this cut indefinitely. `src/core/status/snapshot.ts:199-224` reads latest revision, states and keys together; `src/core/state/file-class.ts:202-211` does not compare revisions. The tested cut **after** inventory B works. No claim that a shipping CLI reads scratch or that the restarted engine trusts A at B.

**Repair:** withdraw incompatible key and current classifications in the revision transaction before exposing changed inputs. Retain membership, local witness and history for reclassification on verified inventory. Cover the cut with the ordinary reader, rollback, crash, a return to A, unaffected inputs and quiet no-ops. Do not equate every old observed revision with stale evidence.

## B3 [proven, blocking] Distinct JS names collide and retire the whole owner

032-64/68, D15 stored results and lifecycle. Replace the passing file with this ASCII source (literal JS escapes):

```js
import test from 'node:test';
test('\ud800',()=>{throw Error('wrong')});
test('\ud801',()=>{});
```

`status` returned `Unavailable`. After reap: `ownerFailures:1`, `writers.main.failures:1`, `roots:[]`, Local/reserved/unleased all zero. Only old stale states remained. With `other` as the second name instead, the same registration reached current with 2 passes, 1 failure, 1 notification and zero writer failures. A literal `\ufffd` as second name also lost availability.

`E/src/outcomes/project.rs:36-44` distinguishes the JS strings. `D/src/results/write.rs:68-72,80-89,179-182` projects both to the same replacement text and check id. The second `(check_id,key)` insert conflicts before `history::save` can preserve exceptional UTF-16. The whole job rolls back. This is fail-closed, not a fabricated pass. On Node 26 with D5's in-memory `checks` table, TS `ensureCheckId` for `\ud800`, `\ud801`, `\ufffd` returned `[1,1,1]`. TS `src/core/store/repos/results.ts` uses replace, not insert. Copying that overwrite would hide the failure. The representation limit is shared; losing the Rust registration is new.

**Repair:** detect a non-injective check projection before accepting the set. Keep the owner available, avoid a keyed hit or partial pass and surface explicit uncertainty for an unrepresentable set. Keep engine ack, stored outcome and restart consistent. Test the collision, a healthy sibling and a later normal edit. Keep single-surrogate round trips. Do not weaken uniqueness or invent a frozen encoding without a contract decision.

## B4 [proven, blocking] Recursive observed listings shrink across re-registration

032-63/74, D3 key inputs and D15. This is a supplied peer-evidence test, not a claim that node:test records filesystem reads. Set `runtimeInputs:true`, create `data/sub/a`, and run a test calling `fs.readdirSync('data',{recursive:true})` from `node:fs`. After an empty serve/shutdown and before registration, seed the stopped scratch DB with `observed.app` and `dev.inventory.recursive.app` both `{"x.test.mjs":["data/"]}`, `dev.inventory.growth` = `1`. This is the projection of `directories:["data"], recursive:["data"], paths:[]`. With no seed the bundled node:test adapter reported module loads only (`src/runners/node-test/adapter-project.ts:253-261`).

1. Serve and register. At current revision 0 the closure included `data/`, `data/sub/`, `x.test.mjs`. `observed.app` held only `data/` and `x.test.mjs`. Stamp 2.
2. Delete `a`, then its parent `sub`. Wait for current revision 1: closure still included `data/sub/`, key `b674a99d59e1…`, run 2.
3. Unregister (both failure flags false), register identically without edits. Current revision 1 now excluded `data/sub/`, key `49d7b76afa63…`, new run 1. Same stored observations and stamp 2. A proven key change and redundant run, not a proven false pass.

`E/src/keying/observed.rs:71-85` grows the named set. `E/src/keying/plan.rs:210-211` discards the additions at the persistence boundary. `D/src/inventory/shared.rs:72-80,108-135` takes raw observations and expanded **module** globs, not expanded runtime markers. Recovery re-expands only what exists now. TS `src/core/scheduler/observed.ts:156-167` includes `below(directory)` in the observed additions. The scratch recursion flag alone cannot replace that set.

**Repair:** expose pending expanded runtime listing additions by file, merge into `observed.*` transactionally with inventory and growth stamp, clear only on matching ack. Keep recursive requests and module globs distinct. Prove hot, peer and restarted keys agree after deletion, rollback/retry and an unchanged refresh.

## Should-fix S1 [plausible] Exercise the ordinary reader during peer catch-up

`D/src/journal/batch.rs:46-53,68-72` merges growth after local classification. `D/src/journal/mod.rs:123-149` checks the applied stamp after ack. Pause A after capturing a result, let B grow an input that changes A's key, commit A and stop before its ack. Test `classOf` from a new read transaction before A can republish. A direct reader may see current against an inventory superseded by growth. No reproduced false **fresh** reply. Add the cut to `tests/journal/peers.rs`; if confirmed, withhold unproven validity until reconciliation. Do not recapture A's pending token or borrow a peer result.

## What fits and what to preserve

- **Store and restart.** Scratch requires explicit initialization, canonical Git common directory and linked backlink, private marker bound to directory and fixed file identities, no aliases through live paths, locks, sidecars or socket. Revalidation and existing-only no-follow SQLite opens assume the documented trusted, stable private filesystem. No protection claim against a same-user concurrent replacement. Three independent WAL writers validate D5 sections, version, pragmas and schema before jobs. No socket SQL, live writes, migrations or changes to D3 contracts. Idle checkpoint, shrink and daemon-only jemalloc controls (Linux background, 1 s dirty decay, idle purge) are not measured RSS savings.
- **Provenance.** `Journal::start` fences, registers, then snapshots ledger, exact, shared sets and local witnesses together. Raw names do not alias replacement characters. The exact seal binds worktree, revision, nonce/head, complete typed rows and membership. No-op retains it; incompatible unnumbered updates revoke it too. Missing proof is not proof of prior absence. Inventory replaces keys, delists locally, reclassifies, binds exact and merges learned sets atomically. Unmade runtime inputs have no usable stored key. Closure order, environment walk order versus sorted descriptors, compressed imports and separate module glob replay have focused tests. No unsupported own-walk proof.
- **Results.** Capture ordered selection, start, log path and selected provenance before ack. Completed transitions and unknowns use completion revision. No keyed write for stale, lost or unknown evidence. Local result witness covers the original run and whole ordered check set, not just surviving passes, timestamps or a peer's latest key. Missing failing sibling, damaged evidence or conflicting run id cannot establish a hit. D14 uses verified host identity and existing Node 26 fingerprint rule; no runner wire, marker, package version, key format or shipping CLI change. No new D15 exemption.
- **Contention and recovery.** One owned ticket per incarnation/token. Per-DB queue 64 plus active, FIFO per root, priority across heads. Seven BEGIN attempts, no waits inside jobs. Full retains the payload. Only certain busy rollback gets up to two retries within 5 s. Merge against latest rows; compare `before` to applied stamp before adopting `after`. Reload the full union on mismatch, `merge_shared` between writes, never mutate an outstanding payload. Force a peer check after ack and after projecting fresh detail. Ambiguity or failed ack ends the producer, not a replay or notification. A retiring owner consumes retries before its FIFO fence. On panic, fallback fence after unwinding. Unproven retirement keeps a charged tombstone and stops the clone.
- **Scheduling.** Estimate `max(file,sum(tests))`. Quiet closes settled hosts without losing the watcher, queued work or wake. Quiet is never current. Explicit reconciliation and due work recheck discovery before dispatch. A terminal barred report under conflict can settle stale without lifting the hold. Two Local slots, transient offers under a short lock, FIFO within priority, 25 ms denied retry. Unleased edits can exceed the limit but count against subsequent offers. Retain the active tier through cancellation and result ack, even provisional capacity across a step panic. No leak observed in the forced panic/fence or B3 teardown. Mailbox 16, burst throttle at 16 turns/ms, 25 ms maximum normal park, 5 ms pending polls.
- **Service.** Separate launch claim and inherited lifetime flock. Only definitive absence permits a claim. Scope preflight or setsid, no second launch after ambiguous success. Setsid alone does not isolate a cgroup. Bind/chmod gap fails closed, not permission to unlink. One endpoint incarnation per bind, another per registration. Pinned requests, explicit replacement, recheck after waits and fresh run prefixes protect successors. No old unregister, shutdown or result reroute found. Bounded socket lanes, 64 partial peers, 2 s receive, 500 ms reply write, 256 KiB requests, 32 KiB compact status, 2 MiB maximum reply. 32 root slots including transitions. Quiet after 3 s, expiry 600 s unused quiet or 1,800 s stalled without work, 60 s empty. Descriptor-relative cleanup bounded to 32 abandoned entries, 8,192 children and 16 levels each. Drain registrations, close socket and writers before dropping lifetime ownership. Release of a lock alone proves no child exit.

## Handoff and limits

- Keep `rust.yml`'s allocator matrix and `rust-parity.yml`'s two Node orders including ignored library faults, terminal and peer cuts. Linux `tests/live/proof.rs` uses the real driver, linked roots, opposite Node pins, cwd/temp checks, fail/repeat/recover, edit during pass, sibling progress, SIGKILL and separate PID/reaper checks before restart. Distinct first runs survive, old mutations are refused and live-path sentinels in the fixture remain intact. Real user-bus scope, macOS busy-child death and arbitrary detached descendants are not proven by this Linux job.
- **032-57 stays open for all 12.** Checked `tests/live/handoff.rs` against the vectors and `test/cli/start-handoff.test.ts`. Cases 1-4 join across startup/registration and stale greetings; 5-6 supply the stop externally; 7 includes a socket gap; 8 replaces during a stopping reply; 9-12 use distinct endpoint incarnations, not persisted time/version/token decisions. These exercise real `ensure`, ping and locks, not public `start`. Still require real record, exit and claim transactions, the correct predecessor-only stop, no second waiter, no replacement or residual claim, registered successor, output and exit.
- **#379 only:** replacement of the ignored patch behind a symlink after selection, then change/revert through a visible hard link to the replacement, with runtime observation off. Not edits through links to the original inode, not any finding above. No broader waiver.
- After repairs, use disposable `init` once, `ensure`/ready `ping`, pin server, supply explicit registration inputs again and pin the returned root id. `register` is asynchronous. Use `refresh ... files` within the 30 s driver budget (120 s transport ceiling). Require fresh, ready, nonquiet, current and actual outcomes, not `ready` alone. Treat timeout as uncertain. Await proven retirement before reseeding; after a crash check old PIDs independently. No automatic replay. Re-review the fixes and exact CI before landing.
- **032-71 unverified here:** planned in this range, no smoke report. Separate boat.dev release-mode `squeal-dev` smoke versus historical TS wt-3: three linked 500-file roots, one multi-project, active edits, two settled readings, before registration and after retirement, child PSS/RSS, queue versus busy, integrity and cleanup. Record actual measured SHA. Paired `@scheduler`, `@worktrees`, `@ff` launcher benchmarks wait for Wave 10. No Wave 7 or cutover clearance.
