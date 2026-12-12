# Wave 3c review: FAIL

Candidate: `cand/032w3c`, `6be86373db4e488c68d7dd0ee88298afdcad1e49`.
Range: `4f2ffde25a..6be86373db`, rows 032-22 and 032-23.
Verdict: **FAIL**, five proven blockers, one nonblocking note. Review only; this file is the only committed change.

## Verification

`git rev-parse HEAD` matched the candidate; `git status --short` was empty. Local `pnpm install --frozen-lockfile` exited 0 with no lockfile change. Heavy checks ran on an isolated boat.dev sandbox with the same candidate checked out, Node 26.13.0, pnpm 12.15.0 and Rust 1.100.1. Cargo ran from `rust/`, with `nice` and `-j 2` where applicable. The sandbox's `/usr/local/cargo/bin/cargo` is the equivalent of the brief's `~/.cargo/bin/cargo`.

The baseline used unchanged candidate sources. The subsequent throwaway probes and mutations below are deliberately separate evidence, not clean-candidate passes. Every temporary edit was restored; both source trees were clean before writing this report.

| Command / evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` on boat | Exit 0; lockfile unchanged |
| `pnpm run lint` | Exit 0; 5,354 files checked, three warnings, two infos, no fixes |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; no tracked build drift |
| `nice cargo fmt --check` | Exit 0 |
| `nice cargo clippy --locked -j 2 --all-targets -- -D warnings` | Exit 0 |
| `nice cargo test --locked -j 2` | Exit 0; 244 passed, zero failed, one ignored across test binaries and doc tests |
| `nice cargo build --locked -j 2` | Exit 0 |
| `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/` | Exit 0; 18 files passed, one skipped; 228 tests passed, four skipped. Optional host-probe binary not supplied |
| `SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript timeout 600 pnpm exec vitest run test/contracts/cli/` | Exit 0; four files, 200 tests passed |
| Node 22.19.0, `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/cli/ test/contracts/ps-snapshot/` | Exit 0; five files, 202 tests passed |
| Independent public CLI probes through the real parity helpers | Two expected assertion failures for B2; git arguments/environment checks passed and overflow divergence reproduced (B3) |
| Real git overflow probe, `timeout 600 pnpm exec vitest run test/contracts/cli/zz-review-real-git.test.ts` | Exit 0, one probe passed, confirming B3 with 6,000 real untracked files |
| Temporary Rust test through the actual snapshot replay `check`, `cargo test --locked -j 2 -p squeal-ps --test snapshot review_nested_fixture_types -- --nocapture` | Expected exit 101: seven malformed inputs falsely replayed the unchanged expected output (B4) |
| Temporary CLI unit probe, `cargo test --locked -j 2 -p squeal-cli review_slow_and_fast_files -- --nocapture` | Exit 0: fast text/JSON write no record; slow text writes the CLI log; slow JSON writes stderr only |
| Owed/exclusion removal mutation, rebuilt binary, CLI parity `-t 'status-'` | Exit 0; all 140 selected tests passed, 47 skipped (B5) |
| Container-list removal mutation, snapshot replay | Expected exit 101; `containers-listed` fails at stdout byte 2186. Restored snapshot replay: both tests passed |
| No-daemon-notice removal mutation, rebuilt binary, CLI parity `-t 'dead-daemon-hashes'` | Expected exit 1; four cases failed, one passed, 182 skipped. Restored binary: all five selected cases passed |
| `squeal checks`; twice `squeal status --wait 60000 rust/crates/squeal-status/src rust/crates/squeal-ps/src test/contracts/cli/status-text-cases.ts test/contracts/ps-snapshot` | First wait timed out during startup. Second: five selected TypeScript test files current, no known failures; no listed tests under the Rust source folders. One unrelated worktree test remained unknown. Rust evidence is the explicit commands above |
| `pnpm run check:private` after the review commit | Exit 0; local denylist rule skipped with an empty-denylist warning. Exact-head candidate Private material CI below passed |
| Exact-head [Rust CI 48981023892](https://github.com/hearsay-tools/squeal/actions/runs/48981023892) | Both Ubuntu jobs passed. macOS failed the new snapshot replay (B1) |
| Exact-head [Rust parity 48981023658](https://github.com/hearsay-tools/squeal/actions/runs/48981023658) and [Private material 48981023497](https://github.com/hearsay-tools/squeal/actions/runs/48981023497) | Both passed |
| Exact-head [TypeScript CI 48981023509](https://github.com/hearsay-tools/squeal/actions/runs/48981023509) | At inspection: Node 24 and 26 jobs passed; Node 22 shards 2 through 6 passed, shard 1 still running. Full-suite result unverified |

No local full TypeScript suite was run or requested. Earlier reviews' missing benchmark comparison remains unverified, not a blocker. This range does not change the store implementation, daemon, scheduler, hooks or delivery. Initial standalone TypeScript probe attempts failed because the fixture helpers require a Vitest context; their corrected Vitest executions supply the evidence above.

## Blockers

### B1 [proven]: the new home-cache golden fails macOS

`test/contracts/ps-snapshot/cases-edges.ts:75` builds `checkouts-home-cache` only under `home/.cache/squeal/checkouts`, then unsets XDG. Production `squeal-ps/src/model/checkouts.rs:137` correctly chooses `home/Library/Caches` on macOS. The new snapshot replay has no platform placeholder adaptation.

Read the exact-head [macOS job 150653667358](https://github.com/hearsay-tools/squeal/actions/runs/48981023892/job/150653667358), including its checkout of `6be86373db4e488c68d7dd0ee88298afdcad1e49`. Fmt and clippy passed. Cargo tests fail at `tests/snapshot.rs:333`:

```text
1 of 57 cases differ:
checkouts-home-cache: stdout at byte 1778
actual flags: 2
expected flags: 4
```

This repeats Wave 3b B4 in a new fixture; it does not reopen the repaired model golden. The two missing flags belong to cache checkouts the macOS replay cannot find.

**Fix, one ps fixture worker:** reuse the model golden's `home/$CACHE` recording and platform-specific expansion/normalization, including paths and recorded collation. Retain the actual unset-XDG fallback. Require passing exact-head macOS snapshot replay; do not skip the case or alter production cache selection.

### B2 [proven]: new status boundaries narrow JavaScript strings

The shared rule requires **JavaScript types end to end**. Two public CLI probes reproduce output differences without malformed SQLite storage or a synthetic Rust-only view.

1. `squeal-status/src/lib.rs:123` converts `JsString` to lossy UTF-8 before ICU comparison. Seed a normal store and set `notes.<worktreeId>` to JSON containing two notes at `NOW-2000` and `NOW-1000`, revision 2, each with a `stopped` object: `what:"after tier"`, `commands:["\ud800z"]` in the first and `commands:["\ufffda"]` in the second. Run `status --full` on the same store and pinned clock. Both exit 0; stdout differs at byte 1398:

   ```text
   TypeScript: ... 1 × �z; 1 × �a (`squeal status --notes` lists each)
   Rust:       ... 1 × �a; 1 × �z (`squeal status --notes` lists each)
   ```

   The JSON string preserves the lone surrogate through decoding; only the injected production collator loses it. Node sorts the original strings before stdout encodes them.

2. `squeal-status/src/harness.rs:216` requires `Value::as_str` for the Antigravity manifest's version. With fixture `HOME`, `plugin.json` containing `{"version":"\ud800","disabled":true}`, `ANTIGRAVITY_CONVERSATION_ID=review-fixture` and `PLUGIN_ROOT=/opt/squeal plugin`, TypeScript accepts a nonempty string and says the installed plugin is disabled. Rust says **“No Squeal plugin is in ~/.gemini/config/plugins/squeal”**. Both exit 0; stdout differs at byte 1268. TypeScript's reader requires a nonempty string, not a semver, so rejecting this value is not its behavior.

**Fix, one status string-boundary worker:** pass UTF-16 to the existing ICU owner without replacement, and retain `JsString` for the manifest's string test. Add both CLI cases and audit the new boundaries for the same narrowing. Convert to UTF-8 at Node's corresponding encoding boundary. A NOTES disclosure is not a parity exception.

### B3 [proven]: subprocess collection changes output and does not keep its deadline

`squeal-ps/src/run.rs:36` drops stderr; `:63` joins the stdout reader without a deadline after the direct child exits. `squeal-status/src/notice.rs:269` reads stdout without an output limit. These are new production boundaries not exercised by injecting already-collected command text into the goldens.

**Docker output cap:** use a fixture executable named `docker` on PATH that writes 1,048,577 bytes to stderr and then one valid tab-separated container row to stdout, exiting 0. Call real TypeScript `listManagedContainers()` and the built Rust `ps --json`. Print only the fixture container count/name, retaining no host snapshot. Actual result:

```json
{"tsContainers":0,"rustContainers":1,"rustContainerName":"squeal-fixture","rustCode":0}
```

Node's real `execFile` rejects this with `ERR_CHILD_PROCESS_STDIO_MAXBUFFER`; Rust accepts the stdout. The promised 1 MiB default applies to stderr too.

**Deadline:** compile a standalone probe including the candidate's actual `run.rs`. `run_bounded("sh", ["-c", "sleep 2 & printf good"], 200ms, 16)` returns `Some("good")` after 2,005 ms. Real Node `execFile` with the same command and 200 ms timeout invokes its callback after 205 ms. A PATH executable can be a wrapper, so the comment that commands never leave a child holding stdout cannot establish the production bound. The same join design also exists in the notice runner.

**Git output cap:** the TypeScript notice's `spawnSync` has Node's default 1 MiB buffer. On `deadDaemonRecipe(true)`, create 6,000 empty untracked files under `many/`, with each filename 200 `x` characters followed by its index. Run both binaries with `status`, the same pinned clock and real git. Both exit 0 with no spawn error. Rust prints the no-daemon notice; TypeScript prints none because git output exceeds its buffer. A controlled git stub producing over 1 MiB independently gives the same difference.

The controlled stub also confirmed the **exact fixed git argv**, all five repository variables removed, and `GIT_OPTIONAL_LOCKS=0`, on both sides. No paths were passed to git. Those parts fit.

**Fix, one command-runner worker:** enforce the caller's full collection deadline and Node-equivalent output limits on all captured streams, including the notice's default buffer. Preserve failure-as-no-answer semantics, the fixed argv/environment, and no shell in production. Prefer one shared bounded collector with explicit caller policies over repairing two copies independently. Add production-runner tests with overflowing stderr, overflowing git output and an inherited stdout pipe.

### B4 [proven]: nested fixture input still falsely replays as green

The shared rule is **strict decoders in tests, naming the field path**. `squeal-ps/tests/snapshot.rs:172` validates `input.env` only as an object, then validates each value lazily inside the command's lookup callback. `tests/ps_snapshot/host.rs:128` and `:133` validate only the second sample's row/list containers, leaving their elements until the wait executes.

A temporary Rust test calls the candidate's actual `check` on the `unknown-option` golden, changing one input at a time. Every following malformed value is accepted and produces exactly the original complete expected output, including exit, stdout, stderr and logs:

```text
input.env.HOME=null
input.env.HOME=true
input.env.HOME=42
input.env.HOME=[]
input.env.HOME={}
input.second.tree=[true]
input.second.stores={"x":[true]}
```

The probe requiring rejection fails, exit 101. Existing `malformed_input_fails_with_its_path` passes because it mutates the parent containers without testing these nested values. The new implementation has not completed the eager validation its comment claims.

**Fix, one replay-decoder worker:** validate every environment entry and the entire second-sample delta before command execution. Reuse typed entry/row decoders and retain indexed field paths such as `input.second.tree[0]`. Add these negative probes through the real replay entry, including early-return cases; keep valid goldens unchanged. This is the same failure class as earlier Wave 3b B1, introduced in the new reader.

### B5 [proven]: status parity does not discriminate newly ported branches

The brief requires **every branch taken by a case or given a recorded reason**, and cases that fail without the code they cover. New `text.rs:134` wires `owed_line`, and `:151` wires `excluded_lines`; their visible branches have no CLI recipes or recorded reason for omission. The NOTES list the helpers and copied JSON recipes, not evidence for those branches.

Temporarily replace only:

```rust
lines.extend(owed_line(&v));
lines.extend(excluded_lines(&v));
```

with calls whose results are discarded. Rebuild the binary and run:

```sh
SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/cli/cli.parity.test.ts -t 'status-'
```

**All 140 selected tests pass**, 47 skipped, despite removing every `Checkpoint owed:` and exclusion line. This is a surviving behavioral mutation, not a compiler failure or a test of a private helper in isolation. Earlier helper goldens cannot prove this new assembly wiring.

**Fix, one status parity worker:** add CLI recipes for owed baseline and explicit-all checkpoints, excluded projects and excluded file globs, then map the newly ported TypeScript branches to their cases or justified omissions. Include the currently unrepresented `freshText` running-without-checks branch in that audit. Require the removal probes to fail against the new cases, and run those cases on both binaries. Preserve the existing narrow KNOWN gaps.

## Nonblocking notes

### N1 [proven duplication; no behavior failure established]: reuse the path helpers

New `squeal-status/src/harness.rs:316` duplicates `squeal-ps/src/model/path.rs:5`'s normalization, and new `squeal-status/src/lib.rs:160` duplicates the available public `squeal_text::work::next_step_text::posix_relative` (`:191`). This conflicts with the shared no-duplicated-helpers direction. No separate ordinary-path divergence was established. Reuse or move the existing helpers to a shared owner during repair, preserving the JavaScript string domain and path tests.

No separate nits.

## What fits

- The ordinary renderer order matches `formatStatus`; new typed text views use contextual `Fields` readers, `JsString` and `f64`. The snapshot's `All` import path supplies text/full without changing the existing default JSON leave-outs. The ISO and lease-wait moves reuse their shared owners; `Number(text)` still has one owner in `squeal_keys::js_number`. Local time continues through `squeal-zone`, including the accepted copied/missing-system-zone exception. B2 identifies newly introduced string boundary failures, not a reopening of that time-zone decision.
- The no-daemon notice is shared with `code`, and `cli/code-dead-daemon-hashes` passes against Rust and the TypeScript wrapper. Its removal produces the expected failures. Fixed git arguments/environment and no path arguments were independently checked; B3 concerns collection behavior.
- Slow-call file selection and write conditions fit: fast text and JSON leave no record, slow text appends `logs/cli-<worktree id>.log` only with the store directory, and slow JSON sends one JSON line to stderr without appending text. The independent probe moved the injected origin six seconds back, avoiding a real delay, and checked a fast origin too. Real wall-clock ISO timestamps and the `exit`/arguments format match the inspected TypeScript writer. No equality claim is made for nondeterministic measured durations.
- The added old-code/old-lint text gaps follow D8; the shared-Node text gaps follow D10's deferred pinned-Node read. The three command-path gaps on both binaries follow the explicitly permitted cutover decision. Removing the old code notice gap is justified. No broadening of the CI-command gaps was found.
- The ps snapshot keeps the sample/read/close/wait stages and delegates immutable/WAL store reads to the existing owner. Production liveness probes use signal 0; the listing paths issue no store writes or container mutations. Commands printed as remedies are output, not executed. The macOS paths compile under exact-head clippy; its earlier model and live-source tests pass before B1's new replay fails.
- The golden supplies sources, clocks, wait, uid, paths, command outputs, signal results and collation. Generation is enclosed by `withoutHostProc`; fixtures keep HOME and other discovery paths under their fixture root. The live binary test emits no host snapshot and limits diagnostics to shape keys and its own created process. The workers' live-smoke notes retain measurements and masking rules, not host process records.
- The exact-file `.private-allow` addition is acceptable. The paired `cwd` and `consumers.session_id` are fixture paths and synthetic store rows needed by the command contract. Removing that pairing would disguise the real schema without removing private data, since none was captured. The allowance is limited to this one golden; it does not authorize real sessions or host records there.

## Inputs for the repair and next wave

Dispatch B1 as portable snapshot fixtures; B2 as status string boundaries, with ownership of the shared ICU API if needed; B3 as the shared subprocess collector; B4 as eager snapshot fixture decoding; B5 as CLI parity fixtures and a branch map. Keep each worker's file ownership explicit where these meet.

Re-review the concrete counterexamples, removal mutations and exact-head macOS job. Keep transactions closed before sampling waits; preserve optional-store failure budgets, read-only store behavior, JavaScript values, existing goldens and the accepted time-zone exception. The next wave consumes these interfaces only after the blockers are repaired. Pending TypeScript CI remains unverified evidence, not an additional finding.
