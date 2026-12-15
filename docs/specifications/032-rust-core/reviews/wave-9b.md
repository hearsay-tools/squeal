# Spec 032 Wave 9b review: FAIL

**4 proven blockers, 0 should-fix, 0 nits.** Do not land. The coverage step drops a policy notification. Two independent ESLint bridge failures lose valid findings and can disable lint. A CRAP boundary changes a supported runtime's verdict and needs an explicit version decision. No blocker found in 032-285.

## Verification

Clean worker branch `cez/85b5b04c` before this file. `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w9b origin/main`:

```text
d459962304fd3589d7828958a8ea060bae13ce41
d459962304fd3589d7828958a8ea060bae13ce41
d914871e48ee6f1c204b68f47e29c164fb367aa2
```

`git ls-remote origin refs/heads/cand/032w9b` confirmed the same candidate. `git diff --stat origin/main..HEAD`: 97 files changed, 15303 insertions, 1 deletion. `git diff --check origin/main..HEAD` and `git diff origin/main..HEAD -- src plugins` produced no output.

| Command | Observed result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0, pnpm 12.15.0 |
| `pnpm run lint` | Exit 0, 5484 files, 3 warnings, 2 infos, no fixes |
| `pnpm run typecheck` | Exit 0, no diagnostics |
| `pnpm run build; git status --short` | Build exit 0, clean tree |
| `pnpm run check:board` | 161 files, 333 open and Triage rows, ok |
| `pnpm run check:private` | 15303 added lines, ok. Local denylist unset, skipped |
| `cargo fmt --check` | Exit 0, no diff |
| `cargo clippy --locked -j 2 -p squeal-hosts -p squeal-code-pass -p squeal-lint --all-targets -- -D warnings` | Finished in 17.41s, exit 0 |
| `TMPDIR="$link" cargo test --locked -j 2 -p squeal-hosts -p squeal-code-pass -p squeal-lint --tests -- --nocapture` | Node 26.13.0 and 22.19.0 separately: 27 code, 93 hosts, 2 lint unit, 38 lint integration. **160 passed, 0 failed, 0 ignored per run** |

Cargo ran in `rust/` with `~/.cargo/bin` on `PATH`. Focused checks used `CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=2`. For each run, prepend the matching Node bin directory to `PATH`; `link` is a symlink to a real temporary directory. No dependency-skip diagnostic in either run.

`squeal checks` and `squeal status --wait 60000 $(git diff --name-only origin/main..HEAD)` selected only `test/policy/board-layout.test.ts`. Its path wait returned one current result, no known failures at revision 7. No Rust closure. Worktree: 0 known failures, 1 unknown of 2892. The review file itself selected no test. No local full suite. Process 6c: no paired base release, cells, owner or benchmark result recorded for this candidate in the rows. Unverified, not a timing finding. The new scratch libraries are not wired into the shipping daemon.

### Exact-head GitHub Actions

`gh run list -b cand/032w9b --commit d459962304fd3589d7828958a8ea060bae13ce41 --json workflowName,status,conclusion,databaseId`, `gh run view 49441063178 --log-failed` and `gh run view <id> --json jobs`:

- Rust `49441063178`: **failure** on `macos-26`, Ubuntu x64 and ARM passed. `squeal-exec --test collect`, 11 passed, 1 failed. `output_after_sigterm_is_not_read_and_its_write_fails` at `squeal-exec/tests/collect.rs:257` got `Some("good")`, expected `None` for `Policy::exec_file`. The crate is unchanged and does not depend on the new bridge or either new crate. No evidence attributing this to 9b. The cause of the macOS failure is unverified. Keep the red job separate from B3.
- Rust parity `49441063187`: in progress at inspection. CLI parity and host probes passed; clone daemon pairings still running. Final result unverified.
- Private material `49441063215`: success. No TypeScript CI run for this Rust and docs diff under `.github/workflows/ci.yml`.

### Independent probe method

From the repository root, `node --import tsx` loaded the live `src/core` modules. Scratch `rustc --edition 2024` drivers linked the tested rlibs and called their public APIs on the same inputs. Temporary databases, Git repositories, configs and plugins only. Rust paths below are relative to `rust/crates/`.

## Blockers

### B1 (proven, 032-284): turning off both checks drops the delivery record

`squeal-code-pass/src/crap/step.rs:89-93` returns before applying the previous check set. `crap/seed.rs:9-21` removes the summary and writes no `coverageChange:w`. `src/core/delivery/code-deliver.ts:301-316` needs that record to tell a registered consumer which checks went away. This breaks stored state and delivery under D15. The live expectation is explicit in `test/code/crap/checks.test.ts:102-119`.

Reproduce in `tests/code_pass/crap.rs` using the setup of `coverage_step_tracks_crossings_gaps_and_removed` through `put(1)` and its first successful `step.run(&db)`. Before any further coverage writes:

```rust
step.crap = false;
step.uncovered = false;
step.revision = 2;
step.at = 2;
step.run(&db).unwrap();
println!("{:?} {:?}", db.meta("coverage:w"), db.meta("coverageChange:w"));
```

I used `x.ts` with `function f(){ return '🦊' || 2 }`, threshold 3, one ready loader `z.ts` and a matching v4 record. On a copy of the pre-switch `meta`, `files`, `checks` and `states`, call `runCoverageStep` with `worktreeId: "w"`, `revision: 2`, `now: () => 2`, `checks: {measures: [], exclude: [], excluded: () => false, children: false}`. The idle branch needs no loader reads. Actual values in key order:

```text
TS   {"v":1,"since":1,"provider":4,"files":{},"threshold":3,"checks":[]}
TS   {"revision":2,"at":2,"off":["crap","uncovered"],"excluded":0}
Rust Ok(None) Ok(None)
```

**Repair:** port the all-off case of `src/core/code/crap/checks.ts` `applyChecks` / `removeChecks`. Remove states and evidence, preserve the emptied summary and record only the previously enabled measures in the same transaction. Test one-to-none, both-to-none, repeated idle steps without another notice, and quiet re-enable.

### B2 (proven, 032-286/287): a legal JS diagnostic disables ESLint

`squeal-lint/src/provider/eslint/protocol.rs:93` requires a scalar UTF-8 `str` for `message`. JS strings can end in an unpaired UTF-16 code unit, for example after truncation. `core/mod.rs:10-16` and `store/codec.rs:36` also require a Rust `String` or `str`. This is a D9/D15 protocol and finding loss, not an encoding preference.

**Shared reproduction for B2 and B3:** use `fixture("eslint")` and `options(root)` from `squeal-lint/tests/lint/eslint.rs` with installed ESLint 10.13.0, Node 26.13.0 and the unmodified `plugins/claude-code/dist/cli/lint-worker.mjs`. Write this `eslint.config.mjs` into the scratch root:

```js
import { readFileSync, writeSync } from 'node:fs';
const rule = { create(ctx) { return { DebuggerStatement(node) {
  const action = readFileSync('action', 'utf8');
  if (action === 'noise') {
    let n = 0;
    const id = setInterval(() => {
      try { writeSync(1, 'hello!\n'); } catch { /* pipe busy */ }
      if (++n === 50) clearInterval(id);
    }, 1);
  }
  ctx.report({node, message: action === 'cut' ? '🦊'.slice(0, 1) : 'a'.repeat(2 * 1024 * 1024)});
} }; } };
export default [{plugins: {local: {rules: {one: rule}}}, rules: {'local/one': 'error'}}];
```

Open `EslintProvider::new(options(root))` once with `ObjectFormat::Sha1`. Before each call write the action without a newline to `root/action`. Call `lint` with one `LintFile { path: "x.js".into(), text: "debugger;".into(), blob: None }`. Compare with `eslintProvider({root, script})` from `src/core/lint/provider/eslint-provider.ts`, `await p.open()` and `await p.lint([{path:'x.js', text:'debugger;'}])`.

For `cut` three times, TS returns a finding with `"rule":"local/one","message":"\ud83e","severity":"error","line":1,"column":1,"lineHash":"9193ae73cb3dd283"`. Rust returns `Unknown("invalid ESLint worker answer")` twice, then `LintOff("the ESLint worker failed 3 times; invalid ESLint worker answer")`. No plugin exception or timeout occurred.

**Repair:** preserve JS code units through message decoding, finding identity, JSON and store readback with `squeal_json::JsString`. Match Node's conversion specifically at hashing and display boundaries. Test the real plugin and a TS-written escaped message through `lint.sqlite`; replacing the surrogate globally loses the original JSON.

### B3 (proven, 032-287): concurrent plugin output splits a valid protocol frame

`squeal-lint/src/provider/eslint/thread.rs:14-30,68-108` drains worker streams, but direct fd 1 writes share the bridge's `process.stdout` pipe. A marker filters unrelated lines. It cannot stop another writer inserting a newline in the middle of a large JSON answer. This violates the row's explicit framing isolation requirement.

Start a fresh provider with the fixture above, `guard_ms = 5000`, `start_ms = 1500`. Run `silent`, `noise`, `noise`, `noise`. Repeat with three fresh roots. TS returned all 2097152 message characters. All three silent controls worked in Rust. **8 of 9 noisy calls lost the finding**, with two providers switching off on the third strike. One run:

```text
Unknown: invalid JSON at byte 483309: an unterminated string
Unknown: invalid JSON at byte 1073133: an unterminated string
LintOff: the ESLint worker failed 3 times; invalid JSON at byte 524269: an unterminated string
```

The offset varies with scheduling. No marker knowledge is needed. The candidate's test emits noise before a small answer, not during the write.

**Repair:** give protocol replies a channel separate from plugin fd 1 and 2, for example a private duplex socket for the bridge. Retain the process-group owner, deadlines and cleanup. A length field on the same contested pipe alone cannot restore corrupted bytes. Add a concurrent-noise regression that verifies the entire decoded payload and no strikes.

### B4 (proven, 032-284): CRAP threshold verdict differs on Node 22.19

`squeal-code-pass/src/crap/mod.rs:19` uses `missed.powf(3.)`; `crap/judge.rs:33-39` compares the result directly with the threshold. On this Linux host it matches Node 26.13, not the supported floor. This is a real check outcome and stored value, so D15 requires a version decision. It is not a request to change Node 26 to match Node 22 silently.

Reproduce with `crapScore(36, 1 / 6)` from `src/core/code/crap/score.ts` and `score(36., 1. / 6.)` at threshold `786`. I also checked the judgement, not just the arithmetic:

```js
const text = 'function f(a){\n' + ' if(a) return;'.repeat(35) + '\n a++;'.repeat(5) + '\n}';
const count = await countFile(text, 'typescript');
const {states} = judgeFiles({worktreeId:'w', revision:1, at:1, threshold:786,
  prior:new Map(), edits:new Map()}, [{file:{path:'x.ts',blob:count.blob}, count,
  coverage:[{coverage:1/6, lines:6, covered:1, runBy:['z.ts']}], loaders:1}]);
console.log(states[0].outcome, states[0].value);
```

Use `src/core/code/{count/index,crap/judge}.ts`. In Rust count the same bytes via `Pass` at revision 1. Put a v4 record for that blob with `lines: vec![126]`, `covered: vec![2]`, `functions: vec![[1,0,8,0,1]]`. Run `Step::new("w",1,1,786.)` with one ready loader. All three counted CC 36.

| Reader | CRAP outcome | Value |
| --- | --- | --- |
| TS Node 22.19.0 | PASS | `786` |
| TS Node 26.13.0 | FAIL | `786.0000000000001` |
| Rust scratch `states` | FAIL | `786.0000000000001` |

**Repair:** settle which runtime governs newly judged CRAP scores and how prior floor results cross over. Pin the chosen arithmetic and this verdict in a cross-runtime contract, including target platforms. A single fixed result cannot equal both oracles. Do not mask the difference with an epsilon or loosen the comparator.

## Should-fix and nits

None beyond the blockers.

## What fits

- **Boundaries:** no added `unsafe`. One integration binary each (`tests/code_pass.rs`, `tests/lint.rs`); largest new Rust source 299 lines. `cargo tree --locked -p squeal-cli` contains neither new crate nor `tree-sitter-typescript`. No live user store writes found. Both writers take explicit scratch directories and use SQLite `NOFOLLOW`. Code reserves a new file. Lint permits reopening, so the caller still owns directory isolation.
- **Counter:** `parse_utf16_le`, TSX 0.23.2, Python 0.25.0, version 6. Compared `count_file(...).json()` with `JSON.stringify(await countFile(...))` on each Node: **106 cases, 0 differences**, including coordinates, `bodyHash`, errors and decisions. Cases combined BMP and astral imports, malformed tagged escapes, nested type re-exports, all seven words after `<`, JSX, raw NUL, broken functions, Python captures, literals, guards, `except*`, `assert ... and`, loop and try `else`. CRAP grid `CC=1..35`, `1 <= k < n <= 100`: 173250 scores, 0 differences on Node 26, 6363 numeric differences on Node 22. B4 extends the grid to a verdict change.
- **Persistence:** loaded the two `test/contracts/store/schema.sql` sections into separate in-memory Node databases. Ordered `sqlite_schema(type,name,tbl_name,sql)` matched exactly: code 24 rows, lint 10, both `user_version=1`. `squeal_code::CodeReads` read the count and three states. `squeal_store::read` dumped lint rows. Count functions and lint findings matched compact TS JSON bytes on ordinary Unicode data. TS `decodeRecord` read Rust whole and shared records. Rust `CoverageRecord::decode` read TS `encodeRecord` and `shareRecord` with a changed 66000-byte bitset. Joined sync-flushed parts succeeded; both rejected an unfinished whole `Z_SYNC_FLUSH` stream and a final stream minus its last byte.
- **Keeper:** all five contract vectors asserted. Of 45 independent live TS comparisons, 40 equal and five instances of the required raw-byte distinction. Covered 1/100/101 directories and 16384/16385 UTF-8 bytes including separators, tracked deletion, untracked addition, unrelated and ignored files, mode `160000`, nested repo, tracked directory symlink and symlinked root. `changed_during` matched 24 scratch cases including `4913`, Vim, Emacs, Unicode, newline and delete-after-create.
- **D15 listing distinction:** with `a/bad-\uFFFD.txt` in `before` and raw `a/bad-<ff>.txt` on disk, TS returned `[]`, Rust `["a/"]` at every bound. `listings/moves.rs:68-81` compares bytes before projecting ancestors. Keep this: the explicit 032-285 contract forbids conflation. The keeper rejects changed membership instead of treating a lossy display collision as proof of stability. This is conservative invalidation, not a claim that the invalid byte spells U+FFFD.
- **Providers and delivery:** simple stdout, stderr, wrong marker and partial lines before a small answer were harmless. Three 350 ms lint timeouts still allowed a successful call; three subsequent exits with code 7 switched off only on the third. The ten-minute boundary unit tests passed. A mock `moved:true` changed PID. A 550 ms build succeeded under a 1500 ms start budget; a stuck build timed out at 1.5 s. No recorded bridge or spawned child PID remained in `/proc` 100 ms after drop. `lintLines` and `cpuWaitWords` matched bytes on a stale null-rule oxlint finding with emoji and multiline text, config summary, overflow, failure, off and fractional CPU values.
- **Oxlint 1.90.0:** both providers reported `a config above the root applies: ../.oxlintrc.json`. Root config plus instance refresh gave identical inputs and `eslint(no-debugger)` finding. Two input calls cost one `--debug files`; Rust persisted `oxlint.cache:<root>` and reused it on a fresh pass. A wrapper replaced `x.js` at `--format json`; both returned `it changed while oxlint ran`. A delegating `LintProvider` acquired `try_lock`, saw autocommit and ran `BEGIN IMMEDIATE; ROLLBACK` on a second connection at store sharing, open, refresh, inputs, lint and close. First and config runs each linted one file with no transitions. Removing the tool retired its states.

## Inputs for the next wave

1. Keep both stores scratch-only. Feed `Pass::update` the full snapshot, then edits and deletions at their own revisions. Mark committed paths after updates. Run `Pass::run` before `Step::run`; supply non-following reads, loader conditions and matching result keys outside store locks. Counts group 200 blobs; default staging is 32 files. Preserve pending versus unknown. Do not assume a daemon's 50 ms TS coverage scheduling budget is enforced by this synchronous API.
2. Snapshot `files_below` before the run. Check `changed_during` and `listing_moves` outside transactions before keeping evidence. Above 100 paths or 16384 bytes including separators, omit pathspecs and filter whole-tree Git output by bytes. A Git error is not proof of stability.
3. Keep one `LintPass` per worktree/tool with a shared scratch store, actual Node major and every change since successful keying. Call `run_until` with a nudge predicate, honor `wake_at`, and pass removed tools their final policy for retirement. Parts are 16 files. Keep the one retry per key, 5 s default guard, 60 s ESLint build budget and three non-timeout failures within 600 s. Recheck B1-B4 and exact-head CI before integration.
