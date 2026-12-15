# Wave 9c review: FAIL

**5 proven blockers, 0 should-fix, 0 nits.** Two paths let `ci proof` tell CI to skip a run TypeScript would require. The other three lose test identities, drop valid endpoint evidence or leave a wrapped command running after cancellation.

Reviewed `7741c25d642d4577e26e2f6499ce6d96375b0235..a764d77c0d2e25a245d6aac7c701c52353fc8214` on 2026-12-15. Spec 032 D15 applies. The Rust-only `.git` change in `032-290` is intentional.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD; git ls-remote origin refs/heads/{cand/032w9c,main}`: HEAD and remote candidate both `a764d77c0d2e25a245d6aac7c701c52353fc8214`; remote main `7741c25d642d4577e26e2f6499ce6d96375b0235`.
- `git diff --stat 7741c25..HEAD`: 93 files, 13,889 insertions, 33 deletions. `git diff --check 7741c25..HEAD`: clean. Only TS change: remove five `KNOWN` entries in `test/contracts/binary-gaps.ts`. No `src/` or `plugins/` edits at the root, new external crates, added unsafe code or added em-dashes in docs. Integration binaries remain consolidated under `tests/ci.rs` and `tests/cli.rs`.
- `pnpm install --frozen-lockfile`: exit 0. `pnpm run lint`: 5,484 files, 3 warnings, 2 infos, no fixes. `pnpm run typecheck`: exit 0. `pnpm run check:board`: 161 files, 331 open and Triage rows, ok. `pnpm run check:private`: 13,889 added lines in 92 files, ok; local private denylist empty, that rule skipped. `pnpm run build`: exit 0. `git status --short`: empty.
- From `rust/`: `cargo fmt --check` and `cargo clippy --locked -j 2 -p squeal-hosts -p squeal-ci -p squeal-cli --all-targets -- -D warnings`: both exit 0.

Ran the following under `squeal hold` with each Node first on `PATH`, once with normal `TMPDIR` and once with a symlink to a temporary directory:

```sh
(cd rust && cargo test --locked -j 2 -p squeal-hosts -p squeal-ci -p squeal-cli -- --test-threads=2)
SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/contracts/cli/cli.parity.test.ts
```

| Node | TMPDIR | Rust passed / failed / ignored | CLI parity passed |
| --- | --- | --- | --- |
| 26.13.0 | normal | 187 / 0 / 0 | 277 / 277 |
| 26.13.0 | symlink | 187 / 0 / 0 | 277 / 277 |
| 22.19.0 | normal | 187 / 0 / 0 | 277 / 277 |
| 22.19.0 | symlink | 187 / 0 / 0 | 277 / 277 |

`pnpm exec tsx test/contracts/ci/generate.ts | cmp - test/contracts/ci/ci.jsonl` under the symlink on both Nodes: identical. All 28 vectors covered: 7 git names, 1 `end-child-start`, 14 `withheld-record`, 6 `withheld-export`.

`squeal checks`, then `squeal status --wait 60000 rust/crates/squeal-hosts/src/container/consent.rs rust/crates/squeal-ci/src/lib.rs rust/crates/squeal-cli/src/{checks,ci}/mod.rs test/contracts/binary-gaps.ts test/contracts/ci/ci.test.ts test/contracts/cli/cli.parity.test.ts`: revision 7, six selected TS files current, no known failures. No Squeal verdict for the four Rust paths. Worktree: 1 unknown out of 2,892. Adding the review path at revision 8 gave the same six current results and no verdict for the Markdown file. No local full suite.

`gh run list -c $(git rev-parse HEAD) --json databaseId,workflowName,status,conclusion,attempt` on the candidate at 05:47 CET (Europe/Warsaw): Rust `49462688927` succeeded on attempt 2, Private material `49462688931` succeeded on attempt 1. CI `49462688987` succeeded on attempt 1. Rust parity `49462689023` still running on attempt 1. No hosted reruns requested. No live daemon/store cutover or benchmark in this review.

## Blockers

Paths below are relative to `rust/crates/squeal-ci/src/` unless otherwise noted. I compared `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs` with `rust/target/debug/squeal` from disposable repositories, using absolute executable paths, isolated HOME and XDG config, symlinked paths, `CI=true`, `SQUEAL_TEST_NOW_MS=1740000000000` and `SQUEAL_TEST_SETTLED_MS=-Infinity`. For proof, `GITHUB_OUTPUT` was a fresh scratch file per call.

### B1. Proven: trimming config changes a refusal to a proof (`032-289`)

`proof/guard.rs:35` reads the config blob through `git_names/mod.rs:68-69`, which calls `.trim()`. This removes more than JSON whitespace.

Commit `printf '{}\302\240' > squeal.config.json` (trailing U+00A0). Keep the config unchanged and add `x` in the next commit. With `base` the first SHA, run `ci proof --against "$base" --ignore '**' --json --exit-code --github-output`.

- TS: invalid JSON at position 2, no candidates, `proven=false`, exit 1.
- Rust: ignored `x`, matched the base, `proven=true`, exit 0. The GitHub output also changed. Leading U+0085 reproduced the issue.

Read `cat-file blob` with `git_bytes`, decode without trimming, and parse the exact text at both commits. Cover both ends and assert the JSON, output file and exit status (018 D41, 032 D15).

### B2. Proven: a valid multi-member gzip loses the observed-read guard (`032-289`)

`codec/mod.rs:68-87` uses the last eight bytes as the only trailer and requires the first deflate stream to consume everything. RFC 1952 permits a sequence of members. This is not a request to tolerate trailing garbage.

Record Vitest reading `data.txt` with `fs.readFileSync`, `inputs: ["extra/**"]` and `ci.proof.ignore: ["*.txt"]`. Export with `--with-input-hashes` to `out.gz`. Repackage that one JSON document with Node:

```js
const fs = require('node:fs'), z = require('node:zlib');
const b = z.gunzipSync(fs.readFileSync('out.gz'));
const two = Buffer.concat([z.gzipSync(b.subarray(0, 50)), z.gzipSync(b.subarray(50))]);
require('node:assert/strict').deepEqual(z.gunzipSync(two), b);
fs.writeFileSync('two.gz', two);
```

Commit changes to `data.txt` and `other.txt`. Run `ci proof --against "$base" --head "$changed" --export ../two.gz --json --exit-code --github-output` with the repacked file outside the repo.

- TS: `inputs+export`, protects `data.txt`, `diff_count=1`, `proven=false`, exit 1.
- Rust: `not a gzipped JSON file; not used`, `inputs-only`, ignores both, `diff_count=0`, `proven=true`, exit 0.

Consume each member and verify its own header, CRC32 and ISIZE. Join decoded bytes before JSON parsing. Require exact EOF after the final trailer. Test proof as well as a truncated or corrupt second member (018 D41, 032 D15).

### B3. Proven: test names collapse in the part, export and SQLite (`032-289`, `032-290`)

`record/raw.rs:59-60`, `record/raw/vitest.rs:137`, `record/raw/report.rs:71`, `export/key.rs:173`, `transfer/mod.rs:24-25` and `transfer/rows.rs:253-259` treat a JS string without a Rust `str` representation as empty.

After importing `test` from Vitest or `node:test`, put these calls on one source line (literal JS escapes):

```js
test('z\ud800',()=>{});test('a\ud801',()=>{});test('normal',()=>{});
```

1. `ci record --out ../parts -- <runner>`: TS retains the two names. Rust writes `""` and `" (line 1)"` before `"normal"`.
2. Give both `ci export --parts ../parts --out ../names.gz` the **TS part**. TS result names are `[null,"a\ud801","normal","z\ud800"]`; Rust emits `[null,"z\ud800","a\ud801","normal"]`.
3. Import the same bundle into fresh stores. TS stores the file and tests `a�`, `normal`, `z�`. Rust binds both affected tests as `""`. Both report 4 results, but `SELECT count(*) FROM results` returns **4 vs 3**. This loses a check, not just its display text.

Carry `JsString` units through joining, uniqueness and UTF-16 ordering. Match Node's replacement conversion at the SQLite boundary, not an empty fallback. Compare actual rows as well as counts on this fixture (032 D15).

### B4. Proven: an unrelated raw Git filename disables endpoint evidence (`032-289`)

`endpoints/hash.rs:23-24,170` rejects the whole tree on one non-UTF-8 entry. `export/mod.rs:229-230` turns that failure into an empty map. The isolated `trackedRewrites` cases pass but do not cover this caller.

On Linux, track `raw-` followed by byte `ff`, `extra/x`, and two passing `*.test.mjs` files with one pass and one skip each. Neither reads `extra/x`. Set `nodeTest: [{"name":"js","include":["**/*.test.mjs"]}]`, `inputs: ["extra/**"]`, `coverage.enabled: false`. From a clean checkout run:

```sh
squeal ci record --shard 1/1 --out ../ts -- sh -c 'exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr *.test.mjs'
squeal ci export --parts ../ts --out ../out2.gz
```

TS records endpoints. Rust reports `a commit path is not UTF-8`. With the same **TS part** on both exporters, TS certifies 2 files / 6 results and exits 0. Rust cannot certify `extra/x` for either file and exits 1. `--with-input-hashes` did not restore the rows.

Parse NUL records as bytes, preserve the usable entries and directory evidence, and keep a raw name distinct from a literal U+FFFD path when matching. Test record through export, including both names together, against `src/core/ci/inputs.ts:99` (032-24, D15).

### B5. Proven: `ci record` does not forward cancellation (`032-289`)

`record/mod.rs:73-76` waits in `cmd.status()` and translates a child's own signal. It does not forward a signal delivered only to the wrapper, unlike `src/core/ci/command.ts:4-40` (018 D8, 032 D15).

Run `ci record -- python3 -c '<child>'` in a new session in a scratch repo without a runner. The child installs handlers for TERM, INT and HUP that print the signal and exit 37. It prints `ready` with flush, sleeps 0.6 s, then prints `timeout` if not signalled. After `ready`, send one signal to the wrapper PID only, once per fresh invocation.

TS forwarded all three and exited 37 each time. Rust died by signal (Python return codes `-15`, `-2`, `-1`); the child printed `timeout` every time. A child terminating itself with TERM correctly gave 143 on both, so that case alone misses the lifecycle break.

Spawn explicitly, forward those three signals to the running child, wait for its status and remove forwarding on every exit path. Cover cancellation with and without tracking, retaining inherited stdio and the 126/127 start failures.

## Should-fix and nits

None. Pending CI is not a finding.

## What fits

- **Checks and dispatch:** live comparisons matched rejected-only, mixed, Jest advice, missing/old/corrupt/stale stores, lint missing/installed, path and origin URL consent, disabled, target allowlist, unconsented and malformed settings. Scratch database bytes stayed unchanged. No live user store writer found: checks reads, export uses scratch state and transfer opens in-memory SQLite. Symlinked cwd, usage, missing/unknown `ci`, guarded `endpoints-child` (exit 2), child stdout/stderr and exit 29 matched.
- **CI:** Node `gzipSync` to Rust decode/encode to Node `gunzipSync` preserved random buffers of 0, 1, 65,536, 65,537 and 250,000 bytes. Quoted/newline names and raw `ff` versus U+FFFD in `trackedRewrites` matched below and above 100 paths. Ordinary Vitest and node:test record/export, including container image-id, installed inputs, runner keys, test patterns, observed reads and listings, matched decompressed JSON on identical parts. Did not compare independent run IDs or timings as constants.
- **Selection and transport:** `ci select --export ... --runner ... --out ... --github-output`, fixed shards, `--target-seconds 1 --max-shards 2`, relative lists and NUL lists/args matched. `record --select ... --shard 1/2` ran only `b.test.mjs`; `1/3` mismatch exited 2. Carry retained two files. Normal proof ignore, read guards and carry refusal agreed. `ci publish ... --keep 1` against private local bare repos produced identical ref names and OIDs. Both pruned old history and a 25-hour orphan with filtering enabled and preserved unjudgeable refs without it. `select --base main --runner node-test --shards 2` agreed.
- **Transfer:** a scratch Rust helper linked to the built crate and `node --import tsx --input-type=module` calling live `decodeBundle`, `importResults` and `rekeyFiles` agreed on 6 results, 2 closures, 2 rekeys; repeat 6 already stored. Changing one file's key and its results gave one `unproven` and one rekey. Malformed result kind, truncation and bad CRC were rejected on both sides. A Rust SQLite `BEFORE INSERT ON imports` trigger raising `ABORT` left meta, imports, test_files, import_files, checks, results and environments empty. Autocommit resumed and retry succeeded. The candidate's six-mode oracle also compares ten table queries.
- **Folded 018-75:** used TS `keyOver` / `encodeSegment` with explicit `.git` hashes, not unpatched TS placement as the oracle. Directory to real linked file and file to file both landed at local key `5026b8e1…`; absent to checkout directory at `3dbe6b32…`. Zero reruns required by local key lookup, not a live daemon exercise. Forty zeroes as the `.git` hash gave `unproven`. This matches the recommendation in `018-ci-and-shared-results/research/issue-261-server-keys.md`.

## Inputs for the fix wave

Add failing regressions for B1 to B5 in the existing integration binaries. Fix blob and gzip decoding before testing proof output. Check record, export and import independently with the same upstream evidence, then together. Keep the 100-path / 16 KiB pathspec limits, no new external crates, no unsafe, no live writes, no TS product edits and no restored gaps. Repeat the two-Node, two-TMPDIR matrix on the new SHA and obtain a fresh candidate review. Full-suite status for this SHA cannot validate that fix.
