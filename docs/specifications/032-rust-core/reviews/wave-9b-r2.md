# Spec 032 Wave 9b R2: FAIL

**1 proven blocker, 0 should-fix, 1 nit.** Do not land. B1 closes the all-off case, but disabling just one measure can still lose a failure after a rejected write. B2, B3 and B4 are repaired. This review covers [R1](wave-9b.md) and its repair delta only.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w9b-r2` and `git ls-remote origin refs/heads/cand/032w9b-r2` all gave `9a10d4c86bf6e2aa7a7e8720f4b88aae657a52ff`. Clean `cez/b71c096c` before this file. `git diff --shortstat d459962304fd3589d7828958a8ea060bae13ce41..HEAD`: 24 files, 1111 insertions, 190 deletions. `git diff --check` over that range was clean. From the original wave base `d914871e48` through R2, `git diff --name-only d914871e48..HEAD -- src plugins` printed nothing. No added `unsafe` in the Rust diff or occurrences in either new crate.

I recreated the exact commit in a shallow boat.dev checkout. `git write-tree` matched `dd721950dc54c61f8295c9194145d6fb78fea8cc`. `git rev-parse HEAD` matched the candidate. Scratch probes outside the checkout used `rustc --edition=2024` against the tested rlibs and `node --import tsx --input-type=module` against live TypeScript. No live stores. `git status --short` stayed empty.

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0, pnpm 12.15.0, Node 26.13.0 |
| `pnpm run lint` | 5484 files, 3 warnings, 2 infos, no fixes, exit 0 |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0, no plugin drift |
| `cargo fmt --check` | Exit 0, no diff. Rustup reported a self-update path error after installation. Verified `rustc` and `cargo` 1.100.1 before continuing. |
| `cargo metadata --locked --format-version 1 --no-deps` | One integration binary each: `hosts`, `code_pass`, `lint` |
| `cargo clippy --locked -j 2 -p squeal-hosts -p squeal-code-pass -p squeal-lint --all-targets -- -D warnings` | Exit 0, finished in 14.97 s |
| `cargo test --locked -j 2 -p squeal-hosts -p squeal-code-pass -p squeal-lint --tests -- --nocapture` | Per Node: 33 code, 93 hosts, 2 lint unit, 44 lint integration. 172 reported passed, 0 failed, 0 ignored. Ten offline pytest skip diagnostics in hosts. |
| `cargo test --locked -j 2 -p squeal-hosts --test hosts -- --nocapture` | After caching pytest 9.2.0: 93 passed per Node, no skip diagnostics |
| `pnpm exec vitest run test/code/crap/checks.test.ts test/policy/board-layout.test.ts` | Fallback: 2 files, 44 passed per Node |

Cargo ran under `rust/` with `CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=2`. Both Cargo test passes used symlinked `TMPDIR` and the matching Node bin first on `PATH` (26.13.0 and 22.19.0). No full suite requested locally.

`squeal checks` listed zero test files. `squeal status --wait 60000 $(git diff --name-only d459962304..HEAD)` timed out at revision 0 with the remote dormant. After an offline frozen install in the worker checkout, the repeated wait and review-path waits still reported no verdict, tests not listed, at revisions 1 and 2. Selection unknown, not a pass. Hence the explicit Vitest fallback above. Cargo checks ran separately.

Process 6c: no paired release SHA, cells, owner or job recorded for 032-284 through 287. Unverified, not a timing finding. The scratch libraries are not on the shipping launcher path. The matched launcher comparison remains Wave 10.

### Exact-head GitHub Actions

`gh run list -b cand/032w9b-r2 --commit 9a10d4c86bf6e2aa7a7e8720f4b88aae657a52ff --json workflowName,status,conclusion,databaseId,attempt` and `gh run view <id> --json jobs`:

- Rust `49445346768`: **success**, attempt 1. Ubuntu x64 `152204946679`, Ubuntu ARM `152204946293`, macOS 26 `152204946615`. `gh api repos/{owner}/{repo}/actions/jobs/<id>/logs` showed `canonical_crap_scores_are_bit_exact ... ok` and `one_of_six_lines_at_cc_36_fails_and_crosses_once_on_rejudgment ... ok` on all three.
- Private material `49445346700`: **success**, attempt 1.
- Rust parity `49445346716`: **in progress**, attempt 1, job `152204946027` running the clone daemon pairings at inspection. Final result unverified.
- No TypeScript CI run listed for this Rust and docs change.

## R2-B1 (proven, blocking, 032-284): one check off still commits only half the policy change

The R2 brief requires atomic removal for one or both checks. The new `disable_all` path meets that requirement when no measure remains. The split remains when going from **both to one**. `rust/crates/squeal-code-pass/src/crap/seed.rs:143-145` commits state deletion and `coverageChange:w` in `included`. `step.rs:191-212` writes `coverage:w` in another transaction. TypeScript `src/core/code/crap/checks.ts:195-216` commits the retained-check summary with the deletion, evidence changes and notice. D15 protects stored state and side effects.

Reproduce using `tests/code_pass/crap/checks.rs`'s `judged(&db, true, true)`. Keep threshold 3, set `step.uncovered = true` (repeat with only `step.crap = true`), and reject the summary as in `failed_summary_write_rolls_back_the_notice_states_and_evidence`:

```sql
CREATE TEMP TRIGGER reject BEFORE UPDATE ON meta
WHEN NEW.key = 'coverage:w' BEGIN SELECT RAISE(ABORT,'reject'); END;
```

My independent fixture counted `function f(x){\n return x || 2\n}` in `x.ts` at revision 1. One ready `z.ts`, key `k`, matching v4 record, lines `[7]`, covered `[0]`, functions `[[1,0,3,0,0]]`. Both measures failed. I used `VACUUM INTO` before switching and installed the trigger separately on each connection. TS `runCoverageStep` used the same ready closure, key, checks and clock as Rust `Step::run`. At revision 2, `at=20`, turning off CRAP gave the following on both Node versions:

```text
                  result    states   coverage:w       coverageChange:w
TS                throws      3      prior, both      null
Rust              Err         2      prior, both      {"revision":2,"at":20,"off":["crap"],"excluded":0}
```

The shared file evidence remained on both sides. Drop the trigger and restore both measures without changing the coverage record. At revisions 3 and 4 TS still has three states. Rust returns success with only `Complexity Pass` and `Uncovered Fail`. The old summary still says both were judged, so there is no reseed. `crap/loaders.rs:157-162` accepts the unchanged signature. The CRAP failure stays missing. Disabling only uncovered loses the other failure instead. Retrying the reduced policy rather than restoring both rewrites the already committed notice at revision 3.

**Repair:** generalize the all-off summary rewrite to the retained subset, as `removeChecks` / `without` do. Commit that intermediate summary with the removals, obsolete evidence and notice before seed or loader work. Use it for the rest of the step. Preserve evidence for a file still judged. Add both single-off rollback cases, retry and immediate policy reversal against the live oracle. Do not hold the transaction across external work.

## What fits

- **B1 normal paths (`ce54ae985c`).** Both to none, either single measure to none, and both to either single measure agreed with live TS at revisions 2, 3 (idle repeat) and 4 (both enabled). Compared raw summary and notice, state count, evidence presence and transition count. All-off left only complexity and no file evidence, `{"v":1,"since":1,"provider":4,"files":{},"threshold":3,"checks":[]}` and `off` naming just the prior measures. Repetition kept the original notice. Re-enable restored three states and evidence with zero transitions. All three all-off rollback cases also matched.
- **B4 (`b36ea2eabc`, `d20234525f`).** The dated decision in `status.md` and row 032-284 in `tasks/wave-9b.md` explicitly choose Node 26 for new judgments. My live `crapScore(36,1/6)` returned bits `4088900000000000` on Node 22 and `4088900000000001` on Node 26. Rust returned the latter. `crap/mod.rs` keeps `powf(3.0)` and `judge.rs` still uses `<= threshold`, no epsilon. `tests/code_pass/crap.rs` pins eight results independent of installed Node, with eight live comparisons on 26. `crap/boundary.rs` checks the stored 786 PASS survives unchanged inputs, then the new 786.0000000000001 FAIL crosses once on fresh coverage at threshold 786. The old row is simulated. These assertions run unconditionally in the three-target Rust matrix, unlike the optional live oracle.
- **B3 (`728a066f56`).** The private mode-0700 directory and duplex socket replace shared descriptor framing. The bridge drains worker streams, nulls child stdio and retains the process group. On each Node, I used R1's exact plugin and ESLint 10.13.0 with the shipped `lint-worker.mjs`, `x.js`, `debugger;`, guard 5000 ms, start 1500 ms. Three fresh Rust providers per Node, each `silent, noise, noise, noise, cut, cut, cut`. All 18 noisy replies and 6 silent controls contained exactly 2097152 `a` characters despite concurrent `writeSync(1, 'hello!\n')`. Live TS controls agreed. A wrapper recorded each bridge PID and socket path under a 139-byte symlinked `TMPDIR`. All ten sockets used `/tmp/sq-<hex>/bridge`. Neither socket nor parent directory remained after open or teardown. Separate configs spawned `sleep 30` on drop and on a 350 ms lint timeout. No recorded bridge or child remained in `/proc` after 100 ms. Workers were threads of those bridge processes.
- **B2 (`9a10d4c86b`).** All 18 cut calls returned the real plugin's `'🦊'.slice(0, 1)` as `"\ud83e"`, matching TS. TS `openLintStore` wrote three result/state/transition sets, including a lone low surrogate in a rule, mixed paired and unpaired units, and null-rule labels `\ud83e` versus U+FFFD. Rust `LintStore` decoded and rewrote the results under new keys. `squeal_store::read` with `dump::rows` returned 15 rows per database. Raw and decoded TS and Rust findings and transition additions matched. `lint_fingerprint` matched `lintFingerprint`: `e3ae6069a83d39c9`, `47d02f88730382b6`, `1a14e0e9285cbf7c`. Both matchers removed only the lone unit when the replacement character remained. `read_lint_news` JSON matched TS `readLintNews` bytes, and `lint_lines` matched `lintLines` UTF-8 bytes, including two distinct `+1 �` groups. Acknowledgement succeeded and the next tell was empty.

## Should-fix and nits

No should-fix. **N1 (proven, documentation):** `tasks/wave-9b.md:55` still specifies length/marker framing over stdio. Record the private socket with newline-delimited JSON instead. Do not restore the contested pipe.

## Inputs for the next wave

Repair and re-review B1 before landing. Retain the [R1 handoff](wave-9b.md#inputs-for-the-next-wave): scratch stores only, `Pass::update` then `Pass::run` before `Step::run`, loader inputs outside locks, and no implied 50 ms scheduler budget. Keep lint identities in UTF-16 until rendering. Preserve 16-file parts, one retry per key, the 5 s guard, 60 s build budget and three non-timeout failures in 600 s. No new keeper work from this delta.
