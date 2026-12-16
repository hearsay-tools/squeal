# Wave 10c-2: 032-319 and 032-320

**FAIL 50af73a2734610e11e0bfc224d1a5646b2b5cfe1**. Six proven blockers, one nonblocking note, no nits. Do not start `032-321`. The stock boat image stops before the build. Bypassing that failure, the real Rust session fails the status gate. The report can also credit different work.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD`: SHA above. `git status --short`, `git diff --check` and `git diff --check fee0a744da..HEAD`: clean. Exact shallow HEAD and clean tracked tree also checked on Linux x64 boat.dev (`--no-env`). `git diff --name-only fee0a744da..HEAD -- src plugins` and added `rust/crates/*/tests/*.rs`: empty. `rust/Cargo.toml` retains `unsafe_code = "deny"`. `git diff fee0a744da..HEAD -- rust/Cargo.lock`: only `+ "squeal-status",` for `squeal-daemon`.
- `pnpm install --frozen-lockfile` succeeded (pnpm 12.15.0). Both Node 26.13.0 and 22.19.0: `pnpm run lint` exit 0 (3 warnings, 2 infos), `pnpm run typecheck` exit 0, `pnpm run check:board` (`161 files, 327 open and Triage rows, ok`), `pnpm run build` exit 0 with no tracked diff, `pnpm exec vitest run test/bench/` **61/61**. `pnpm run check:private fee0a744da` locally on each: `4537 added lines in 69 files over fee0a744da, ok`; empty private denylist skipped locally. Before the rerun, Node 26 under concurrent builds had 60/61, `test/bench/stores.test.ts:70` timed out at the 5 s limit.
- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only fee0a744da..HEAD -- bench test/bench)` after an initial timeout: revision 0, no known failures, 10/10 selected current, exit 3. No closure for `bench/{README.md,archive-rust.sh,boat-pair.sh,session.mjs}` or Rust. One worktree test unknown at that check. The later path wait on this review alone gave no verdict (no test closure, exit 3), 0 known failures, 31/2898 worktree test files not current (7 stale, 24 unknown). No local full suite or benchmark run.
- `gh run list --commit <candidate> --json headSha,name,databaseId,status,conclusion,attempt` and `gh run view <id> --log-failed`: all completed, attempt 1 at the exact SHA.
  - CI `49897126366` **failure**. Node 22 shards 1 and 2 failed Docker image builds in `remote-host` and `remote-lane`; shard 5 `serve-before-lookup.test.ts:243` missed the apply turn in 60000 ms.
  - Rust `49897126287` **failure**. macOS 26 `squeal-exec/tests/collect.rs:258` got `Some("good")` instead of `None` after SIGTERM; both Ubuntu jobs passed.
  - Rust parity `49897125973` **failure**. `Clone daemon on both Node pairings` on Ubuntu, 105 passed, one failed. `hook_read::first::fresh::changed_revision_refuses_even_with_identical_keys` hit `DatabaseBusy` (261, `database is locked`) at `tests/common/engine/journal.rs:157`. The same filter passed in a targeted `store_and_engine` run on both pairings (one test each).
  - Private material `49897126090` **success**.

The failing CI assertions are outside the diff. Causation is unproven.

From `rust/` on boat.dev, Rust/Cargo 1.100.1, dev/test debug info off, selected Node first on PATH and `SQUEAL_NODE`, other executable `SQUEAL_PEER_NODE`, `SQUEAL_BIN=$PWD/target/debug/squeal`:

```sh
cargo fmt --check
cargo tree --locked -p squeal-cli
cargo clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
cargo build --locked -j 2 -p squeal-cli
T='cargo test --locked -j 2'; S=--test-threads=1
D="$T -p squeal-daemon --features daemon-allocator"
$T -p squeal-status -- $S
$D --test daemon_service -- service:: --include-ignored $S
$D --test hook_process -- fixture:: --include-ignored $S
$D --test store_and_engine -- --ignored analysis:: $S
$D --test store_and_engine -- --ignored hook_read::first::fresh::changed_revision_refuses_even_with_identical_keys $S
$D --lib -- $S
$D --lib -- --include-ignored $S
```

Both Node versions: fmt, tree, clippy and build exited 0. `squeal-status` 25 + 1 passed, service 48/48, fixture 2/2, analysis 4/4. Ordinary library tests: 271 passed, 0 failed, 127 ignored on each. `grep -E 'squeal-(daemon|engine|code-pass|lint)|openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper'` on each CLI tree: zero matches.

The extended library run including ignored tests exited 101 on both: Node 26 **395/398**, Node 22 **393/398**. Failures under `service::faults::hooks_test::driver::fast::live`:

- Both: `idle_poll_after_record_timeout_counts_no_news_hold_on_own_new_turn` and `no_record_after_grace_charges_immediately_even_on_quiet_codex` expected grace (`tests/service/fast/policy.rs:155,37`). `three_confirmed_revision_misses_do_not_install_unchecked_idle` got `Unavailable` on 26 and `TimedOut` on 22 (`races.rs:83,69`).
- Node 22 also: `concurrent_record_keeps_its_idle_turn_through_silent_fast_handoff` expected grace and `registered_policy_overflow_spends_once_before_output` got `Unavailable` (`live.rs:136,105`).
- Retried those five filters with `TMPDIR=/dev/shm` and the same budgets. Node 22 passed 5/5. Node 26 passed 3/5: `concurrent_record` expected grace and `three_confirmed_revision_misses` timed out. Not a green extended run. No before/after evidence tying these timing failures to this range.

## Blockers

### B1 (proven, 032-320): the remote entry exits on the stock Rust installation

`bench/boat-pair.sh:19-24`. On the no-env image `rustup` was already on PATH under `/usr/local/cargo/bin`, not `~/.cargo/bin`. The first invocation installed 1.100.1 but exited 1. Repeating via `bash bench/boat-pair.sh --rust . --cells churn --out results` with the pinned Node also returned 1: `rustup is not installed at '~/.cargo'` (home abbreviated). `PARTIAL` said `pair exited 1; see run.log`, `FINISHED` existed. It never reached the JS parser, which separately rejected `churn`. This install is unconditional for supported cells too.

Use `rustup toolchain install 1.100.1 --profile minimal --no-self-update` (exit 0 on that image). Keep the exact toolchain checks. Smoke-test the actual entry with a system rustup and a deliberately rejected cell before spending a run.

### B2 (proven, seam): normal think time fails status and quiet output still claims currency

`bench/session.mjs:39-40,335-352`, `bench/paired-sessions.mjs:47-49`; under `rust/crates/squeal-daemon/src/`, `service/mod.rs:35`, `registration/drive.rs:185-190,293-305`, `registration/analysis/checkpoint.rs:209-225`, `bin/squeal_dev/bench.rs:187-201,222-254`. Non-wait reads do not refresh. After 3 s the owner can be quiet, so the checkpoint correctly refuses currency. The CLI still prints the unqualified store snapshot. In the probe, `stats` showed `quiet:true`; JSON exited 3 with `available:true`, daemon alive, 2 current files and 14 current checks. Text exited 3 with `Known failures: 0; all 2 test files current`.

The session sleeps 3-8 s before the timed status calls. At 3300 ms the actual Rust step 1 returned **3/3** versus TS **0/0**. Both session processes exited 0, but `checkSession` returned `["status 1"]` versus `[]`. The Rust leg therefore fails even after a clean edit. `tests/service/bench.rs:178-179` checks the quiet exit alone, not the body or caller.

Return an explicitly unavailable/noncurrent rendering when the owner cannot substantiate the D9 counts. Establish a fresh, pinned owner cut for the measured pathless calls, accounting for refresh cost explicitly. Do not turn exit 3 into a pass or shorten the think times. Exercise both renderings after quiet and after a real edit with the actual session gate.

### B3 (proven, 032-320): the gate accepts an unrelated wait

`bench/paired-sessions.mjs:91-114`, `bench/paired-report.mjs:197-236`. The gate checks that test and lint lists are nonempty and rejects some bad states, but does not check path identities. For broad edits it also checks the test count. Matching compares edit hashes and endpoint keys, not which work the intermediate waits certified. A group-root edit can miss dependents and still get credit once the last broad edit replaces the results.

Replayed the real six-step rows through `summarize` with the paired-report unit fixture adjusted to two files and status exits normalized to isolate B2. Changed only the Rust benign `src/m1.ts` selection to `tests:["test/m0.test.ts"], lint:["src/m0.ts"]`. Both control and altered report: `correctness: pass`, both error lists empty, same scores. `checkSession` also accepted a duplicate replacing a broad test in the TS rows.

Normalize TS objects and Rust paths, require the exact unique expected test closure (the generated group tree, or every test on broad), and the edited source's Oxlint result. Check the named request and revision, and reject partial, extra or duplicate work before comparing. Add a negative replay for each backend.

### B4 (proven, 032-320): full-run overhead has different finish lines

`bench/bridge.mjs:136-155`, `bench/paired-start.mjs:116-120`, `bench/summarize.mjs:147-154,627-630,1008-1026`. TS times `run --all --wait 600000` only. In the two-file TS control it exited 0 with `5 files wait for coverage records`. Rust includes `--settle-analysis` in that timer. The later common settlement poll does not update `runAll.ms`. Thus `cmd.runAll` compares different work and `cmd.runAll.overhead` grades it against 1.3x and 2x on single-root cells.

Time the test-only checkpoint on both and retain separate, mandatory analysis settlement on both, or use one common end-to-end settlement boundary and keep unequal raw command times diagnostic. Test with delayed coverage after the last result.

### B5 (proven, seam): a deferred read counts as a long write

`bench/paired-report.mjs:130-140`, `bench/summarize.mjs:362-367`; `rust/crates/squeal-daemon/src/{journal/batch.rs:46-49,writer/transaction.rs:35-65,writer/queue.rs:116-136}`. The no-delta ledger cursor check uses a deferred read. Rust times every transaction from BEGIN and aggregates both modes. TS `src/core/store/long-write.ts:30-38,64-77` times write-lock ownership from BEGIN IMMEDIATE. Slow reads or a descheduled reader need not hold a write lock.

In the isolated report replay, adding one 300000 us deferred ledger hold with zero changes moved `store.longWrites` from 0 to 1 and the fixture Rust score from 90 to 80. These are fixture scores, not performance results. Keep all-transaction diagnostics, but expose cumulative immediate-only count and max for comparison, or withhold the unequal metric on both sides. The last 16 samples cannot reconstruct totals. Retain immediate no-op holds.

### B6 (proven, 032-320): profiled failures can leave the fetcher waiting forever

`bench/boat-run.sh:62-69,146-181,194-195`, `bench/run-all.mjs:134-150,153-158`. With `--profile oxlint --cells churn` and no `--rust`, the outer script skips the Rust-only guard and launches plain Node without the marker trap. On boat, `node bench/run-all.mjs --profile oxlint --plugin plugins/claude-code --out <empty-dir> --steps 24 --cells churn` exited 1 at `assertSupported` and left **zero files**. Neither completion predicate can become true. The unbounded SSH loop also outlives TTL if a killed Rust wrapper never publishes `FINISHED`. A report-only failure can produce `scorecard.md` and exit 1 without `PARTIAL` in the TS-only path.

Validate profiled cells before provisioning. Give every profiled launch an outer exit recorder independent of the child timeout, propagate nonzero exits, and bound polling for both launch and attach. Test early rejection, summary failure and missing marker without running a benchmark.

## Should-fix

**S1 (plausible): partial process samples.** `bench/processes.mjs:63-77,176-216` filters failed `/proc` inspections before computing gaps. `bench/paired-start.mjs:156-166` records an unobserved host with null start ticks. A transient inspection failure on a still-live child could therefore yield a partial clone total. Distinguish confirmed exits from unreadable pinned processes and mark that tick unknown. No unrelated kill or zero-valued failed rollup observed.

## What fits and how to repeat the seam check

- `bash bench/archive-rust.sh HEAD <archive>`; `buildPair` into a fresh directory, then resumed the same extracted build after a cockpit restart. Both `cargo build --release --locked -j 2 -p squeal-daemon --features daemon-allocator --bin squeal-dev` and `cargo build --release --locked -j 2 -p squeal-cli --bin squeal` succeeded without extra assets. CLI and daemon reported 0.1.812. `git diff ace84ed8f3..HEAD -- plugins/claude-code` empty. Rust shell path rejected `churn`, `ff-known`, `age-store`, `store-7g` and `@contention` with exit 2 before provisioning. The Rust launcher reserves 600 s of the 21600 s TTL. `run-all.mjs:235-253` checks the forecast before each pair, not between legs, and records a partial result on insufficient budget. This does not bound the fetch loop (B6).
- On boat only, generated `gen-project.mjs <dir> 2 --profile oxlint`, installed with pnpm, committed, copied to the same canonical temporary `wt0` for each leg, private HOME, runtime, cache, temp and PATH as in `run-cell`. `driver.start` validated init/ensure/ping IDs and ready version, then NUL-delimited registration. Actual register returned `registration`, not an observation; `stats` supplied `roots`, not `registrations`. The adapter consumes both correctly. Rust `full()` returned `ok:true,timedOut:false,total:2,passed:2,executed:2`, zero failed/unknown. Cold trace ms (registered, ACK, publication, commit, visible): `59,1235,1235,3091,3095`. Live host PID observed. Oxlint and ESLint PID slots are wired at `registration/analysis/lint.rs:132,140`; no claim that every short-lived helper was sampled. In a separate linked `wt1` smoke both backends inherited 2/2 with zero executions, same key hash. Rust peer commit time null, visibility present.
- `register` and hook roots agree on anchor, root, home, `/usr/bin/git`, `process.execPath` and the plugin CLI bundle. Registration stdin carries `HOME`, `PATH` (pinned Node first), `TMPDIR`, `GIT_NO_REPLACE_OBJECTS=1`, `XDG_RUNTIME_DIR` and `XDG_CACHE_HOME`. The fixture pins the session parent by PID, start ticks and PID namespace. `statusCommand` puts `--json` before wait arguments, preserving the positional server, root and registration. The waiter reads the TS verdict or the Rust `selection`, `wait` and `status` envelope. `full()` rejects a nonzero exit before reading the result as success.
- Appended `debugger;` then restored `src/m1.ts` (substitute for `m24` on two files). Both gave `eslint(no-debugger)` on the new blob at revision 1 then pass on the restored blob at 2. Launched real `session.mjs` with bridge session args, seed 100, six steps, 3300 ms think and 6000 ms push budget. `hookFixture` bound SessionStart, PreToolUse, PostToolBatch and Stop, all exit 0. Both delivered failure and recovery. Named JSON waits returned settled pass/pass/fail/pass/pass, exits 0/0/1/0/0, revisions 3-7. Broad selected both tests and core lint. Only the pathless calls differed as in B2.
- Both `evidence` checks: 14 current checks, three each counts/complexity/CRAP/uncovered/lint, two manifests, seven parts. Matching key hashes `a2e681a7…` cold and `2972a809…` final. `stop` unregistered cleanly, `drained:true`, all three writers closed, changes `1176/439/70`, no failures or ambiguity. Scoped process lookup found one Rust owner versus two TS daemons and a store in the linked probe. Simultaneous PSS/RSS present. Cleanup checks PID/start ticks and store role; no owners remained. Missing rollups propagate null.
- Checked scratch paths, read-only `SQLITE_OPEN_NOFOLLOW`, pinned registration before/after dispatch, owner reconciliation and wait confirmation over revision, key/run digest and lint. No live stores used. Rust had neither `.git/squeal` nor home `.squeal` at shutdown. TS and the offline normal layout were confined to disposable clones. `offlineImpact` copied closed databases at the original IDs. Both real `impact --json` commands returned 0 with current coverage and two files. All three stores on both legs: integrity `ok`, zero FK violations. Short Rust impact had no RSS sample and reported null, not zero.

## Next wave

Repair and re-review before landing. Repeat the small bridge check with actual default pauses and the negative report cases. Resolve candidate CI separately. Performance, 500/500 warm joins and long idle remain **unverified**, not implied by the probe. After PASS and landing, `032-321` uses `bench/boat-run.sh --ref ace84ed8f3 --rust <landed-sha> --profile oxlint --cells ref,wt-3,wt-6 --steps 24 --repeat 3`, then a separate `size-l` run with the same options. Keep passive +120/+420 s on `wt-3`, the 500 ms OpenCode budget at waits 0/1500 and the 155000-`w` process proof. Re-pair a drop of at least 15 points or a healthy-limit breach.
