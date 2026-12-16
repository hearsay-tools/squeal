# Wave 10c-2 R2: 032-319 and 032-320

**PASS 1ef4927412488b6daef9646ac1fb92e797e1549a**. 0 blockers, 0 should-fix, 0 nits. All six [R1 blockers and S1](wave-10c-2.md) closed. Scope: `50af73a273..1ef4927412` only. This is a harness verdict, not a performance result or landing approval.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD`: SHA above, also on the Linux x64 `--no-env` boat.dev checkout. `git status --short`, `git diff --check`, `git diff --check 50af73a273..HEAD`: clean before filing. `git diff --name-only` over that range: no `src/`, `plugins/`, `Cargo.toml` or `Cargo.lock` changes. No added crate-level `tests/*.rs` binaries. Workspace `unsafe_code = "deny"` intact. `git diff --stat ace84ed8f3..HEAD -- plugins/claude-code`: empty.
- `pnpm install --frozen-lockfile`: exit 0, pnpm 12.15.0. On boat.dev with **each** of Node 26.13.0 and 22.19.0 (also checked `pnpm exec node -v`): `pnpm run lint` exit 0 (3 warnings, 2 infos), `pnpm run typecheck` exit 0, `pnpm run check:board` `161 files, 327 open and Triage rows, ok`, `pnpm run check:private 50af73a273` `1168 added lines in 29 files over 50af73a273, ok` (empty denylist skipped outside CI), `pnpm run build` exit 0, `git diff --exit-code --stat` clean. `pnpm exec vitest run test/bench/`: **11 files, 78/78** on each. `bash -n` individually on `bench/boat-*.sh` and `bench/archive-rust.sh`: all 0.
- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 50af73a273..HEAD -- bench test/bench rust)`: first wait timed out during startup. Retry and final read: revision 0, **12/12 selected current**, no known failures. Exit 3: no closure for `bench/session.mjs` or the six Rust paths. Worktree 1/2900 unknown. The review file alone had no closure at revision 1, same worktree counts. The explicit test runs above and below are the requested dual-runtime gates. No local full suite or benchmark.

From `rust/` on the same clean checkout, Rust and Cargo 1.100.1, dev/test debug info off. Each Node first on PATH and in `SQUEAL_NODE`, other in `SQUEAL_PEER_NODE`, `SQUEAL_BIN=$PWD/target/debug/squeal`:

```sh
cargo fmt --check
cargo tree --locked -p squeal-cli
cargo clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
cargo build --locked -j 2 -p squeal-cli
D='cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator'
$D --lib service::output:: -- --test-threads=1
$D --test daemon_service -- service:: --include-ignored --test-threads=1
```

All exited 0 on both. Output **3 passed, 0 failed**; service **48 passed, 0 failed** on each. Both CLI trees: zero matches for `squeal-(daemon|engine|code-pass|lint)|openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper`.

### Exact candidate CI

`gh run list --commit <sha> --json headSha,name,databaseId,status,conclusion,attempt` and `gh run view <id> --json jobs,headSha,status,conclusion,attempt`. All four at the reviewed SHA, attempt 1:

| Workflow | Run | Status at review |
| --- | --- | --- |
| Private material | 49909430028 | completed, success |
| CI | 49909430110 | `in_progress` (Node 22 shards pending) |
| Rust | 49909430012 | completed, success (Ubuntu x64, Ubuntu ARM, macOS 26) |
| Rust parity | 49909429948 | `in_progress` (Clone daemon on both Node pairings) |

## What fits

### B1 and B6: setup, rejection and completion

- Stock boat.dev had Node 24.22.1 and `/usr/local/cargo/bin/rustup`. Ran `bash bench/boat-remote.sh <epoch+300> bash bench/boat-pair.sh --rust . --cells churn --out results` with the candidate scripts. Node 26.13.0 checksum OK. `boat-pair.sh:20` installed 1.100.1 with `--no-self-update`, then reached `unsupported cell for Rust: churn`. Exit 1, `PARTIAL` said `benchmark exited 1; see run.log`, `FINISHED` contained `1`. `bench/build-pair.mjs:32-39` still checks exact Rust, Cargo and plugin versions.
- `bash bench/boat-run.sh --profile oxlint --cells churn` on pinned Node exited **2** before provisioning. Launch and remote entry use the same `profiledCells` expansion (`bench/boat-run.sh:67-73`, `bench/run-all.mjs:102-105,145`). The no-provision tests exercise TS, Rust, post-Stop and mixed groups.
- `bench/boat-remote.sh:7-31` puts the exit trap outside the timed child. In a separate real SSH check, a child wrote `scorecard.md` then exited 17. The supervisor returned 17. `boat-run.sh --attach <id> --keep` from a disposable directory fetched the scorecard, log, `PARTIAL` and `FINISHED=17`, then returned **17**. A scorecard alone no longer signals success. Launch and attach share `bench/boat-run.sh:190-202`: deadline at TTL + 120 s, SSH capped at 60 s or time left, 5 s kill grace. `test/bench/boat.test.ts` simulates missing completion on both paths (124), expired budget (124) and a terminated child (143).

### B2 and B4: real status and separate completion times

On boat.dev, `node bench/gen-project.mjs template 2 --profile oxlint`, pnpm install, Git commit. Private template permissions as in the harness (an initial group-writable Git directory was refused by scratch init). Fresh copy at the same `wt0` path per leg. Isolated HOME, runtime, cache, temp and pinned PATH as in `run-cell.mjs`. Used the real TS bundle and Cargo debug `squeal-dev` with daemon allocator. Called `driver.start`, `paired-start.checkpoint`, then `session.mjs` with `driver.sessionArgs(root)`, `--files 2 --seed 100 --steps 6 --think-min 3300 --think-max 3300 --push-wait 6000`. No exit normalization. Timings below are diagnostic milliseconds, not scored samples.

| Node | Leg | `runAll.ms` | `analysisSettleMs` | Step 0 to status row | Text/JSON exits | `checkSession` |
| --- | --- | ---: | ---: | ---: | --- | --- |
| 26.13.0 | Rust | 1254 | 2395 | 3999 | 0/0 | `[]` |
| 26.13.0 | TS | 1638 | 98 | 3527 | 0/0 | `[]` |
| 22.19.0 | Rust | 1147 | 2366 | 4000 | 0/0 | `[]` |
| 22.19.0 | TS | 1649 | 92 | 3505 | 0/0 | `[]` |

All sessions exited 0, delivered break and recovery, and returned named exits `0/0/1/0/0` on revisions 1 through 5. TS stops returned 0. Both Rust shutdowns drained, with neither live `.git/squeal` nor home `.squeal` created.

- On both Nodes, after 3500 ms `stats` showed `quiet:true`. Without `--fresh`, JSON and text exited 3: `available:false`, `reason:"stale"`, and `status unavailable (owner quiet or not current)`. With `--fresh`, both exited 0: revision 0, `available:true`, 2 current files, `Known failures: 0; all 2 test files current`. After the session, another 3500 ms and a fresh read confirmed revision 5. Appending an export to `src/m1.ts` without waiting yielded **3** and unavailable bodies in both formats with and without `--fresh`.
- `bench/bridge.mjs:66-78` charges refresh inside the status call. `squeal-daemon/src/registration/analysis/checkpoint.rs:34-55,97-116` and `src/bin/squeal_dev/bench.rs:155-215,249-257` reconcile the pinned owner around a fresh scratch read, comparing revision, key/run stamp, pending/result and analysis. A non-wait refusal withholds the snapshot. Session defaults remain 3000 to 8000 ms.
- `bench/bridge.mjs:137-156` times `run --all --wait 600000` versus `bench-run --all --wait`, no `--settle-analysis`. `bench/paired-start.mjs:37-84,112-130` separately requires code, coverage and Oxlint settlement. Each probe finished with 2 current tests, 6 code files, 0 waiting runs/records and 3 clean lint files. The delayed-coverage test on both legs kept a 20 ms checkpoint and charged 1000 ms separately. `bench/summarize.mjs:618-619,1002` grades the former and reports the latter.

### B3: exact wait identity

`bench/module-tree.mjs:1-14` shares the 25-module tree with generation and editing. Independently traversed actual import lines in a generated 53-module fixture: `reach` matched all 53 closures, including sizes 25, 15, 1, 25, 1, 3 for modules 0, 1, 24, 25, 49, 50. `bench/paired-sessions.mjs:96-162` checks the named source, advancing revision, unique exact tests and edited Oxlint path. `bench/paired-report.mjs:140-171` rechecks session rows and edit logs before scoring.

Replayed each Node's real six-step rows through `summarize` using the two-file pair fixture with matching step count, hashes and final revisions. Unmodified rows: `correctness: pass`, both error lists empty. Independently on each backend, substituting `test/m0.test.ts` for `m1` or just changing lint to `src/m0.ts` produced `wrong or late benign 0`. Duplicating the first broad test over the second produced `wrong or late broad 5`. All altered reports failed and withheld **both** scores.

### B5: write holds

`writer/transaction.rs:35-65` measures after successful BEGIN through commit/rollback. `writer/queue.rs:119-133` counts only immediate transactions for the two cumulative write fields, without a changes filter. `service/output.rs:51-56` exports both. The 270 ms SQL tests counted deferred read then immediate no-op as 1 then 2 total long holds, 0 then 1 long writes, zero committed changes. Rollback coverage passed too.

`bench/paired-writers.mjs:3-38`, `bench/paired-report.mjs:138`: replayed `summarize` on both Nodes. Fixture score 100, then 100 after a 300000 us deferred hold (0 long writes, 0 ms comparable max), then 90 after adding a 275000 us immediate no-op (1 long write, 275 ms comparable max). Diagnostics retained 2 holds and the 300 ms maximum. These are fixture scores only.

### S1: unknown process memory

`bench/processes.mjs:9-34,176-180,235-259` retains a missing pin across unreadable ticks and nulls that role and clone rather than summing siblings. `bench/paired-start.mjs:167-178` also flags a still-live unobserved host. `test/bench/processes.test.ts` proved malformed stat and unreadable cmdline both yielded null, recovery restored the full sum, and a confirmed exit allowed the remaining process to count alone.

## Next wave

Resolve pending candidate CI separately before landing. Only after landing, `032-321` owns `bench/boat-run.sh --ref ace84ed8f3 --rust <landed-sha> --profile oxlint --cells ref,wt-3,wt-6 --steps 24 --repeat 3`, then separate `size-l` with the same options. Performance, 500/500 warm inheritance and passive +120/+420 s idle remain unverified. Keep the 500 ms OpenCode Stop budget at waits 0/1500 and the release 155000-`w` proof. Re-pair a drop of at least 15 points or a healthy-limit breach.
