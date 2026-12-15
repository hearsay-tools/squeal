# Spec 032 Wave 9b R3: PASS

**0 blockers, 0 should-fix, 0 nits.** [R2](wave-9b-r2.md) B1 and N1 are closed. Both single-check removals now roll back without losing a failure. This verdict covers the repair delta, not the separate CI gate.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w9b-r3` and `git ls-remote origin refs/heads/cand/032w9b-r3` all returned `351cb4eacd2d3accd7df8599c38f2665a2815544`. Clean `cez/f25cfb93` before this file. `git log --oneline 9a10d4c86bf6e2aa7a7e8720f4b88aae657a52ff..HEAD` includes the R2 review itself (`f2d899d03f`) and two repairs (`2e8385fed8`, `351cb4eacd`). `git diff --check` over that range was clean. From `f2d899d03f`, 5 files changed, 353 insertions and 118 deletions.

`git diff --name-only d914871e48..HEAD -- src plugins` printed nothing. `git diff d914871e48..HEAD -- rust | grep -Ec '^\+.*\bunsafe\b'` returned 0 matches. No `unsafe` in either new crate. The Darwin FFI in `squeal-hosts/src/process/pgrp.rs:57,64` predates the wave.

The shallow boat.dev checkout had the same HEAD and `git write-tree` returned `4fae05beb296c086952301440dc21913440ee741`. `git status --short` stayed empty through the build and probes. Rust 1.100.1, `CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=2`. Both test passes put the named Node first on `PATH` and used `TMPDIR=/tmp/r3tmp` symlinked to `/tmp/actual`.

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0, pnpm 12.15.0, Node 26.13.0 |
| `pnpm run lint` | 5490 files, 3 warnings, 2 infos, no fixes, exit 0 |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0, no plugin drift |
| `cargo fmt --check` | Exit 0, no diff |
| `cargo metadata --locked --format-version 1 --no-deps` | One integration target per crate: `hosts`, `code_pass`, `lint` |
| `cargo clippy --locked -j 2 -p squeal-hosts -p squeal-code-pass -p squeal-lint --all-targets -- -D warnings` | Exit 0, finished in 31.80 s |
| `cargo test --locked -j 2 -p squeal-code-pass --tests -- --nocapture` | Node 26.13.0 and 22.19.0: 39 passed, 0 failed, 0 ignored each, including all seven rollback tests. `tsx` installed. |
| `pnpm exec vitest run test/code/crap/checks.test.ts` | 12 passed per Node |

`squeal checks` listed 0 test files. After `pnpm install --offline --frozen-lockfile` in the worker checkout, `squeal status --wait 60000 $(git diff --name-only 9a10d4c86b..HEAD)` twice returned 3 at revision 0: remote dormant, tests not listed. The review file gave the same result twice at revision 1. The pathless wait returned quiet at revision 2 with no affected test files and tests still unlisted. Named selection unknown, not a pass. Hence the targeted Vitest fallback above. Cargo ran separately. No local full suite.

### Exact-head GitHub Actions

`gh run list -b cand/032w9b-r3 --commit 351cb4eacd2d3accd7df8599c38f2665a2815544 --json workflowName,status,conclusion,databaseId,attempt,headSha`, `gh run view <id> --json attempt,status,conclusion,jobs` and `gh api repos/{owner}/{repo}/actions/jobs/152215879153/logs`:

- Rust `49448529644`, attempt 1: Ubuntu x64 and macOS 26 passed. Ubuntu ARM failed in `squeal-dev`, `hook::engine::tests::unsafe_socket_silent_listener_and_invalid_root_are_not_absence`. After dropping the listener, `lookup().ok().unwrap()` got `None` at `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/engine/tests.rs:266`. All seven new rollback tests had passed there. No daemon diff in Wave 9b. Cause unverified, not attributed to this repair. Attempt 2: ARM job `152219832460` in progress at inspection.
- Rust parity `49448529692`, attempt 1: clone daemon pairings in progress.
- Private material `49448529675`, attempt 1: success. No TypeScript CI run listed.

## What fits

### R2-B1 closed: one durable removal before judgment

`rust/crates/squeal-code-pass/src/crap/seed.rs:67-175` partitions the previously judged measures, not the requested ones. `without` retains the old policy fields and removes only obsolete paths from files, quiet and brought. `remove_checks` reads the retained states before deletion. One `Store::write` removes states and obsolete evidence, writes the notice and updates the summary. An error unwinds the transaction before the caller can replace its summary. On success `step.rs:89-105` uses the returned summary before the idle return, seed or loader reads. The final comparison uses that same summary. No transaction spans external work. This matches `src/core/code/crap/checks.ts` and `step.ts` under D15.

**Independent probe.** Outside the checkout, `rustc --edition=2024` linked a scratch driver against the tested `squeal_code_pass` and `squeal_keys` rlibs. I counted `function x(x){\n return x || 2\n}` in `x.ts` at revision 1. Loader `z.ts`, key `k`, matching v4 record, lines `[7]`, covered `[0]`, functions `[[1,0,3,0,0]]`, threshold 3. Complexity passed, CRAP and uncovered failed. I copied the committed store with `VACUUM INTO` for live `runCoverageStep` via `node --import tsx --input-type=module`. Each side used the same closure, checks and clock (`revision * 10`). On each connection at revision 2:

```sql
CREATE TEMP TRIGGER reject BEFORE UPDATE ON meta WHEN NEW.key = 'coverage:w' BEGIN SELECT RAISE(ABORT,'reject'); END;
```

I ran both `both -> uncovered` and `both -> crap`. After each rejection I dropped the trigger and took separate retry and reversal branches, with unchanged loader inputs. I compared all columns in ordered `meta` (raw strings), `states`, `transitions` and `views` after revisions 2, 3 and 4. Rust also rejected any redundant identical summary update after rollback.

| Branch | Rust and live TypeScript on both Nodes |
| --- | --- |
| Reject removal | `Err` / throw `reject`. Exact prior snapshot: three states, both failures, shared evidence, no notice. |
| Retry reduced policy | Two states, retained failure and evidence. `coverage:w.checks` names only the survivor. Notice at revision 3, `at:30`, `off` names only the disabled measure, `excluded:0`. Unchanged at 4. |
| Immediately restore both instead | Revisions 3 and 4 equal the original snapshot. No missing failure or extra notice. |
| Also exclude a second judged file `y.ts` | Rejection restored both files. Retry removed only `y.ts` evidence, preserved `x.ts` evidence and counted `excluded:1` once. |
| Reject only the later threshold-7 summary | A trigger restricted to `json_extract(NEW.value,'$.threshold')=7` left the intermediate threshold-3 summary and revision-2 notice committed. Retry did not move that notice. |

`24 post-step snapshots matched` per Node: two retained measures, four branches apiece, three snapshots each. No new transitions. All-off rollback, retry and reversal also passed in the candidate tests. Scratch stores only.

### R2-N1 closed: bridge description

`tasks/wave-9b.md:55` now says newline-delimited JSON over a private Unix domain socket. `provider/eslint/socket.rs:40-43` creates the mode-0700 directory and listener. `thread.rs:19-38,93-95` connects, frames lines, drains the worker streams and nulls child stdio. No bridge code changed.

## Blockers, should-fix and nits

None in the delta. Confirm the separate ARM rerun and verify exact-head CI before landing. No D15 exception requested.

## Inputs for the next wave

Keep the [R2 handoff](wave-9b-r2.md#inputs-for-the-next-wave): scratch stores only, `Pass::update` for all changes before `Pass::run`, then `Step::run`. Resolve loader inputs outside locks. No implied 50 ms scheduler budget. Keep lint identities in UTF-16 through comparison, 16-file parts, one retry per key, 5 s guard, 60 s build budget and three non-timeout failures in 600 s. Process 6c: no paired release SHA, cells, owner or job recorded for 032-284 through 287. Performance unverified. These scratch paths are not on the shipping launcher. Matched launcher comparison remains Wave 10.
