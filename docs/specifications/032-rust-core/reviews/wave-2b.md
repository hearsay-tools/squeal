# Wave 2b review: FAIL

Candidate: `bccbea98e5408a4b859209a8310fcec4507bb100`, branch `cand/032w2b`.
Range: `65c9022a41..bccbea98e5`, 21 commits, rows 032-11 through 032-14.
Verdict: **FAIL**, three proven blockers (B1 to B3), one nonblocking note (N1).
Review only; no candidate product or contract file changed.

## Verification

All local checks below ran at the candidate on a clean tracked tree. Node 26.13.0 and pnpm 12.15.0 unless stated otherwise. `squeal` below means the session launcher at `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or evidence | Actual result |
|---|---|
| `git rev-parse HEAD`; `git status --short` | Requested full SHA above; no changes |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 325 packages reused |
| `squeal hold -- pnpm run lint` | Exit 0; 5,240 files checked; three warnings and two informational diagnostics in unchanged files; no fixes |
| `squeal hold -- pnpm run typecheck` | Exit 0, `tsrs --fast --noEmit` |
| `squeal hold -- pnpm run build`; `git status --short -- 'plugins/*/dist'`; `git status --short` | Exit 0; plugin bundle status and full status empty |
| `squeal hold -- timeout 600 pnpm exec vitest run test/contracts/policy/policy.test.ts test/contracts/presence/presence.test.ts test/contracts/status-states/status-states.test.ts test/contracts/status-sections/sections.test.ts --maxWorkers=2` | Four files, eight tests passed, 4.32 s |
| Same targeted command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Four files, eight tests passed, 4.59 s; expected experimental SQLite warning |
| `squeal checks`; `squeal status --wait 60000` with the four new crate entry paths and four test paths above | First wait timed out while discovery started. Second returned exit 3: Rust paths have no test closure; all four selected TS files have current results and no known failures |
| Final `squeal status --wait 60000 test/harness/codex/latency.test.ts` plus the four contract test paths | Five selected files current, no known failures, 0.9 s. Worktree: zero known failures, 513 of 2,824 test files unknown; nothing else running |
| `gh run list --branch cand/032w2b --limit 4 --json databaseId,headSha,name,status,conclusion`; `gh run view <id> --json headSha,status,conclusion,jobs` | Exact-head Rust [48879681732](https://github.com/hearsay-tools/squeal/actions/runs/48879681732) passed fmt, clippy and tests on Ubuntu x64, Ubuntu arm64 and macOS 26. Exact-head Rust parity [48879681525](https://github.com/hearsay-tools/squeal/actions/runs/48879681525) and Private material [48879681488](https://github.com/hearsay-tools/squeal/actions/runs/48879681488) passed. CI [48879681574](https://github.com/hearsay-tools/squeal/actions/runs/48879681574) still in progress at the last observation: Node 24, Node 26 and Node 22 shards 4/6 and 5/6 passed; Node 22 shards 1/6, 2/6, 3/6 and 6/6 pending |
| Targeted TS probes described under B1 to B3, using `pnpm exec tsx -e` or `node --import tsx` | Exit 0 with the outputs recorded below |
| `git diff --check`; diff of `src/`, workflow and `rust/Cargo.lock` | No whitespace errors; seven added exports and one signature reflow; both parity trigger lists include `tsconfig.json`; lockfile only adds the three workspace packages, with no external version change |

The targeted hand runs followed Squeal's initial discovery timeout. No local full suite was run or requested. Rust verification here is exact-head CI evidence, not a second local Cargo run. The blockers below are proven by real TS outputs and incompatible Rust types or explicit conversion paths; no failing Rust probe is claimed.

Squeal briefly reported the unchanged Codex hook latency test failing at the strict 80 ms bound, then reported `FAIL -> PASS` under the same tracked inputs on its own retry. The final path status above confirms recovery. The build's transient writes advanced Squeal to revision 10, but left the tracked tree byte-identical to the candidate. Full-suite CI remains unverified while pending; that is not a finding against the wave. No benchmark comparison was supplied. These crates are not yet wired into the runtime command, and this range changes no running daemon, scheduler, hook or store writer.

## Blockers

### B1 [proven]: states discard valid UTF-16 reason text

`rust/crates/squeal-states/src/unknown.rs:106` reads a recorded unknown-file reason through `Value::as_str()`. A JSON string containing a lone surrogate is a valid entry (`unknown.rs:247` checks the reason as a JavaScript string), but `as_str()` returns `None`. `standing_facts.rs:20` then substitutes `"no reason was kept"`. This changes `outstanding` and loses evidence the store actually kept. The shared rule requires `JsString` wherever text can hold lone surrogates, and row 032-13 requires equality with TS.

Concrete reproduction, run from the repo with `pnpm exec tsx -e '<code>'`:

```ts
import { unknownReasons } from "./src/core/status/unknown-files.ts";
import { unknownStanding } from "./src/core/status/standing-facts.ts";
const entry = {
  testFile: { project: "", path: "a.test.ts" }, key: "k",
  reason: "\ud800", ran: false, samples: [], revision: 1, at: 1, cause: "runner",
};
const store = { meta: { get: () => JSON.stringify([entry]) } };
const row = { worktreeId: "wt", testFile: entry.testFile, key: "k", revision: 1, pending: null };
const unknown = unknownReasons(store as never, "wt", [], undefined, 1)
  .ofCounted(row as never, 0, []);
console.log(JSON.stringify(unknownStanding(unknown, {
  lookupOnly: true, installCommand: null,
  load: () => ({ oneMinute: 0, cpus: 1 }), notCurrent: () => 1,
})));
```

Actual TS: `{"kind":"runner","reason":"\ud800"}`. The Rust conversion path necessarily produces `{"kind":"runner","reason":"no reason was kept"}`. JSON-encoded meta preserves the escape through SQLite; this is not a direct SQLite TEXT binding of the surrogate.

The same row also converts valid commit-report `failed` text lossily at `rust/crates/squeal-states/src/commit.rs:91`, replacing a lone surrogate with U+FFFD before constructing the line.

**Fix, 032-13 owner:** retain `JsString` through recorded reasons and commit-report free text, including concatenation and output. Convert only at a boundary where TS itself encodes UTF-8. Add golden cases for a runner reason, a no-result reason and failed-report text containing lone surrogates. Preserve the existing legacy not-run matching for well-formed text.

### B2 [proven]: sections cannot accept valid policy strings, and collapse descriptor differences

`rust/crates/squeal-sections/src/inputs.rs:97` defines `CodePolicy.not_read` as `Vec<String>`. `inputs.rs:68` similarly defines runtime rule project, tests and paths as `String` values. Row 032-11 accepts JavaScript strings in these fields. No value of these Rust input types can reproduce all valid policy inputs, so 032-08 cannot wire the rows faithfully.

A scratch probe using the committed `withStores` fixture and the real `readPolicy`, `loadPolicy`, `codeStatusOf` and `runtimePolicySignature` functions produced:

| Fixture | Actual TS result |
|---|---|
| Current code store; complexity and coverage enabled; `vitest.exclude: ["\ud800"]`; `coverage:<worktree>` meta is `{"v":1,"since":1,"files":{}}` | `code.coverage.notRead` is `["\ud800"]` |
| `runtimeFiles: [{project:"\ud800", tests:["\ud800"], paths:["tmp/\ud800"]}]` | `problems: []`; the settled rule preserves all three strings; the signature contains their JSON escapes |

`code.rs:265` serializes only the UTF-8 strings it was given. `runtime.rs:15` builds the signature from those UTF-8 inputs. Substitution changes the output/signature; omission loses the rule. The golden decoder at `rust/crates/squeal-sections/tests/sections.rs:131` silently drops such strings with `filter_map(Value::as_str)`; the runtime project decoder at line 154 would reject one.

A related internal conversion breaks import comparison: `rust/crates/squeal-sections/src/imports/descriptor.rs:51` applies `to_string_lossy()` to descriptor fields before comparing them. Project names `"\ud800"` and `"\ud801"` both become U+FFFD and compare equal. This probe of the real TS function:

```ts
import { descriptor } from "./test/contracts/status-sections/imports-fixture.ts";
import { blockingDifferences } from "./src/core/status/import-environment.ts";
console.log(JSON.stringify(blockingDifferences(descriptor("\ud800"), descriptor("\ud801"))));
```

prints `["project \"\\ud800\" in the export, \"\\ud801\" here"]`. Rust's two parsed descriptors have identical plain fields, so that difference disappears. Status can therefore hide an incompatibility.

**Fix, 032-14 owner:** preserve `JsString` in these policy inputs, descriptor comparisons and their output text; retain UTF-16 sorting for rule signatures. Make contract decoding preserve strings instead of silently filtering them. Add golden cases for all three reproductions. Audit the same module's other lossy descriptor/key conversions while making this repair.

### B3 [proven]: states narrow valid fractional policy values to integers

`rust/crates/squeal-states/src/input.rs:54` defines `Group.quiet_ms` as `i64`; line 76 defines slow `stop_wait_ms` as `Option<i64>` and line 94 returns an integer Stop wait bound. TS validates `checks[].quietMs` and `stop.slowWaitMs` as finite numbers at least zero, not integers. The policy port preserves that rule. The state-section interface cannot represent these valid inputs.

Concrete probe: use `Scratch` and `seed` from `test/contracts/status-states/fixture.ts` with:

```json
{"checks":[{"name":"fractional","runner":"vitest","at":"edit","quietMs":2.5}],"stop":{"slowWaitMs":4.5}}
```

Call `loadPolicy(repo.main)`, `policyFacts(repo.main, [])`, and `statesSections(store, {worktreeId:repo.mainId, root:repo.main, now:NOW, daemon:{state:"alive",pid:123,since:NOW-60000}, load:{oneMinute:0,cpus:1}, pidNamespace:null})`. Actual results:

- `loadPolicy` reports `problems: []`.
- Policy facts contain `groups[0].quietMs: 2.5` and `stopWaitBoundMs: 4.5`.
- The real header contains `groupTiers[0].quietMs: 2.5`.

Rust's `header.rs:555` inserts the integer field unchanged, so it cannot produce that header. Adding these facts to the golden would also make `tests/golden.rs:195` call `unwrap()` on `number(2.5) == None`, before any comparison.

**Fix, 032-13 owner:** use a representation that retains the policy's JS numbers for quiet and wait durations, through lane construction and output. Audit other policy-derived integer inputs against their actual validators, including accepted whole numbers outside `i64`. Add a fractional quiet-time case and a stop-required lane with fractional `slowWaitMs`; do not round the inputs in the assembly layer or generator.

## Should-fix notes

### N1 [proven coverage omission, nonblocking]: no golden exercises the commit-report line

`rust/crates/squeal-states/src/commit.rs:68` implements the newest commit report's header line, but none of the 24 outputs in `test/contracts/status-states/states.jsonl` has `header.commitLine`. Counting that property across the parsed lines gives zero. The 334-line report parser/formatter can drift without this contract failing; B1's lossy failed-report conversion is one example outside the current corpus.

Add failed-report, counted-report with lint tools, and not-determined-file cases through the real TS functions. This is a coverage note, not a claim that every uncovered branch is broken. It can share the 032-13 repair.

## Nits

None beyond the concrete items above.

## What fits

- The contracts invoke real TS policy, presence and section functions. Snapshot-inline composition is reproduced in the generators, while the actual section computations remain the oracle. Other rows' daemon, header, policy and load facts are recorded as plain inputs. The drift tests regenerate byte-identically on both supported Node versions tested here.
- The corpus has 351 policy cases, 132 presence cases plus its header, 24 states cases, and 128 other-section cases plus three headers (81 sections, 27 imports, 20 lint). The task's stated 147 other-section cases does not match the files at this head; no minimum count of 147 is prescribed by the row. Rust readers reject unknown case kinds and compare complete outputs, including absence and property order. The only `input.rustOutput` overrides are the two older code/lint store cases allowed by D8.
- Pinned fixture roots, identities, times, process outcomes and load values replace host-dependent data. States rows are sorted after pinning identities. No unpinned host temp path was found in the committed corpus. Synthetic paths from the existing store fixtures are fixed data.
- The policy extension preserves the old four-key typed API. The V8 diagnostic scanner retains UTF-16 positions and text; the invalid-JSON contract passes on Node 22.19 and 26.13. The documented parser nesting limit remains a prior limitation, not newly accepted parity.
- Presence preserves the inclusive heartbeat boundary, lazy fact reads and TS's lock-probe conditions. Its only write-capable probe is the permitted `BEGIN EXCLUSIVE`/`ROLLBACK` on the separate lock database. The narrow non-Linux Unix `unsafe` call passes a scalar pid and signal zero and treats EPERM as alive; macOS CI compiles and tests that branch.
- Store sections use the supplied main snapshot for joined reads, and the shared read-only opener for code/lint. No store migration, checkpoint, socket or product process spawn was found. Older stores become unavailable as D8 requires. ICU collation and bare-sort UTF-16 ordering are reused; the UTF-16 preservation exceptions are B1 and B2.
- The outstanding port's inspected claim, promotion, queue, yield and retry precedence matches TS. Slow-slot and running-slow retry wait branches match their source. No concrete reachable output difference was established for UTC versus local time in internal group IDs. The reported unreachable `retried: true`/slow-group cases do not establish another blocker.
- Source changes are the seven permitted exports and a formatter reflow only. Build leaves committed bundles unchanged. File ownership fits the brief, and the lockfile merge adds no external version. New external direct uses are justified beside `rusqlite`, `fancy-regex` and target-scoped `libc`; existing workspace crates are reused.

## Inputs for 032-08 and the daemon wave

Repair B1 and B3 together under the states owner's files, and B2 under the sections owner's files. A re-review can be bounded to these findings and the repair delta. N1 fits the states repair. Do not paper over these interfaces by rounding numbers or replacing/dropping strings while assembling.

| Seam | Required integration |
|---|---|
| Policy and presence | Read the settled policy, wire the binary/live daemon versions to ignored-config, and pass the real presence daemon view. Fold presence's documented start-token, git-dir and normalization copies into the shared store reader rather than adding a third copy |
| Main snapshot | Call the section builders on one short main-store read transaction, through the existing bounded busy-retry wrapper. Keep nested code/lint opens read-only; preserve older-store unavailability and introduce the D8 CLI gaps explicitly |
| Policy facts | `squeal-states::PolicyView` is not a ready-made adapter for `LoadedPolicy`. Port the actual group resolution, glob matching, slow classification, runner-kind selection and Vitest detection behind `facts.ts`. Cache facts per root for the snapshot. Its README explicitly leaves this implementation to 032-08; filling the trait with defaults does not establish parity |
| Host facts/probes | Supply one lazily read host load, pid namespace, harness liveness, permit-holder probes, slow-slot directory/scope, and the read's clock. The golden's injected answers are not implementations of those probes |
| JSON assembly | Preserve `snapshot()` insertion order, unavailable forms and exit codes. Wire `imports_of`'s returned import list to shared-status logic. Keep the pinned-Node subprocess path as the explicit D10 gap; remove `cli/status-json` only when real binary parity passes |
| Reader reuse | Sections currently keep a private copy of the code summary reader. Consolidate it when changing that boundary so summary tolerance is not maintained independently in `squeal-code` and `squeal-sections` |
| Remaining evidence | Add exact-command status parity, a live-store smoke read and real platform probes, especially macOS liveness. Keep CI as full-suite evidence; do not infer assembled-command parity from these per-section contracts |
| Later daemon/wire work | Carry the existing explicit VT-pattern decision and runner-error UTF-16 requirement forward. This wave's stored-JSON losses show why preserving text only in the JSON parser is insufficient |

Pending CI and the documented future assembly work are recorded as limits, not extra blockers. The three blockers are existing, concrete breaks of these rows' equality goals.
