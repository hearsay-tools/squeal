# Wave 2c review: FAIL

Candidate: `eabcc3d3682044e3d45748487f793f9d6296099e`, branch `cand/032w2c`.
Range: `7661ffdf00..eabcc3d368`, ten commits, rows 032-15 and 032-16 plus the parity-workflow integration.
Verdict: **FAIL**, one proven blocker, two proven nonblocking notes on malformed permit records.
Review branch only; no candidate code changed.

## Verification

Checks below ran against the candidate's tracked content, clean before and after the checks, with Node 26.13.0 and pnpm 12.15.0 unless stated otherwise. `squeal` means `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. Build's transient writes advanced Squeal's revision but left tracked content identical.

| Command or evidence | Actual result |
| --- | --- |
| `git rev-parse HEAD`; `git status --short` | Requested candidate SHA above; clean |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 325 packages installed |
| `squeal hold -- pnpm run lint` | Exit 0; 5,248 files checked, three warnings and two informational diagnostics in unchanged files; no fixes |
| `squeal hold -- pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit` |
| `squeal hold -- pnpm run build`; `git status --short -- 'plugins/*/dist'`; `git status --short` | Exit 0; both status outputs empty |
| `squeal checks`; `squeal status --wait 60000 test/contracts/policy-facts/policy-facts.test.ts test/contracts/status-states/status-states.test.ts` | Initial wait while the daemon started had no verdict. Later wait at revision 10: both selected test files current, no known failures; whole-worktree count then 59 of 2,826 not current (3 running, 1 queued, 55 unknown) |
| `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH squeal hold -- timeout 600 pnpm exec vitest run test/contracts/policy-facts/policy-facts.test.ts test/contracts/status-states/status-states.test.ts --maxWorkers=2` | Two files, two tests passed, 2.78 s; expected experimental SQLite warning. Alternate-Node check, outside Squeal's current-Node evidence |
| Throwaway crate outside the repository: from `rust/`, `nice ~/.cargo/bin/cargo build --offline --manifest-path /tmp/squeal-032w2c-review/Cargo.toml -j 2` | Exit 0; calls the candidate's policy, states, presence and store crates through path dependencies. Development build, toolchain 1.100.1. This is a probe build, not a local workspace-test result |
| `timeout 60 node --import tsx /tmp/squeal-032w2c-review/fuzz.mjs`, repeated with Node 22.19.0 | Each: 10,010 glob lists, 9,560 accepted on both sides, 32 paths each, 305,920 Boolean comparisons, zero differences; invalid-glob acceptance also equal |
| `timeout 60 node --import tsx /tmp/squeal-032w2c-review/facts.mjs` | 514 complete `policyFacts` outputs, byte-equal to `facts_json` over the real Rust adapter: the 14 committed cases and 500 generated configurations, including integer-like project names, all runner kinds, overlapping groups, invalid entries, slow classification, manifests and numeric bounds |
| `timeout 30 node --import tsx /tmp/squeal-032w2c-review/slot.mjs`; `records.mjs`, each also on Node 22.19.0 | Concrete output differences reproduced below; each side reads the same files and locks. Five additional layout probes, including a parent that is a file and invalid UTF-8 in `.git` and `commondir`, gave zero differences |
| `gh run list --branch cand/032w2c`; `gh run view <id> --json headSha,status,conclusion,jobs`; selected job logs | Exact-head Rust [48892992557](https://github.com/hearsay-tools/squeal/actions/runs/48892992557) passed fmt, clippy and tests on Ubuntu x64, Ubuntu arm64 and macOS 26. Logs confirm host process/permit tests, unchanged presence golden, policy/states goldens and the N2 yield repair. Rust parity [48892992500](https://github.com/hearsay-tools/squeal/actions/runs/48892992500) passed: 59 CLI tests and all three host-probe tests. Private material [48892992539](https://github.com/hearsay-tools/squeal/actions/runs/48892992539) passed |
| `git diff --check`; source diff | Exit 0; the sole `src/` change is the accepted `slowSlotDirOf` export |

No local full suite was run or requested. Probe sources were removed before committing this review. Their failure recipes and actual outputs are below. A completion status pull, after only this review file made the tree dirty, reported the same two selected files current with no known failures and 40 of 2,826 worktree files unknown. That report-only dirty-tree observation is not substituted for the clean-candidate evidence above.

Unverified, not additional findings: full TypeScript CI [48892992520](https://github.com/hearsay-tools/squeal/actions/runs/48892992520) still had three Node 22 shards running at the last observation; its other three Node 22 shards and Node 24 and Node 26 jobs passed. No benchmark comparison was found in the row notes for the store-reader change (process step 6c); none was run here. The documented CPU-weight/quota caveat was not reproduced in a controlled cgroup. macOS evidence is exact-head CI, not a local experiment.

## Blocker

### B1 [proven]: a readable repository id does not imply TS can resolve the slow slot

`rust/crates/squeal-presence/src/host/slot.rs:105` reads an existing repository id and returns its slot directory whenever the read succeeds. `host/mod.rs:65` then reads and returns its permits. The row's outcome requires host probes matching TypeScript on Linux and macOS; the read-only rule is not an allowance to change their answers.

TS's `slowSlotDirOf` calls `slotFiles(...).dir`, which calls `repositoryId`. `src/core/daemon/scratch.ts:59` **always writes a draft**, including when the id already exists, then tries to link it and removes the draft. A readable id in a directory without write permission therefore makes TS throw. `slowSlotOf` catches that and returns `undefined` (no `slowSlot` section). Rust instead reports the held slot. This is beyond the worker's missing-id caveat: the id already exists and its permit is held.

Reproduction as the ordinary non-root user, on Node 22.19 and 26.13:

1. Set `XDG_CONFIG_HOME` to an empty scratch config directory and `XDG_RUNTIME_DIR` to a private scratch runtime directory. Default scope is `repository`.
2. Write `<commonDir>/squeal/repository-id` as `0123456789abcdef\n`. Give `<commonDir>/squeal` mode `0700`.
3. Resolve the slot directory once with real `slowSlotDirOf`, using a store whose `worktrees.get()` returns `{ commonDir }`. Make that directory private. In another process hold its `slow.lock`, using `hold` and `holderSql(123, "wt", 456)` from `test/contracts/host-probes/live.ts`.
4. Compare TS's `slowSlotDirOf` followed by `heldPermits` (catch to `null`, exactly the contract's `tsSlowSlot`) with `HostProbes::new(Some(commonDir)).slow_slot_permits(1.0)`. Strip only `unknown` and the permit filename to show each record below.
5. Change **only** `<commonDir>/squeal` to mode `0500`, leaving the id readable and the other process holding the permit. Compare again. Restore mode before cleanup.

Actual outputs, identical on both Node versions:

| Directory mode | TS | Rust |
| --- | --- | --- |
| `0700` | `[{"kind":"holder","pid":123,"worktreeId":"wt","since":456}]` | Same |
| `0500` | `null` (the real function throws `EACCES`; `slowSlotOf` omits the section) | `[{"kind":"holder","pid":123,"worktreeId":"wt","since":456}]` |

The existing live contract at `test/contracts/host-probes/host-probes.test.ts:237` tests a writable existing-id directory and a writable missing-id directory. It does not test this failure path.

**Fix, 032-16 owner:** account for `repositoryId`'s failure paths without introducing its writes. Add the existing-readable-id/nonwritable-directory state to the live comparison, requiring `None`/`null`, and retain the successful writable case. Cover a missing id below a nonwritable existing parent too. Keep D10's read-only boundary. If the intended behavior is instead to deliberately report more than TS does, obtain and record a spec amendment before calling the outputs equal. One worker can repair the slot reader, its host tests and contract.

## Should-fix notes

### N1 [proven, nonblocking]: the minimum SQLite integer panics instead of becoming unreadable

`rust/crates/squeal-presence/src/host/permits.rs:202` tests `n.abs() <= MAX_SAFE_INTEGER`. `i64::MIN.abs()` overflows. A development build of the new reader exits 101; it does not return the unreadable-record result TS returns.

Create a scratch database with this SQL and call real TS `readRecord(path)` and Rust `host::read_record(path)`:

```sql
CREATE TABLE holder (pid, worktree_id, since);
INSERT INTO holder VALUES (-9223372036854775808, 'wt', 2);
```

TS on both Node versions returns `"unreadable"` (equivalent permit record `{"kind":"unreadable"}`). Rust panics with `attempt to negate with overflow`. It also panics with a valid holder `(1, 'wt', 2)` and a `holding` row whose pid is that minimum integer; TS returns `{"pid":1,"worktreeId":"wt","since":2}` with no files. The existing positive out-of-safe-range test does not catch the asymmetric minimum.

No normal permit writer was found that supplies this pid or timestamp, so this malformed-row divergence is not blocking. Replace integer `abs` with an overflow-safe range check, reject the value before `safe_integer`, and add both boundary cases to the record tests. Do not rely on disabling overflow checks: wrapping `abs` would admit the negative integer through this guard.

### N2 [proven, nonblocking]: SQLite TEXT containing NUL differs on the supported Node floor

`rust/crates/squeal-presence/src/host/permits.rs:205` retains every byte of SQLite TEXT. Node 22.19's SQLite binding truncates this text at NUL; Node 26.13 preserves it. This probe of the same scratch file establishes the version difference:

```sql
CREATE TABLE holder (pid, worktree_id, since);
INSERT INTO holder VALUES (1, CAST(x'610062' AS TEXT), 2);
```

| Reader | Actual result, with Rust's wrapper removed |
| --- | --- |
| Node 22.19 `readRecord` | `{"pid":1,"worktreeId":"a","since":2}` |
| Node 26.13 `readRecord` | `{"pid":1,"worktreeId":"a\u0000b","since":2}` |
| Rust `read_record` | `{"pid":1,"worktreeId":"a\u0000b","since":2}` |

Normal worktree ids are hashes, so this requires a synthetic/malformed row and is nonblocking. Add a Node-floor record case and explicitly settle the version rule before claiming arbitrary SQLite TEXT parity. Do not truncate all Rust text: that would break Node 26 behavior. This resembles the already recorded version-dependent terminal-pattern decision, rather than a reason to narrow `JsString` globally.

## Nits

None requiring a separate repair.

## What fits

- The glob compiler's tree retains the same source construction; classes, range validation and matching use UTF-16 units. The differential probe covered negated/caret/empty classes, range and backslash atoms, braces with empty and nested alternatives, `**` both at whole-segment boundaries and inside segments, dots, astral pairs, lone surrogates, ordered `!` lists, and anchoring around LF, CR, CRLF and U+2028. No matcher divergence was found. This is sampled evidence, not a proof over all glob sizes.
- The adapter clones slow globs as `JsString` and carries policy numbers as `f64`. Its `word` conversion at `squeal-states/src/policy_facts.rs:27` is confined to loader-validated group names, settled `after` names and enumerated moment/start/trigger values. It cannot replace a lone surrogate from a valid settled value in those fields. Policy project and glob comparisons retain UTF-16. The pre-existing `TestFileRef` UTF-8 boundary still limits path-level surrogate cases; the matcher tests those directly.
- Full policy-facts comparisons include group ownership order, select kinds, after/stop requirements, slow-by-project and slow-by-glob, explicit groups taking marked files, runner lookup, Vitest detection and all exposed numeric facts. The states golden now rebuilds root files and independently cross-checks its recorded facts before evaluating sections. Wrong-typed root-file and ref inputs are rejected rather than filtered. Integer-like project names also compared successfully; `squeal_json::Object` already implements JS array-index ordering despite the README's stated avoidance.
- The carried Wave 2b N2 is fixed with values-only lane iteration, plus a test demonstrating the original TS result. CI passed that test on all three platforms.
- The token move retains `token` and optional string `executable`, matches the registration's numeric start and version, ignores malformed/other-start tokens, and leaves no presence-side token reader. Presence's golden is unchanged and passed. Layout's broadened missing-file handling and lossy git-file reads agree with TS in the focused probes; store, presence and CLI CI remain green.
- Host probes do not spawn product processes, open sockets or write the three stores. The permit test uses the same transient `BEGIN EXCLUSIVE`/`ROLLBACK` as TS; the immutable record reader takes no lock and avoids sidecars. It shares TS's lack of a transactional guarantee against concurrent permit-file changes. The libc calls are confined to `sys.rs`; pointers refer to owned, correctly sized output storage, and signal zero sends no signal. No unsafe-memory defect was found.
- The live contract compares both implementations against the same child processes and SQLite locks, also asserting the expected states. It fails on a bad Rust exit or malformed output. Skipping without a binary is intentional. The coordinator's workflow builds the example and sets the right variable/path on Linux, and its log confirms three executed tests. macOS runs the real Rust process/permit tests, not merely compilation; TS/Rust live parity on macOS remains unmeasured.
- Ownership fits the brief and the explicitly accepted exceptions. The added dependencies have justifications. No TypeScript behavior or committed bundle changed.

## Inputs for 032-08

Repair B1 before assembly; N1 and N2 fit the same host-reader owner's tests. A re-review can be bounded to these findings and the repair delta.

| Seam | Assembly requirement |
| --- | --- |
| Policy | Build `squeal_states::PolicyFacts::read(root)` once per root for a snapshot; keep fractional and large numbers and `JsString` slow globs unchanged. Handle its `Result` as TS's throwing path, not default facts |
| Host | Build `HostProbes` per worktree from that row's `commonDir`; `None` without a row. Its namespace is lazy. Supply the snapshot's load/clock separately, respecting the existing lazy read order |
| Slot | Preserve `None` (TS exception/unavailable) versus `Some([])` (known no held permit). Do not erase B1 by treating those as the same section |
| Shared readers | Use store's `worktree(...).token`, `layout::git_dir_of` and `layout::normalize`; presence no longer owns those copies. Keep short store transactions and rerun the probe on a busy retry as documented |
| Remaining evidence | Assembled `status --json` parity and the live-store smoke read are still 032-08's work. Keep old-store, shared-status and pinned-Node gaps explicit; these component contracts do not establish an assembled command pass |

The documented cgroup CPU-weight difference still needs controlled evidence or an explicit accepted rule; it was not promoted to a blocker from source inspection alone. Pending full TypeScript CI is unverified evidence, not a finding.
