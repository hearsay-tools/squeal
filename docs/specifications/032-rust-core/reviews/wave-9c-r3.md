# Wave 9c R3 review: FAIL

**1 proven blocker (B2), 0 should-fix, 0 nits.** The exact R2 examples now pass. B1 and B5 close, as do both adjacent B3 notes. B2's repaired padding check still drops observed reads and can incorrectly authorize a CI skip. One non-blocking signal note below.

Bounded re-review of `1a53b0c035e76cb7501cbae1c6d0f516d22817d7..7c2990c0d621c371c5b59ec8511c18dd97b80c0f` against [R2](wave-9c-r2.md), [Wave 9c](../tasks/wave-9c.md) and 032 D15. Full base `7741c25d642d4577e26e2f6499ce6d96375b0235`.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w9c-r3; git ls-remote origin refs/heads/cand/032w9c-r3` returned `7c2990c0d621c371c5b59ec8511c18dd97b80c0f` all three times. `git diff --stat 1a53b0c..HEAD`: 17 files, +701/-107. `git diff --shortstat 7741c25..HEAD`: 104 files, +15521/-33. `git diff --check 7741c25..HEAD` and `git status --short` clean, including after build and probes.
- `pnpm install --frozen-lockfile` done with pnpm 12.15.0. `pnpm run lint`: 5484 files, 3 warnings, 2 infos, no fixes. `pnpm run typecheck` and `pnpm run build`: exit 0. `pnpm run check:board`: 161 files, 331 open and Triage rows, ok. `pnpm run check:private`: 15521 added lines in 103 files, ok (empty local denylist, rule skipped).
- Under `squeal hold`, each Node first on `PATH` (`node -v` and `pnpm exec node -v` agreed), `TMPDIR` a directory then a symlink to it:

```sh
(cd rust && cargo fmt --check && cargo clippy --locked -j 2 -p squeal-hosts -p squeal-ci -p squeal-cli --all-targets -- -D warnings)
(cd rust && cargo test --locked -j 2 -p squeal-hosts -p squeal-ci -p squeal-cli -- --test-threads=2)
SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/contracts/cli/cli.parity.test.ts
pnpm exec tsx test/contracts/ci/generate.ts | cmp - test/contracts/ci/ci.jsonl
```

| Node | TMPDIR | fmt / Clippy | Rust passed / failed / ignored | CLI parity | CI vectors |
| --- | --- | --- | --- | --- | --- |
| 26.13.0 | real | clean | 207 / 0 / 0 | 277 / 277 | identical |
| 26.13.0 | symlink | clean | 207 / 0 / 0 | 277 / 277 | identical |
| 22.19.0 | real | clean | 207 / 0 / 0 | 277 / 277 | identical |
| 22.19.0 | symlink | clean | 207 / 0 / 0 | 277 / 277 | identical |

- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 1a53b0c..HEAD -- rust) test/contracts/binary-gaps.ts test/contracts/ci/ci.test.ts test/contracts/cli/cli.parity.test.ts`: revision 7, six selected TS files current, no known failures. No verdict for `rust/` paths. Adding the review path at revision 8 left all six current and the Markdown without a verdict. Worktree: 1 unknown of 2892. No local full suite. No live store or daemon change to benchmark; paired launcher comparison remains Wave 10.
- `gh run list -c $(git rev-parse HEAD) --json databaseId,workflowName,status,conclusion,attempt`, `gh run view` on December 15, 2026 at 07:24 CET (Europe/Warsaw): Rust `49476470278` success (Ubuntu x64, ARM and macOS 26), Private material `49476470269` success, both attempt 1. Rust parity `49476470272` in progress on attempt 2. Attempt 1 failed `hook_read::first::fresh::changed_revision_refuses_even_with_identical_keys` in the clone daemon step, outside this delta. No full TS CI run listed here. No hosted rerun requested by this reviewer.

Independent probes used temporary Git repos and private HOME, XDG config and temp dirs. Compared `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs` with `rust/target/debug/squeal` by absolute path on both Nodes. Set `CI=true`, `SQUEAL_TEST_NOW_MS=1740000000000` and `SQUEAL_TEST_SETTLED_MS=-Infinity`. Compared proof stdout, stderr, status and fresh `GITHUB_OUTPUT` bytes. Rust paths below are relative to `rust/crates/squeal-ci/src/`.

## Blocker

### B2. Proven: a zero terminator followed by more bytes still loses the export guard (032-289)

`codec/mod.rs:80-94` validates each trailer, then requires **every** remaining byte to be zero in proof mode. On both Nodes `gunzipSync` in `src/core/store/transfer-bundle.ts:131-138` stops at the **first** zero at a member boundary. `proof/mod.rs:97,115,147-154,204-214` treats the Rust decoding error as absent evidence. This changes exactly the R2 guard, verdict and GitHub outputs (018 D41, 032 D15).

Reproduce with R2's Vitest fixture: `a.test.mjs` reads `data.txt`, config `{"inputs":["extra/**"],"ci":{"proof":{"ignore":["*.txt"]}}}`. Commit the base, record and export with `--with-input-hashes` to `../out.gz` outside the checkout. Split the decompressed bytes at 50 as before. Change **only the tail**:

```js
const fs = require('node:fs'), z = require('node:zlib');
const b = z.gunzipSync(fs.readFileSync('../out.gz'));
const two = Buffer.concat([z.gzipSync(b.subarray(0, 50)), z.gzipSync(b.subarray(50))]);
const input = Buffer.concat([two, Buffer.of(0), z.gzipSync(Buffer.alloc(0))]);
fs.writeFileSync('../in.gz', input);
```

Change and commit `data.txt` and `other.txt`. Run `ci proof --against "$base" --head HEAD --export ../in.gz --json --exit-code --github-output`. Also commit `input` as `squeal-results.json.gz` on `evidence`, return to the comparison head and use `--export evidence`. Finally point `refs/squeal/$base` at that evidence commit and omit `--export`.

| Both Nodes, all three routes | Guard | Remaining | `GITHUB_OUTPUT` lines | Exit |
| --- | --- | --- | --- | --- |
| TS | `inputs+export` | `data.txt` | `proven=false`, `matched_commit=`, `diff_count=1` | 1 |
| Rust | `inputs-only` | none | `proven=true`, `matched_commit=<base SHA>`, `diff_count=0` | 0 |

The file case also diverges with just `00 01` after `two`. This is not a request to weaken strict EOF. For **proof only**, after consuming and checking the complete CRC32 and ISIZE, treat a leading zero of the remainder as Node's end marker. Otherwise require a valid next member or EOF. Keep `codec::gunzip` and `read_bundle` strict. Add these tails to `tests/ci/proof/evidence.rs` with the TS file and ref expectations above, including output bytes. No change to proof fallback policy is needed.

## Should-fix and nits

None. **Plausible note, not blocking:** `record/signal/pipe.rs:69-87` uses `pipe` then `fcntl(FD_CLOEXEC)` on each end, not atomic `pipe2(O_CLOEXEC)`. Both flags are set before a guarded spawn; the writer alone is nonblocking. An unrelated concurrent spawn during first setup could inherit an end before `fcntl`. No leak observed. If used in a broader concurrent host, prefer atomic close-on-exec creation on Linux and account for the Darwin fallback. This is separate from slot isolation.

## What fits

- **B1 closed.** `proof/guard.rs:35-41` uses `decoded_name` without trimming. With changed `x`, `--ignore '**'`, each config at base only, head only and both (other end `{}`), all 36 comparisons matched. `{"label":"\xff"}` with raw byte FF inside the string and legal `\t {}\r\n` proved when unchanged (exit 0), protected the config when changed (diff 1, exit 1). `{}\xff` outside the string, U+00A0 suffix, U+0085 prefix and BOM prefix refused with matching JSON errors (exit 1).
- **B2 controls.** Two gzip members plus `00 00` matched exactly for file, explicit ref and auto ref on both Nodes: `inputs+export`, only `data.txt` remains, `proven=false\nmatched_commit=\ndiff_count=1\n`, exit 1. Plain `junk` and a second member short one trailer byte, still ending in zero, gave matching fallback. A scratch Rust helper linked to this candidate round-tripped the two members and directly checked strict `codec::gunzip`: `invalid gzip header` for `00 00`, `junk` and `00 01`; `truncated gzip trailer` for the short member.
- **B3 adjacent notes closed.** Live Vitest `export default {test:{name:'proj\ud800'}}` kept the exact lone unit in `projects[0].descriptor.project` and `testFiles[0].project` in both parts. Injected `{"path":"s\ud800","line":1,"column":2}` into the test result of a real export. `node --import tsx` with `decodeBundle` and `importResults` in a temporary store and Rust `read_bundle` and `transfer::import_results` in `ScratchStore` each imported two results. `SELECT location_path FROM results WHERE location_line=1 AND location_column=2` returned `s` plus U+FFFD, not NULL, on both Nodes.
- **B5 closed.** Compiled [R2's exact C source](wave-9c-r2.md) with `cc -O2 -static child.c -o child` (timeout exit 0). Python driver pinned to CPU 15, `Popen` with `start_new_session=True`, wrapper and child pinned to CPU 0, no scheduler change. One `os.kill(wrapper.pid, sig)` on `ready` per fresh process. For TERM, INT and HUP, without a runner and with node:test tracking, Rust returned 37 in every cell (5/5 per signal, mode and Node, 60/60 total). Zero swallowed. TS itself died by the signal 57 times and returned 37 three times (tracked Node 22: one INT, two HUP). This is not identical startup timing: Rust forwards and reports the child's status as 018 D8 requires rather than copying TS's pre-listener race. Four concurrent Rust `record::run_cli` calls also all returned 37 for each signal, alongside 15 missing/quick pairs and another missing spawn before cancellation. A subsequent `true` returned 0.
- **Signal ownership.** `record/signal/pipe.rs:15-52` saves and restores `errno` via Linux `__errno_location` or Darwin `__error`, uses lock-free atomics and a one-byte nonblocking write with EINTR retry and overflow mask. The permanent pipe avoids closing under a handler. No handler locks, allocates or reads a PID. `record/mod.rs:109-114` reserves before spawn; failure drops the guard. `record/signal.rs:59-85,125-189` orders reservations by FIFO markers, queues pending signals and publishes under the forwarding mutex. `waitid(WEXITED | WNOWAIT)` retries EINTR without that lock. Slot removal under the lock precedes `child.wait()` and the last removal restores dispositions. Candidate tests cover forced pending handoff, failed spawn, delayed bytes across overlapping slots and restored dispositions. Linux independently probed; macOS verified by hosted Cargo, not a local Darwin run.
- **Scope.** Only TS change is deletion of the five gaps in `test/contracts/binary-gaps.ts`. No root `src/` or `plugins/` edits, new external packages in `rust/Cargo.lock`, restored gaps or added em-dashes in docs. Only new unsafe allowance: `record/signal.rs:3` for POSIX operations under D1. Integration roots remain `tests/ci.rs` and `tests/cli.rs`. Checks use `squeal_store::read`, export uses scratch space, transfer opens in-memory SQLite. No live user store write found.

## Inputs for the next repair

One owner for B2's proof-only member boundary, keeping strict codec callers and all existing regressions. Before repair three, record the single-owner rationale under `docs/process.md` step 6. Repeat both Nodes and temp layouts, the mixed-tail file/ref checks and exact-SHA review. No B1, B3, B4 or B5 reopening needed absent a new delta.
