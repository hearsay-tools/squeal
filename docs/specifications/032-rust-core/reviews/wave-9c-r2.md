# Wave 9c R2 review: FAIL

**3 proven blockers (B1, B2, B5), 0 should-fix, 0 nits.** B3 and B4 closed. The original five examples now pass. The repaired paths still change proof verdicts in both directions and can swallow a cancellation. Three bounded-review notes below are not blockers.

Reviewed `a764d77c0d2e25a245d6aac7c701c52353fc8214..1a53b0c035e76cb7501cbae1c6d0f516d22817d7` against [R1](wave-9c.md), [the brief](../tasks/wave-9c.md) and 032 D15. Full base `7741c25d642d4577e26e2f6499ce6d96375b0235`. No reopening of R1's settled areas.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w9c-r2; git ls-remote origin refs/heads/cand/032w9c-r2`: all `1a53b0c035e76cb7501cbae1c6d0f516d22817d7`. `git diff --stat a764d77c0..HEAD`: 22 files, +1104/-66. `git diff --shortstat 7741c25..HEAD`: 99 files, +14927/-33. `git diff --check 7741c25..HEAD`: clean.
- `pnpm install --frozen-lockfile`: done, pnpm 12.15.0. `pnpm run lint`: 5484 files, 3 warnings, 2 infos, no fixes. `pnpm run typecheck` and `pnpm run build`: exit 0. `pnpm run check:board`: 161 files, 331 open and Triage rows, ok. `pnpm run check:private`: 14927 added lines in 98 files, ok (local private denylist empty, rule skipped). `git status --short`: empty after build and probes.
- Under `squeal hold`, each Node first on `PATH`, real directory then symlink to it as `TMPDIR`:

```sh
(cd rust && cargo fmt --check && cargo clippy --locked -j 2 -p squeal-hosts -p squeal-ci -p squeal-cli --all-targets -- -D warnings)
(cd rust && cargo test --locked -j 2 -p squeal-hosts -p squeal-ci -p squeal-cli -- --test-threads=2)
SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/contracts/cli/cli.parity.test.ts
pnpm exec tsx test/contracts/ci/generate.ts | cmp - test/contracts/ci/ci.jsonl
```

| Node | TMPDIR | fmt / Clippy | Rust passed / failed / ignored | CLI parity | CI vectors |
| --- | --- | --- | --- | --- | --- |
| 26.13.0 | real | clean | 200 / 0 / 0 | 277 / 277 | identical |
| 26.13.0 | symlink | clean | 200 / 0 / 0 | 277 / 277 | identical |
| 22.19.0 | real | clean | 200 / 0 / 0 | 277 / 277 | identical |
| 22.19.0 | symlink | clean | 200 / 0 / 0 | 277 / 277 | identical |

- `squeal checks`, then `squeal status --wait 60000 rust/crates/squeal-ci/src/{proof/guard,codec/mod,endpoints/hash,record/raw,record/signal,transfer/rows}.rs test/contracts/binary-gaps.ts test/contracts/ci/ci.test.ts test/contracts/cli/cli.parity.test.ts`: revision 7, six selected TS files current, no known failures. No verdict for the Rust paths. Adding the Markdown path at revision 8 gave the same six current results and no verdict for the review. Worktree: 1 unknown of 2892. No local full suite. No live daemon or store change to benchmark; paired launcher comparison remains Wave 10.
- `gh run list -c $(git rev-parse HEAD) --json databaseId,workflowName,status,conclusion,attempt` on December 15, 2026 at 06:39 CET (Europe/Warsaw): Rust `49469865624` success attempt 2 (attempt 1 failed daemon tests on ARM and macOS), Private material `49469865463` success attempt 1, Rust parity `49469865438` in progress attempt 1 (native hook processes on both Node pairings). No separate full TS CI run listed for this SHA. No hosted rerun requested here.

Paths below are relative to `rust/crates/squeal-ci/src/` unless qualified. Compared absolute paths to `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs` and `rust/target/debug/squeal` in temporary Git repos with isolated HOME, XDG config and temp dirs. Set `CI=true`, `SQUEAL_TEST_NOW_MS=1740000000000`, `SQUEAL_TEST_SETTLED_MS=-Infinity`. Compared proof stdout, stderr, status and a fresh `GITHUB_OUTPUT` on both Nodes. Used a scratch Rust helper linked to this `squeal-ci` for direct library checks.

## Blockers

### B1. Proven: the untrimmed config still decodes differently (032-289)

`proof/guard.rs:35-37` rejects invalid UTF-8 before parsing. `src/core/ci/proof-git.ts:77-83` uses `Buffer.toString("utf8")`, which substitutes U+FFFD. In a fresh repository:

```sh
printf '{"label":"\377"}' > squeal.config.json
printf before > x
git add . && git commit -qm base
printf after > x
git commit -qam head
squeal ci proof --against HEAD~ --head HEAD --ignore '**' --json --exit-code --github-output
```

- TS: `proven=true`, matched the base, ignored `x`, `diff_count=0`, exit 0.
- Rust: `proven=false`, no candidates, `squeal.config.json is not valid UTF-8`, no matched commit, exit 1.

With the bad byte inside a string at only one end, both exit 1 but the JSON differs (changed protected config vs refusal). With `{}\xff` outside a string, TS reports a JSON error, Rust a UTF-8 error at base, head or both. D15 protects machine output even when refusal is conservative.

Use the existing untrimmed `git_names::decoded_name(&blob)` and parse that text. Test inside and outside strings at both ends. Retain the passing U+00A0 suffix, U+0085 prefix and UTF-8 BOM cases (all three placements each refused identically), and legal JSON whitespace (unchanged config proved; changed config did not).

### B2. Proven: zero padding still removes the observed-read guard (032-289)

`codec/mod.rs:71-87` correctly enforces the brief's strict EOF. The break is using that rejection as absent evidence in `proof/mod.rs:97,115,204-214`. `src/core/store/transfer-bundle.ts:131-138` uses Node `gunzipSync`, which accepts zero padding. D15 and 018 D41 protect the proof outcome, not just the codec API.

Repeat R1 B2: Vitest reads `data.txt`; `inputs: ["extra/**"]`, `ci.proof.ignore: ["*.txt"]`. Record and export with `--with-input-hashes` outside the repo. Split the decompressed JSON at byte 50, gzip each piece and concatenate. Append **two zero bytes** after the second trailer (`Buffer.concat([two, Buffer.alloc(2)])`). Change and commit `data.txt` and `other.txt`. Run `ci proof --against "$base" --head HEAD --export ../in.gz --json --exit-code --github-output`.

- TS: `inputs+export`, protects `data.txt`, `proven=false`, `diff_count=1`, exit 1.
- Rust: `not a gzipped JSON file; not used`, `inputs-only`, `proven=true`, `diff_count=0`, exit 0. GitHub output names the base. This can skip required CI.

Keep `codec::gunzip` strict and its exact-EOF regression. Give proof's file and ref readers a compatible framing policy that recognizes zero padding **after** the last fully checked member. Do not trim the compressed buffer (ISIZE itself can end in zeros), accept arbitrary junk or skip a trailer check. Cover proof and GitHub output with and without padding.

### B5. Proven: a ready child can miss cancellation during spawn (032-289)

`record/signal.rs:24-31,80-89,107-111` installs handlers, reserves `-1`, spawns, then publishes the PID. The child can already be running. A handler that sees the reservation consumes the signal without forwarding it or saving it for publication. The Python ready tests allow time for publication.

Linux reproduction without a runner: compile this scratch child with `cc -O2 -static child.c -o child`.

```c
#include <signal.h>
#include <time.h>
#include <unistd.h>
static void caught(int s) { _exit(37); }
int main(void) {
    signal(SIGTERM, caught); signal(SIGINT, caught); signal(SIGHUP, caught);
    if (write(1, "ready\n", 6) != 6) return 2;
    struct timespec t, u;
    clock_gettime(CLOCK_MONOTONIC, &t);
    do { clock_gettime(CLOCK_MONOTONIC, &u); }
    while ((u.tv_sec-t.tv_sec)*1e9 + u.tv_nsec-t.tv_nsec < 1500000);
    usleep(90000);
    return 0;
}
```

Use a Python driver on a different allowed CPU. Pin only the wrapper and its inherited child to one CPU with `preexec_fn=lambda: os.sched_setaffinity(0,{cpu})` in `Popen([...,'ci','record','--',child], start_new_session=True, stdout=PIPE, ...)`. On reading `ready`, call `os.kill(wrapper.pid, sig)` once. Use a fresh process for each signal.

| Signal | TS wrapper return code | Rust wrapper return code |
| --- | --- | --- |
| TERM | -15 (5/5) | 0 (5/5) |
| INT | -2 (5/5) | 0 (5/5) |
| HUP | -1 (5/5) | 0 (5/5) |

TS itself dies early in this schedule, not a 37 pass. Rust silently completes an already cancelled command as successful. A control child returning 43 on timeout gave Rust 43 five times for TERM without tracking and 37 five times with tracking. This is a lifecycle and exit difference under D15, not a claim that TS always forwards at startup.

Own cancellation from reservation to retirement. Preserve pending signals per active reservation and atomically hand them off when publishing the child. Discard them on failed spawn, never pass them to the next slot user. Test the publication cut deterministically, plus the real wrapper, without relying on a slow interpreter. Address the retirement note below in the same owner.

## Should-fix and nits

None. The following are notes under the bounded re-review rule.

- **Plausible, B5 retirement:** `record/signal.rs:25-29,97,111`. `wait()` reaps before `Drop` clears the PID. Another thread's handler can also load a PID, pause, then signal it after reaping and reuse. Sequential consistency does not pin a process. No actual PID reuse observed. The handler uses only static atomics and `kill`, not the users mutex or Rust I/O. Preserve interrupted `errno` on failed sends. Consider one normal-context owner for forwarding and reaping, with a signal-safe notification path and no numeric PID used after reap. Test retirement while another record remains active.
- **Proven, adjacent B3 fields outside the repair:** With Vitest config `export default {test:{name:'proj\ud800'}}`, TS records that project in both descriptor and file. Rust retains it on the file but writes `""` in the descriptor (`record/raw/project.rs:48`, `record/raw.rs:59-60`). Both exports refused, exit 1. Separately set one test result's `location` to `{"path":"s\ud800","line":1,"column":2}` in an otherwise valid bundle. Both decoders accept it; TS imports `results.location_path = 's�'`, Rust NULL (`transfer/rows.rs:265`). Carry project units through descriptor construction and apply replacement to present location strings only at binding. Add separate field fixtures; neither is a remaining `fullName` failure.
- **Proven, pre-existing stderr order:** Without a runner, `ci record -- sh -c 'echo child >&2; exit 29'` prints the `nothing recorded` diagnostic before `child` in TS, after it in Rust (`src/cli/ci.ts:124-125`, `record/mod.rs:46-58`, `rust/crates/squeal-cli/src/ci/mod.rs:46-47`). Same warning and remedy, empty stdout, exit 29, no part. `ci/lib.sh`'s first-error parser is for shared commands, not record. No machine or exit change found here. The delay is observable, not a general D15 waiver: route pre-spawn diagnostics to a streaming sink if addressing this separately.

## What fits

- Scope: only TS edit is removal of five gaps in `test/contracts/binary-gaps.ts`. No root `src/` or `plugins/` edits, new external crates, restored gaps or added em-dashes in docs. The only new unsafe allowance is local to `record/signal.rs` for POSIX calls (D1 and this repair brief). `libc` was locked. Integration entry points remain `tests/ci.rs` and `tests/cli.rs`. Checks use `squeal_store::read`, export uses scratch space, transfer opens in-memory SQLite. No live store write found.
- **B2 controls:** Two and three members, an empty member, and a member with FEXTRA, FNAME, FCOMMENT and FHCRC decoded identically and protected `data.txt` (exit 1). Bad header CRC, CRC32, ISIZE, truncated second trailer and trailing `junk` were rejected by both and gave identical proof fallback (exit 0). Two-member random payloads of 32768, 65536, 65537 and 250000 bytes per member round-tripped.
- **B3:** Live Vitest and node:test repeated R1's same-line names. Each exporter got each part independently: identical decompressed bundles and output on the same input. Order `[null,"a\ud801","normal","z\ud800"]`. `node --import tsx` calling `importResults` and Rust `transfer::import_results` each gave four joined checks/results with names `""`, `a�`, `normal`, `z�`. A nested low-surrogate suite with repeated names, a lone high surrogate and U+E000 gave nine matching rows, including ` (line 1)` and correct UTF-16 order. A thrown `Error('testerr\ud805')` gave exit 1 and a failed file on both; neither part carried error text.
- **B4:** Linux raw `raw-<ff>` and literal `raw-�` with different blobs, `extra/x`, two node:test files each passing and skipping one check. Stable, unstable, touched and evidence fields matched. Both exporters on either part returned 0, two files and six results, with identical decompressed JSON. Direct `committed_inputs` lookup of the literal matched its own Git OID, absent with only the raw name. Pathspec limits remain 100 paths / 16 KiB.
- **B5 controls:** Python ready child, wrapper PID only, TERM/INT/HUP with and without node:test tracking: both returned 37 each time. Child self-TERM 143, non-executable 126, missing 127. Four concurrent Rust calls all returned 37 on one TERM despite overlapping failed spawns. After the last call and another failed spawn, each original default and ignored disposition was restored (six isolated processes).

## Inputs for the next repair

Keep B3 and B4 regressions. Repair B1 decoding, B2 proof framing and B5 signal handoff in the existing binaries. Keep strict codec checks, scratch-only writes and no TS product changes. Repeat both Nodes and both temp layouts and review the new exact SHA. This review does not clear a landing.
