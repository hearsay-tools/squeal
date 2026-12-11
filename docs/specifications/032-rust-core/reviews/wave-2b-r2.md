# Wave 2b round 2 review: PASS

Candidate: `311eaa961da4b4e5a75bc9e22ae112ab30f78c01`, branch `cand/032w2b`.
Repair range: `01fd216584..311eaa961d`, four commits. Prior findings: `wave-2b.md`.
Verdict: **PASS**, zero remaining blockers. B1, B2, B3 and N1 are fixed.
One new nonblocking note, N2, concerns a synthetic stored-row edge case in the repair.
This review covers only those findings and the repair delta. No candidate code changed.

## Verification

Local checks ran at the candidate with a clean tracked tree, Node 26.13.0 and pnpm 12.15.0 unless stated otherwise. `squeal` means `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or evidence | Actual result |
|---|---|
| `git rev-parse HEAD`; `git status --short` | Requested SHA above; clean |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date |
| `squeal hold -- pnpm run lint` | Exit 0; 5,242 files checked; three warnings and two informational diagnostics in unchanged files; no fixes |
| `squeal hold -- pnpm run typecheck` | Exit 0, `tsrs --fast --noEmit` |
| `squeal hold -- pnpm run build`; `git status --short -- 'plugins/*/dist'`; `git status --short` | Exit 0; bundle and full status empty |
| `squeal checks`; `squeal status --wait 60000 test/contracts/status-states/status-states.test.ts test/contracts/status-sections/sections.test.ts` | Both selected files current, no known failures at revisions 13 and 23; final worktree count: zero known failures, two of 2,824 files unknown, nothing running |
| `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH squeal hold -- timeout 600 pnpm exec vitest run test/contracts/status-states/status-states.test.ts test/contracts/status-sections/sections.test.ts --maxWorkers=2` | Two files, four tests passed, 3.28 s; expected experimental SQLite warning |
| Independent `node --import tsx` probes of the actual TS functions | Original B1 runner reason preserved; legacy captures preserve both lone surrogates around an astral character; original B2 policy/runtime/descriptor results reproduced; B3 fractional inputs accepted and exact numeric output below reproduced; five golden commit lines counted |
| `gh run list --branch cand/032w2b --limit 4 --json databaseId,headSha,name,status,conclusion`; `gh run view <id> --json headSha,status,conclusion,jobs`; Rust job log | Exact-head Rust [48883973352](https://github.com/hearsay-tools/squeal/actions/runs/48883973352) passed fmt, clippy and tests on Ubuntu x64, Ubuntu arm64 and macOS 26. The log confirms the revised golden tests and lone-surrogate legacy-capture test pass. Rust parity [48883973339](https://github.com/hearsay-tools/squeal/actions/runs/48883973339) and Private material [48883973376](https://github.com/hearsay-tools/squeal/actions/runs/48883973376) passed. CI [48883973367](https://github.com/hearsay-tools/squeal/actions/runs/48883973367) remains in progress at the last observation: Node 24 and Node 26 passed; six Node 22 shards pending |
| `git diff --check`; `git diff --quiet 01fd216584..HEAD -- src` | Both exit 0; no whitespace errors or source changes |

Rust execution evidence is exact-head CI, not a local Cargo run. Node 26 drift evidence comes from Squeal; the Node 22 hand run checks the floor's numeric and string behavior. No local full suite was run or requested. Build made transient writes that advanced Squeal's revision, but left tracked content identical to the candidate. Pending CI is unverified, not a blocker.

## Prior findings

### B1: fixed, verified

`rust/crates/squeal-states/src/unknown.rs:113` now retains the recorded reason as `JsString`; `standing_facts.rs:20` and its no-result concatenation preserve it through output. `commit.rs:183` retains failed-report text, and `commit.rs:209` cuts the short commit by UTF-16 code units. Group IDs now distinguish reasons that differ only by a lone surrogate.

The independent original probe again returns `{"kind":"runner","reason":"\ud800"}`. The new `text-lone-surrogate-reasons` golden goes through the real unknown-file writer and section functions, covering a runner reason, a no-result reason, separate surrogate/replacement-character groups and legacy captures. The legacy matcher uses a replacement-character copy only to locate captures, then slices the original UTF-16 string. A separate TS probe returns remote `b\ud800x` and reason `cut 😀 \udc00`; the repaired Rust golden and unit test pass in CI. The failed-report golden also preserves its two lone surrogates.

### B2: fixed, verified

`rust/crates/squeal-sections/src/inputs.rs:68` and `inputs.rs:99` now accept `JsString` for runtime rules and `notRead`. `runtime.rs:16` sorts and deduplicates UTF-16 values before serializing; the contract decoder preserves each string and rejects nonstrings instead of filtering them away. `imports/descriptor.rs:18` retains descriptor text and keys as `JsString`, including comparison and diagnostic output.

The independent original probes reproduce `coverage.notRead: ["\ud800"]`, valid runtime rules retaining all three policy strings, and `["project \"\\ud800\" in the export, \"\\ud801\" here"]` from real `blockingDifferences`. New goldens cover these results, equal surrogate descriptors, descriptor fields/config/files/environment names, header text, lint holds, unknown-file key equality, coverage causes and legacy daemon notes. They call the actual TS functions; no new `rustOutput` override was added.

`imports/mod.rs:28` exposes `blocking_differences_of`, a thin wrapper over the same parser/comparator the status path uses. Its separate golden kind is justified: descriptor JSON retains escaped surrogates, while project lookup names read from SQLite TEXT are already UTF-8. Testing the comparator directly exercises the original failing comparison without forcing a different project lookup. The Rust golden recognizes the new kind and compares its complete output.

### B3: fixed, verified

`rust/crates/squeal-states/src/input.rs:55` through `input.rs:106` now carry all six affected policy numbers as `f64`: quiet time, slow Stop wait, maximum holds, Stop wait bound, slow parallelism and runner timeout. `claims.rs:23` preserves JavaScript's addition order; permit probes also take the number without an `i64` cast.

The independent original configuration has no problems and yields `quietMs: 2.5` and `stopWaitBoundMs: 4.5`. Calling the real TS `runnerPartBoundMs(1e20)` serializes as `100000000000000070000`. The two added numeric goldens record real policy facts and section output without rounding, including fractional group/slow quiet times, a Stop-required group, fractional wait, and maximum holds and timeout above `i64`. Exact-head Rust CI reproduces them.

### N1: fixed, verified

`test/contracts/status-states/text-cases.ts:88` adds five commit-report cases through `writeCommitReports` and the real header functions. Counting `output.header.commitLine` now gives five, formerly zero: failed, failed with lone surrogates, counted with lint tools, lint not run, and not-determined files. The Rust test compares each full section output.

## New note

### N2 [proven synthetic divergence, nonblocking]: filter keys only at lookup boundaries

`rust/crates/squeal-states/src/js.rs:38` now drops every object entry whose key holds a lone surrogate. That is correct for lookups by well-formed names, but `yield_row.rs:74` also uses this helper to collect `lanes` **values**, ignoring their keys. TS deliberately uses those values to decide whether a lane has already completed a tier. Before the repair, the key became U+FFFD but its value survived; now the value disappears.

Concrete probe using real `readYieldRow` and `withYieldFacts`:

```ts
import { readYieldRow } from "./src/core/scheduler/yield-row.ts";
import { withYieldFacts } from "./src/core/status/standing-yields.ts";
const row = readYieldRow(JSON.stringify({
  at: 200, tiers: {}, lanes: { "\ud800": { project: "", path: "a.test.ts" } },
}), 100);
const run = { id: "r", startedAt: 150, testFiles: [
  { project: "", path: "a.test.ts" }, { project: "", path: "b.test.ts" },
] };
withYieldFacts({ kind: "running" }, "vitest", run, {
  row, startedAt: 100, laneOf: () => "vitest",
});
```

Actual TS output is `{"kind":"running"}`. Rust drops the only lane value, so `yield_row.rs:252` treats the run as the first tier and line 208 adds `yieldsSince: 100`. Passing an empty `lanes` map to the real TS function confirms that latter result. This conclusion follows the Rust conversion path; no failing Rust probe is claimed.

Keep this nonblocking: the current daemon's lane-name construction does not establish a producer of such a key, so normal writer-generated status regression is not proven. The divergence is in a synthetically supplied row the TS reader accepts. Preserve entries for value iteration, or give this caller a values-only reader; keep ill-formed-key filtering at actual lookups. Add this case when extending the yield contract.

## What fits and inputs for assembly

The repair stays inside the two owners' crates and contracts. It adds no dependency, store write, migration, socket, spawn or `src/` change. String conversion at filesystem probe boundaries remains intentional UTF-8 conversion. The original review's settled findings are not reopened.

032-08 must use the repaired `JsString` policy inputs and floating-point numeric interfaces, including permit counts, without substitution or narrowing. Its policy adapter, real host probes, shared-reader consolidation and assembled CLI parity remain the work recorded in `wave-2b.md` and the contract READMEs. N2 can be handled with the states owner when extending yield coverage. Full-suite CI is still pending evidence, not an additional finding.
