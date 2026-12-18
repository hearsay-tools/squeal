FAIL c2998d5d82e81a543c033c77a2d3c477d5b633d7

# WS3b independent review

Three proven blockers, one nonblocking fault-injection finding, no nits. Do not land. The most serious failure is observable **between** the Revision and Inventory commits. A comparison only after Inventory misses it.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD` returned `c2998d5d82e81a543c033c77a2d3c477d5b633d7`. Reviewed `git diff 170b7c34bca78584f5e9f3b0fea3f2c307893405..HEAD`: 44 files, +1917/-205. `git diff --exit-code` for root `src/`, `plugins/`, all Cargo manifests/locks, `rust/crates/squeal-cli/`, `docs/board/` and `rust/crates/squeal-daemon/tests/service/fast/passes.rs` exited 0. No protected edits. The range also includes the task brief and supporting files beyond the literal ownership list, notably receipts, SQL budget, results history/exports, scale tests and keying submodules. Reviewed these too.
- `pnpm install --frozen-lockfile` completed (pnpm 12.15.0). `pnpm run lint`, `pnpm run typecheck`, `pnpm run build`: exit 0 each. `git status --short`: empty. `pnpm run check:private`: 1,917 added lines in 43 files OK, local denylist skipped. `squeal status --wait 60000 <44 changed paths>`: “No verdict” for these paths, known failures 0, 2/2900 unknown. Rust checks below are separate.
- From `rust/` with `~/.cargo/bin/cargo`: `fmt --check` and `clippy --locked --workspace --all-targets [--features daemon-allocator] -- -D warnings` exited 0 (both Clippy profiles). `tree --locked -p squeal-cli`: no engine or daemon. `tree --locked --workspace`: rustls 0.23.49, no openssl-sys, native-tls, aws-lc-rs, tokio, reqwest or hyper. `rust/Cargo.toml:15`: `unsafe_code = "deny"`.
- `gh run list -b cand/032-pre11-ws3b -c c2998d5d82e81a543c033c77a2d3c477d5b633d7 --json databaseId,name,status,conclusion,headSha`: Rust 50372753866 success, Private material 50372753849 success, **Rust parity 50372753813 failure**. `gh run view 50372753813 --log-failed`: engine host tests, 140 passed, 4 failed, 55 filtered out, exit 101. Same four as B2. No full-suite pass claimed.

Local `cd rust` then `~/.cargo/bin/cargo test --locked -p <crate> ...`, two build and test threads, dev debug info off. `PATH` headed by primary Node, `SQUEAL_NODE` primary and `SQUEAL_PEER_NODE` peer. Columns are passed/selected, in execution order. Each daemon row marked “both” gave the same result with default and `--features daemon-allocator` separately.

| Crate, target and filters | 26.13.0 / 22.19.0 | 22.19.0 / 26.13.0 |
| --- | ---: | ---: |
| squeal-engine `--lib keying::` | 1/1 | 1/1 |
| squeal-engine `--test assembly -- --include-ignored` | 195/199 | 195/199 |
| squeal-engine `--test keying -- --include-ignored` | 35/35 | 35/35 |
| squeal-daemon both `--lib -- test_news:: inventory::tests:: results:: writer::transaction::` | 23/23 | 23/23 |
| squeal-daemon both `--test hooks_and_settlement -- --include-ignored test_news:: settlement:: context:: receipts:: delivery::status` | 82/82 | 82/82 |
| squeal-daemon both `--test store_and_engine -- --include-ignored inventory:: journal:: results:: hook_read:: confirmation:: context_confirm::` | 67/67 | 67/67 |
| squeal-daemon allocator `--lib unchanged_hook_passes -- --include-ignored --nocapture` | 1/1 | 1/1 |

Assembly included all 15 `discovery::` cases and `confirmation_consumes_only_pre_pass_hints`, all green. Cargo stopped the combined assembly/keying command on assembly failure; the keying executable was then run separately. The protected test asserted silent replies, exactly 2/2/3 porcelain passes and zero full listings in each order.

**Performance unverified here.** `tasks/pre-wave11.md:206-213` gives base `170b7c34bc` Rust `postToolBatch` p50 502 ms (`ref`, 500 files), 427 ms (`wt-3 --post-stop-idle`), and four 2,011-2,023 ms timeouts in `size-l` r3 (2,000 files, 14,000 checks). No exact-candidate scores verified. No boat runs per WS3b. I did not measure the release `inventory::tests::size_l` micro-check. Neither debug timings nor a green functional slice prove the latency target.

## Blockers

Paths below are relative to `rust/crates/`. Probes used throwaway copies of the candidate and fixture databases, not tracked tests or live stores. Probe runs used Node 22.19.0 primary, 26.13.0 peer.

### B1. Proven: a simultaneous ignored patch change escapes withdrawal

`squeal-engine/src/assembly/writer.rs:55-101,205-237`, `assembly/quiet.rs:168-189`, `squeal-daemon/src/journal/batch.rs:59-77`. `stage` does not prove the installed environment unchanged on a numbered reconcile. In particular `reconcile()` sets `Dirty`, and even the Ready branch requires `!pass.withdraws(...)`. A change outside the ledger can move the install fingerprint without setting `impact.patches`. The live index, stamp and writer lineage then describe the old inputs. They cannot establish that the other seven keys still apply. The confirm path's environment comparison does not protect this entry point.

Reproducer in a scratch copy of `squeal-daemon/tests/journal/revision.rs`, `cargo test --locked -p squeal-daemon --test store_and_engine review_patch_and_edit -- --nocapture`:

1. `Repo::live(PASS, true)`, add `0.test.mjs` through `6.test.mjs` containing `PASS`. Ignore `node_modules/` and `patches/`. Write `patches/a.patch` = `old` and `node_modules/.package-lock.json` = `{"lockfileVersion":3,"packages":{}}`. Start `owner` and drive until ready and all eight files current.
2. Save `1.test.mjs`'s key. Write `new` to the patch and append a comment to `x.test.mjs`. Call `reconcile()`, `step(1, 1000)`, inspect `pending_withdrawal()`, then `commit(&mut j)` once. Before driving discovery, read `test_file_keys` and count `known_states` joined to `checks` where `validity='current' AND kind='file'`.
3. `pending: Some([TestFileRef { project: "app", path: "x.test.mjs" }])`. **7 current, expected 0**. `1.test.mjs` original and durable key `0e0822ef9d0ef5ea357e8d588a2206d17e28d6855a2e4d4552131329c6e7373c`; after `ready(&mut j)`, key `4a83298176fcb221c369ba12c89653b514da7494fab94e4950873be0fe5a45b4`. Assertion failed, exit 101. Discovery can stall or fail after the first commit.

**Fix:** require a positive settings/install/producer comparison for this observation before permitting a subset, including watch, forced reconcile and completion paths. Fall back to whole-root withdrawal on drift or missing proof. Keep the comparison outside SQL. Add this combined case alongside the existing isolated quiet-wake and single-edit tests. Assert durable withdrawal before Inventory, including when discovery cannot finish.

### B2. Proven: the shutdown timeout changes Stop outcomes and breaks parity

`squeal-engine/src/assembly/mod.rs:84` raises the default to 5 s. Explicit overrides in `tests/assembly/container/lifetime.rs:5,200` are intact. But `src/assembly/run/flight.rs:63,98`, `run/poll.rs:32` and `assembly/drive.rs:170` also pass that budget into cancellation. `tests/assembly/remote/routing/passes.rs:281` now follows the new clock. Real terminal races in `tests/assembly/cancel/terminal.rs` still distinguish a 3.5 s stall from a timely receipt.

- `crash_before_missing_receipt` at line 148: `runner host: cancel #6 timed out` on shutdown.
- `stalled_after_failure` at line 139: `last_loss: None`, file `current: true` where loss and stale were required.
- `routed_vitest_stop_during_pass_teardown` and `split_local_stop_during_pass_teardown` at line 302: `left: Completed`, `right: Lost`.

Both local orders and CI agree. Scratch control changing only the engine default back to 2 s: `cargo test --locked -p squeal-engine --test assembly -- --include-ignored crash_before_missing_receipt stalled_after_failure stop_during_pass_teardown` returned **4 passed, 0 failed**.

**Fix:** keep 5 s for normal host close. Separate the cancellation/receipt deadline from retirement, respecting shorter explicit overrides. Test both sides of that deadline for local and routed calls. Do not just change `Lost` to `Completed`. Rerun assembly in both orders and require green Rust parity on the replacement SHA.

### B3. Proven contract breach: the settlement tag is not limited to the specified writes

WS3b item 5 permits zero dirty files on `consumer_views`, `view-mark:*` and `consumers` writes. `squeal-daemon/src/settlement/turn.rs:212-216` passes `true` for every action. For example `RecordWait` (line 325) can write `stop-wait:*`, and `CountHold` can change the turn. `settlement/mod.rs:135-144` tests only `cleanup.is_none()` after appending guards. `settlement/bundle.rs:247-272` can still apply patches and advance `dev.consumer-turn:*`. A changed Edits patch can even prune `rekeyed.*` (`consumers/slots.rs:219-228`, `consumers/evidence.rs:173-197`).

`receipts/submission.rs:79-83` and `writer/mod.rs:92-102` convert that assertion into `Effect::Settlement`. `test_news/cache.rs:142-148` then carries the verified set, base seed, context, current proof and durable data forward. This proves an out-of-contract tag, **not** that a normal turn write by itself changes a cached test result.

**Fix:** classify the actual effect at the mutation boundary. Allow only proven view/mark/contact operations (e.g. `Seen`); default to Unknown for turn changes, other mutable slots, cleanup and unclassified work. Exercise real `Action` and `Bundle` jobs, not just hand-assigned effects. Check the next read's fetch count as well as digest equality.

## Should fix

### S1. Proven under fault injection, outside the supported job contract: untrusted writer schema can still seed a successor

`squeal-daemon/src/writer/transaction.rs:96-101,117-119,276-301,345-383`. A nonzero temp schema prevents a pinned guard and `verified=true`, but does not veto an incremental commit effect. The settlement wrapper ignores `verified`, as does the Results branch in `journal/batch.rs:141-154`.

Scratch `test_news::parity::review_temp_schema_uncertain` used `fixture()` and a `Job::new` installing a TEMP trigger after update of `main.consumers` that sets `test_file_keys.key='changed'`. Seed a snapshot **after** this arbitrary job. Commit an ordinary guarded `pin.touch(tx,4,false)` tagged settlement. On the next pinned snapshot the warm history key was `A`, cold `cache::scan` returned `changed`; the 32-byte guard differed from `proof::digest` (prefixes `[19,219,226,53]` vs `[195,167,177,90]`). This is not a guard-stage write or a `query_only` bypass. `writer/mod.rs:54-55` forbids schema changes in apply, so this is not counted as a production blocker.

**Fix:** discard cross-epoch effects when writer schema trust is unavailable, or retire the handle. Extend `uncounted_schema_change_cannot_reuse_guard` through the next real settlement and subsequent snapshot.

## What fits and what to recheck

1. **Confirmation.** `assembly/confirm.rs:91-127` forces a drain before observation, merges deferred paths and loss, restores the batch on observation error and submits the actual changed pass. `registration/drive/refresh.rs:47-65` drives that submission instead of requesting a duplicate. `assembly/drive.rs:67-73` bars flights on loss. `assembly/writer.rs:339-355` still restarts on a second numbered edit, interrupted scan or distinct invalidation. No independent dropped-hint case found. The late-edit test does not inject native watch loss.
2. **Discovery.** `assembly/scan/cache.rs:16-92` records ordered JS membership separately from reusable closures. Structural, touch, config, lock and external edits discard reuse. `assembly/scan.rs:151-240` removes the part on relist/recreation, refetches on ordinary Affected rejection, and repeats List then Environment on mismatch. A kit rejection propagates an error rather than publishing a cached list. No stale list reproduced under the adapter contract.
3. **Keying.** `keying/mod.rs` rotates liveness before planning. `keying/reads/{build,memo}.rs` rebuild project records, install/patch inputs, policy-derived inputs and imports; compare ordered paths, hashes, views, declared IDs and runtime presence/create flags; recheck disk evidence. Globs, closure `.git` and nonempty remote selections bypass the file memo. The saved clone retains closure paths independently of `release_closures()`; project walks are rebuilt. Warm/cold input-move and remote/gitfile tests passed. No mismatched key found within a registration.
4. **SQL.** Apart from B1, subset admission checks the live index, conflicts, HEAD, touches, listing moves, patch impact, uncertain closures and 25% cap. `journal/batch.rs` compares the growth stamp inside Main; `journal/shared.rs` couples peer withdrawal to growth. Inventory compares both sides of growth, retained rows and writer lineage. `inventory/mod.rs` tracks pending, NULL, changed, added and removed membership. Direct `results/inventory.rs:78-99` still uses `None` for the whole scan. Exact-ID/damaged-sibling, external damage, peer visibility, rollback and narrow-vs-full replay tests passed.
5. **News and context.** The authorizer and query-only stage end before arbitrary apply. Open `RETURNING`, swallowed denial, rollback, external `data_version`, old reader and ordinary arbitrary-write tests passed. Records merge newly queried retired identities in binary order; typed row replay charges rows and bytes, and the revision override replaces the final integer. History, transitions and attribution queries still run; setup checks are not file-key claims. Context carries durable rows only across tagged settlement and compares exact owner evidence before skipping current-row checks. No independent normal-path digest or status mismatch found. B3 and S1 limit that conclusion.
6. **Next candidate.** Run the combined B1 probe through Revision, Inventory and retry in that order. Include real settlement and dirty-file commits with two consumers, peer healing/rekey, retired and setup identities, and over-budget input. Compare errors, view, `same_digest`, 32-byte digest and guard revalidation to cold reads at each boundary. Keep 2/2/3 unchanged. Repeat the two Node orders and both daemon profiles, check the release `size_l` hold against 150 ms, then obtain candidate CI and authorized benchmark evidence before claiming a latency win.
