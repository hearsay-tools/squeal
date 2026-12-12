# Wave 3c, round 2: FAIL

Candidate: `cand/032w3c`, `b333ba127a5db06b02fbd7bba27500c22d780c3d`.
Base: `4f2ffde25a`. Repair range: `05300e265f..b333ba127a`.
Verdict: **FAIL**, two remaining proven blockers, B2 and B3. B1, B4, B5 and N1 are repaired. One new nonblocking note, N2. This is a narrow re-review of `wave-3c.md`; its settled areas were not re-prosecuted.

## Verification

`git rev-parse HEAD` matched the candidate and `git status --short` was empty. Local `pnpm install --frozen-lockfile` exited 0 without changing the lockfile. Compilation and direct tests ran on an isolated boat.dev sandbox, cloned from a git bundle at the same exact commit, with Node 26.13.0, pnpm 12.15.0 and Rust 1.100.1. Cargo ran from `rust/`, with `nice` and `-j 2` where applicable. The sandbox's Cargo path is the equivalent of the brief's `~/.cargo/bin/cargo`.

The baseline below used unchanged candidate sources and produced no tracked build drift. Throwaway probes, the separate old-base checkout and the assembly mutation are separate negative evidence, not clean-candidate passes. The candidate sources and binary were restored, the throwaway test removed, and both candidate worktrees were clean before writing this report. Only this report is committed.

| Command / evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` on boat | Exit 0; lockfile unchanged |
| `pnpm run lint` | Exit 0; 5,354 files checked, three warnings, two infos; no fixes |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; no tracked build drift |
| Local `pnpm run check:private` | Exit 0; private-denylist rule skipped with an empty-denylist warning. Exact-head candidate Private material CI passes separately |
| `nice cargo fmt --check` | Exit 0 |
| `nice cargo clippy --locked -j 2 --all-targets -- -D warnings` | Exit 0 |
| `nice cargo test --locked -j 2` | Exit 0; 261 passed, zero failed, one ignored, including every golden replay |
| `nice cargo build --locked -j 2` | Exit 0 |
| `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/` | Exit 0; 18 files passed, one skipped; 285 tests passed, four skipped. Optional host-probe binary not supplied |
| `SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript timeout 600 pnpm exec vitest run test/contracts/cli/` | First run: exit 1, 256 passed, one failed because successive host `loadAverage` reads were 1.97 and 2.06 in `status-json-failures`. Confirmation on the restored clean candidate: exit 0; four files, all 257 tests passed |
| Public probes, `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 180 pnpm exec vitest run test/contracts/cli/zz-review-r2.test.ts` | Expected exit 1: four assertions fail, proving B2 and B3 below. Original Docker stderr overflow probe passes, both sides listing no containers |
| Independent Node 26 controls and standalone Rust probe linked to the candidate's actual `squeal-exec` | Node rejects the incomplete UTF-8 stderr tail; Rust accepts it. Node accepts a timeout handler's successful exit for `execFile` and the git caller's `spawnSync` predicate; Rust returns `None` for both |
| Candidate `nice cargo test --locked -j 2 -p squeal-exec --test collect a_grandchild_holding_stdout_does_not_hold_the_deadline -- --nocapture` | Exit 0; the test's three policies complete within their bounds. Same original 200 ms probe through `05300e265f`'s actual `run.rs`: `Some("good")` after 2,001 ms |
| New original-repro CLI cases against the binary built at `05300e265f`, `timeout 180 pnpm exec vitest run test/contracts/cli/cli.parity.test.ts -t 'lone-surrogate-notes\|antigravity-lone-surrogate-version\|dead-daemon-git-overflow'` | Expected exit 1: `status-full-lone-surrogate-notes`, Antigravity's lone-surrogate version and real git overflow fail; the other two notes forms pass. These cases pass on the candidate |
| Original Docker overflow through the old-base binary | Expected exit 1: TypeScript lists none, old Rust lists `squeal-fixture`; the candidate lists none |
| New eager-decoding test through the actual replay at `05300e265f`, `nice cargo test --locked -j 2 -p squeal-ps --test snapshot malformed_values_the_command_never_reads -- --nocapture` | Expected exit 101: all seven original malformed values still replay as `None` differences. The test also detects eight additional malformed nested values. Only test-module visibility was adjusted to run the new test there. The candidate passes it in the baseline |
| Owed/exclusion assembly removal; rebuild; `timeout 180 pnpm exec vitest run test/contracts/cli/cli.parity.test.ts -t 'checkpoint\|excluded'` | Expected exit 1: 15 failed, nine passed, 220 skipped. All 15 owed/exclusion text forms detect the mutation |
| Restore assembly, rebuild, CLI filter `'checkpoint\|excluded\|lone-surrogate-notes\|antigravity-lone-surrogate-version\|dead-daemon-git-overflow'` | Exit 0; all 29 selected cases pass, 215 skipped |
| `squeal checks`; path-specific `squeal status --wait 60000` over the changed Rust areas and CLI/snapshot contracts | Initial startup wait timed out. Subsequent result: all five selected TypeScript test files current, no known failures. No listed tests under the Rust source folders; the explicit Cargo commands supply that evidence. One unrelated worktree test remained unknown |
| Exact-head [Rust CI 48985696674](https://github.com/hearsay-tools/squeal/actions/runs/48985696674) | Ubuntu x64 and macOS pass. Ubuntu ARM fails the new git-argv test; N2 below. Overall run fails |
| Exact-head [Rust parity 48985696672](https://github.com/hearsay-tools/squeal/actions/runs/48985696672), [Private material 48985696668](https://github.com/hearsay-tools/squeal/actions/runs/48985696668) | Both pass |
| Exact-head [TypeScript CI 48985696660](https://github.com/hearsay-tools/squeal/actions/runs/48985696660) | Fails Node 22 shard 6: `test/scheduler/dormant-listing.test.ts:150`, “a held inherited failure wakes the remote at once”, expected one run, observed two. Other Node 22 shards and Node 24/26 jobs pass. The failing scheduler implementation/test are outside the repair; no cause is attributed to it |

No local full TypeScript suite was run or requested. There is no passing exact-head full-suite CI result. The failed CI results above are not overridden by local passes. Earlier reviews' missing benchmark comparison remains unverified, not a blocker; this repair changes neither store implementation, daemon, scheduler, hooks nor delivery. An initial auxiliary standalone probe compile used the old Cargo `deps` layout and did not run; recompiling against Cargo 1.100's actual artifact directories succeeded and supplies the standalone results above.

## Previous findings

| Finding | Round 2 result |
| --- | --- |
| B1, macOS home cache | **Fixed.** The fixture records `home/$CACHE`; replay expands and normalizes it for the platform. Read the entire exact-head [macOS job 150668540293](https://github.com/hearsay-tools/squeal/actions/runs/48985696674/job/150668540293): checkout is `b333ba127a5db06b02fbd7bba27500c22d780c3d`; fmt, clippy and Cargo tests pass, including snapshot `every_case_is_typescripts` and eager decoding. Round 1's same named `checkouts-home-cache` case failed on macOS without this repair |
| B2, JavaScript status strings | **Partly fixed; still blocking.** The original notes and Antigravity repros now pass and fail against the old binary. Antigravity's version remains a `JsString`. The collator's documented residual breaks public output below |
| B3, collection policies | **Partly fixed; still blocking.** Original Docker stderr overflow, inherited-pipe deadline and real git output over 1 MiB are repaired and discriminate against the old code. The replacement collector still changes two caller policies below |
| B4, eager nested decoding | **Fixed.** `Host::of` decodes the complete first and second samples before writes or execution; every environment value is read eagerly. The actual replay rejects `HOME=null`, `true`, `42`, `[]`, `{}`, `second.tree=[true]` and `second.stores={"x":[true]}` with their field paths, even for `unknown-option`. The same test fails against the old replay |
| B5, status branch coverage | **Fixed.** The new recipes and NOTES branch map cover owed baseline, owed explicit-all, running files without checks, and excluded projects/globs/both in JSON and all three text forms. Removing the two assembly lines now fails all 15 relevant text cases; restoration is green |
| N1, duplicate path helpers | **Fixed by source inspection.** `squeal_text::posix::normalize` is the shared owner for status harness paths and ps model paths; status `base_of` uses the existing `posix_relative`. The path tests and all affected goldens pass. This was duplication without an established behavior failure, so an output test cannot distinguish keeping the old equivalent duplicate |

## Remaining blockers

### B2 [proven]: `compare_utf16` still merges distinct JavaScript strings

`rust/crates/squeal-code/src/collate.rs:65` clamps each shifted private-use code point at U+F8FF. With a lone surrogate present, distinct private-use characters can therefore become the same character. This is the residual documented in `squeal-code/NOTES.md`, not an accepted spec exception. The Wave 3c shared rule is **“JavaScript types end to end”**, and row 032-22's outcome is **“print TypeScript's bytes and exit code”**. No spec/status amendment accepts a collation exception.

Node 26.13.0, `LC_ALL=en_US.UTF-8`:

```js
const a = "\uf8fe\ud800z";
const b = "\uf8ff\ud800a";
Math.sign(a.localeCompare(b)); // -1
```

The candidate sees one distinct lone surrogate. Its mapping makes the strings `"\uf8ff\ue000z"` and `"\uf8ff\ue000a"`, reversing their comparison. The committed 24-string corpus's 576 ordered pairs agree with Node, but omit this collision.

**Public repro:** use the original lone-surrogate notes recipe, replacing its two stopped commands with `a` and `b` above. Keep the two timestamps `NOW-2000` and `NOW-1000`, revision 2 and `what: "after tier"`; run `status --full` through the real parity helpers with the same store and clock. Both exit 0. Output differs at byte 1397: TypeScript lists the command beginning U+F8FE first; Rust lists the one beginning U+F8FF first. The temporary assertion requiring equal stdout fails. No malformed SQLite storage is involved.

**Fix, one collation worker:** replace the clamped substitution with comparison that preserves Node's ordering across the supported JavaScript string domain. Add this public CLI case and boundary pairs around the private-use range to the Node 26 comparison corpus. Do not treat NOTES as permission to narrow that domain. Keep the passing Antigravity and original surrogate cases.

### B3 [proven]: the shared collector still changes limit and timeout failure meanings

The callers and policy selection fit: production uses `Command::new` and exact argv, with no shell. Docker and the on-PATH Node version call use `execFile`, 3 s, default 1 MiB **per decoded stream**. The notice uses `spawnSync`, 1 s, default 1 MiB **combined raw streams**, and reads `status === 0` rather than rejecting every `error`. Fixed git argv, root cwd, removal of all five repository variables and `GIT_OPTIONAL_LOCKS=0` match TypeScript. `run_command` retains `execFileSync`, 2 s, 16 MiB stdout, ignored stderr. The failures are inside the new collector, not those call-site choices.

**1. Incomplete UTF-8 at EOF evades the decoded limit.** `rust/crates/squeal-exec/src/utf8.rs:36` leaves an incomplete sequence pending. `collect.rs:203` closes the stream without finalizing that pending sequence or checking its final decoded length.

Put an executable `docker` first on PATH. It writes 1,048,575 ASCII `a` bytes followed by raw `E2 82` to stderr, then this valid stdout row and exits 0:

```text
0123456789abcdef\tsqueal-fixture\trunning\twt-1\tnode22\tsha256:aa\t1\n
```

Node's decoder flushes U+FFFD at EOF, making stderr 1,048,578 decoded UTF-8 bytes. Real `listManagedContainers()` gets `ERR_CHILD_PROCESS_STDIO_MAXBUFFER` and returns `[]`. The candidate's real `ps --json` lists `["squeal-fixture"]` (exit 0). The standalone collector confirms `ended=Exited(0)`, `overflow=false`, raw stderr length 1,048,577 and accepted stdout `"good"`. This extends the original stderr-overflow counterexample directly into the new decoded-length policy.

**2. A timeout handler's successful exit is discarded.** `collect.rs:179` returns before sending SIGTERM; `:155` then terminates the child while leaving `Ended::Killed`. The success predicates at `lib.rs:154` and `:158` cannot see the child's subsequent exit 0.

Use this executable body, with the appropriate fixture stdout:

```js
process.on("SIGTERM", () => process.exit(0));
process.stdout.write("good");
setInterval(() => {}, 1000);
```

At a 200 ms timeout, measured Node 26 `execFile` calls back with `error: null`, stdout `"good"`. `spawnSync` returns `status: 0`, `error.code: "ETIMEDOUT"`, stdout `"good"`. The actual TypeScript caller predicates accept both. The candidate's collector returns `None` for both at about 200 ms.

This also fails through both production boundaries at their real deadlines:

- Fixture `docker` writes the valid row above and exits 0 on SIGTERM at 3 s. TypeScript lists `["squeal-fixture"]`; candidate Rust lists `[]`.
- On `deadDaemonRecipe(true)`, fixture `git` writes `?? new.ts\0`, keeps running, then exits 0 on SIGTERM at 1 s. Create `new.ts` in the fixture root. TypeScript prints the no-daemon notice naming `new.ts` and `src/gone.ts`; Rust starts directly with `Revision: 2`, omitting the notice. Both exit 0. The parity helper reports a stdout difference at byte 0.

The probes print only fixture container names and fixture status differences, not host snapshots.

**Fix, one collector worker:** finalize decoded-length state at stream end and apply the limit there. Preserve the observed post-SIGTERM exit semantics of each caller, including git's status-only predicate, while retaining the repaired inherited-pipe deadline. Add both Docker cases and the git timeout-handler case through the production runners. If parity and a chosen termination bound need a policy exception, obtain and record that decision rather than silently changing failure meaning. Keep the original overflow, exact-limit, argv/environment and inherited-pipe tests.

## Nonblocking notes

### N2 [proven CI failure; cause unverified]: the new git-argv test fails on ARM

Exact-head [Ubuntu ARM job 150668540333](https://github.com/hearsay-tools/squeal/actions/runs/48985696674/job/150668540333) fails at `rust/crates/squeal-status/src/notice.rs:343`: `git_gets_the_fixed_argv_in_the_root_with_optional_locks_off` calls `listed.unwrap()` on `None`. Its other 16 status tests pass. The same test passes in the sandbox, Ubuntu x64 and macOS. The new helper currently hides the start/exit/collection reason behind `Option`, so the log does not establish a product argv/environment defect or its cause.

This new delta evidence is a note under the narrow re-review rule. One collector/test worker should retain the collection error/status in this fixture's failure diagnostics, identify the ARM cause and fix it without relaxing the argv/environment assertions. The exact-head Rust run remains red.

No separate nits. N1 is resolved above.

## What fits and inputs for the next turn

The shared collector is the right ownership boundary; keep its explicit caller policies and all argv/environment handling. Eager replay validation now runs before early command returns and before either sample is written. The portable cache recording and the new status assembly cases close their original failures. The shared path helpers remove N1's duplication. The Antigravity reader and original surrogate repro are repaired.

Dispatch B2 to the collation owner and B3 to the collector owner, with disjoint files and the public repros above as acceptance cases. Preserve B1/B4/B5 and the settled round-1 areas. Resolve the recorded CI failures before claiming release evidence; the unrelated scheduler failure is recorded, not re-opened as a Rust-wave defect. This second-round FAIL goes to the human under `docs/process.md` step 6; this review supplies evidence, not approval of another repair or a parity exception.
