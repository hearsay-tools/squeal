# S3: stable's promises beside beta.255

Use S3 as bounded evidence; full feature parity remains unproven. No new
release-blocking fault was established. The paired normal-use probe preserved
failure, automatic recovery and once-only delivery. Source counterparts exist
for the 31 representative promises below. A counterpart is evidence of intent
and coverage, not proof that every stable case has an equivalent native case.

## Versions and method

Every finding below compares stable `squeal--v0.1.812`, commit
`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`, with published
`squeal--v0.2.0-beta.255`, commit
`cd67d09146002c60db4092edb2645aa9b73f8d60`. The remote job built the pinned
stable source and checked the published Linux x64 archive against SHA-256
`dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce`.

Tags: **E** = verified by experiment; **S** = read in source code;
**U** = not determined. Neither an unrun test nor a matching spelling is a pass.
The coordinator clarified that the original 396 files were the remainder of an
earlier 470-file selection. This study instead machine-listed stable test titles
outside `evals`, `fixtures`, `docs`, `kit` and `helpers`, then examined selected
user outcomes in depth. It found 2,810 test files and 15,318 literal titles.
Parameterized title templates are retained without expanding their cases.

The [probe README](probes/stable-02/README.md) explains extraction limits.
[Published evidence](/p/squeal/tasks/a6605c27-4c18-41f4-aa4f-1a93b87ccf01/files?artifact=08630634-6f52-4179-9703-df09fde75b3e)
contains the full machine inventory and raw observations from all three runs.
Its SHA-256 is `6e848ddfe3a4a1cf1de57b359b9d5a50ed4a10640d7434c77b30e5fb009242cf`.

## Questions answered

| Question | Finding at the pinned versions |
| --- | --- |
| Which stable promises have native counterparts? | **S:** 31 representative families mapped to native implementation and test paths. No new absence proved. Most individual test bodies were not compared. |
| Does normal delivery still work? | **E:** actual node:test failure, edit-driven recovery, another failure, one delivery per transition and empty repeated boundaries on both sides. |
| Are config options retained? | **S:** all 69 outer project policy SHAPE leaves match; nodeTest/pytest/Jest entry names and five personal-config leaves match. **U:** complete nested/provider schemas, defaults, validation and effects. |
| Are environment controls retained? | **S:** 73 recognizable stable environment-read names indexed with locations. Missing native spellings need execution-path tracing; some belong to retained JavaScript workers. **U:** complete dynamic/helper reads and all effects. |
| Are commands, flags and exit codes retained? | **E:** both help outputs advertise 27 command names; all 97 stable long flags remain advertised. All 64 paired observations have matching exit codes. **U:** every accepted parser form and every error path. |
| Are JSON fields retained? | **E:** no unexplained stable-only field in sampled successful JSON payloads. **S:** 676 TypeScript declarations, 3,392 property records indexed as candidates. **U:** complete public schema, optional variants and value semantics. |

## Promise crosswalk

All rows are **S** at the pinned versions. Numbers refer to
[promises.json](probes/stable-02/promises.json), which records the exact stable
file, literal titles and line numbers, native implementation, and native test
for each family. These are representative source matches. The native tests
listed here were not all executed by this task.

| Stable promise families | Native locations examined |
| --- | --- |
| 1–5: quiet repeats, accepted delivery ownership, consumer's last-heard outcome, changed-input attribution, late/catch-up notices | `squeal-hooks/src/news`, `squeal-daemon/src/delivery`, `squeal-daemon/src/test_news`, `squeal-hooks/src/header/late.rs` |
| 6–7, 31: bounded Stop holds, regression interruption, test-command denial, harness protocol decisions | `squeal-hooks/src/stop`, `before`, `shell/output.rs` |
| 8–10: current/pending/stale/unknown, header/status agreement, named selection and unfinished listing | `squeal-states/src`, `squeal-cli/src/status_wait/selection.rs` |
| 11–12: moved run inputs reject a current pass; listing/index evidence stays qualified | `squeal-engine/src/outcomes/selection.rs`, `listing/git.rs` |
| 13–14: retry bounded by session/key; bounded new-failure confirmation | `squeal-cli/src/retry/records.rs`, `squeal-daemon/src/results/again.rs` |
| 15–17, 21: imports/declared inputs, environment/runner/install keys, runtime bytes and refused observations | `squeal-engine/src/keying`, `squeal-keys/src/environment.rs` |
| 18–20: edit/catch-up/named priorities, group moments, host/repository capacity | `squeal-scheduler/src/queue.rs`, `groups.rs`, `capacity` |
| 22–25: setup/load errors, lint current/history separation, ESLint dependencies, Oxlint config invalidation | `squeal-engine/src/outcomes/project.rs`, `squeal-lint/src/surface`, `provider` |
| 26–28: CI runner exit/bounded work, matching passing exports, candidate-tree/ignore proof | `squeal-ci/src/record`, `select`, `proof` |
| 29–30: runner discovery; independently valid policy fields survive invalid neighbors | `squeal-engine/src/assembly/host`, `squeal-policy/src/merge.rs` |

All native paths above are under `rust/crates/`. Priority folders contributed
730 delivery titles, 556 status, 1,932 scheduler, 460 lint, 18 run-evidence,
36 verdict, 54 retry, 364 CI, 1,156 runners, 323 keys and 114 policy titles.
These are inventory sizes, not counts of promises proved.

## Paired observations

**E:** [run 52677371690](https://github.com/hearsay-tools/squeal/actions/runs/52677371690)
has 64 observations per side, matching exit codes in all 64 pairs and no command
timeouts. The raw log contains all four required markers:

```text
SMOKE_EXECUTED stable
DELIVERY_ONCE stable
SMOKE_EXECUTED beta
DELIVERY_ONCE beta
```

| Observation | Stable | Beta.255 |
| --- | --- | --- |
| `run --all --wait 8000`; current failing tests | exit 1; 1 | exit 1; 1 |
| Registration failure rows; next unchanged boundary rows | 1; 0 | 1; 0 |
| Repair by editing; named wait | exit 0 | exit 0 |
| Recovery rows; repeated boundary rows | 1 PASS; 0 | 1 PASS; 0 |
| Break again; named wait | exit 1 | exit 1 |
| New failure rows; repeated boundary rows | 1 FAIL; 0 | 1 FAIL; 0 |
| Path selects nothing; malformed wait/retry | exit 3; exit 2 | exit 3; exit 2 |

Transition rows are counted after decoding hook JSON, excluding the previous
state in `FAIL -> PASS` or `PASS -> FAIL`. Recovery used automatic validation,
without a manual run. This was one node:test fixture and Claude Code unattended
hooks with a live parent process. It proves neither idle wake nor other harnesses,
runner combinations or load behavior. Timing samples are not benchmark evidence.

**E:** [run 52675889572](https://github.com/hearsay-tools/squeal/actions/runs/52675889572)
previously completed 55 paired interface observations and both execution markers.
[Run 52676874235](https://github.com/hearsay-tools/squeal/actions/runs/52676874235)
failed: the probe supplied CamelCase `PostToolBatch` as the native command
argument. The native CLI requires `post-tool-batch`; JSON still uses
`PostToolBatch` (`squeal-cli/src/hook/mod.rs`). Only the fixture was corrected.
That failure is preserved and is not classified as a product failure.

## Interface inventory and differences

**S:** [policy.json](probes/stable-02/policy.json) and
[nested-policy.json](probes/stable-02/nested-policy.json) have no stable-only
names in their examined shapes: 69 outer leaves, 10 nodeTest fields, 11 pytest,
12 Jest, five personal-config leaves. This does not establish equal effects.
The source parser inventory includes child Node/Git flags and cannot recognize
every generic `split_once('=')` path. Its differences are candidates, not lost
flags. Private `runner-host` and `store-process` dispatch entries changed with
native process architecture; this study establishes no public regression there.
**E:** beta help adds `--prerelease` and `--rollback`.

**S:** twelve stable environment-read names have no quoted native spelling.
`ESLINT_FLAGS`, `JITI_FS_CACHE` and `NODE_PATH` trace to the retained JavaScript
lint worker; `SQUEAL_JEST_LOADED_OUT` traces to the retained Jest runtime. The
other candidates concern test/debug controls, the old updater or TypeScript
spawning. No missing normal-use control was established. A file retained under
`src/` alone does not prove that it ships or executes. Spelling indexes include
quoted comments and inline Rust tests, and declarations include internal types.
The 371 declaration-property records without a native spelling are not a count
of missing public fields.

**E:** sampled JSON differences were beta's earlier `commit.{head,dirty,sinceHead}`
population, populated focused-check details, and additional `ps --repo`
`work.onRequest`/`worktrees[]` details. Stable populated commit metadata after the
edit too. `why.worktreeRoots` keys differ because isolated fixture paths differ.
Focused node:test behavior and repository status extensions are already covered
by existing research/decisions; no new fault is claimed. All raw field sets,
payloads, errors, help text and exit codes remain in the evidence.

## Open coverage

**U:** most scheduler and runner branches, end-to-end coverage for node:test and
Jest (D17), successful CI record/select/proof round trips, remote/container
execution, provider options, all environment effects, optional JSON variants and
complete schema equivalence were not determined. Depth before completeness was
explicitly authorized. Known “After stable” items in the board and
[stable-gaps.md](stable-gaps.md) are not rediscovered here.

Folders inventoried but not substantively compared: `bench`, `checkout`,
`ci-action`, `cli`, `code`, `commit`, `commit-side`, `contracts`, `core`, `daemon`,
`daemon-loop`, `e2e`, `fs`, `hash`, `integration`, `node-pin`, `not-run`, `plugins`,
`presence`, `proof`, `ps`, `reach`, `real-cli`, `revision`, `runner-host`, `shared`,
`slow`, `state`, `store`, `store-process`, `watcher`, and root-level test files.
`capacity` and `harness` were sampled only through the cited families. Every
priority folder also has unread bodies. No full-suite result is claimed.

Sources: [stable tree](https://github.com/hearsay-tools/squeal/tree/ace84ed8f3eb094a23aca0bf28fb20aa36366dfe),
[beta tree](https://github.com/hearsay-tools/squeal/tree/cd67d09146002c60db4092edb2645aa9b73f8d60),
[032 D15/D17/D18](../spec.md), the crosswalk and raw evidence linked above.
The throwaway workflow changes were restored before handoff; integrate the net
research change, not the probe workflow commits in isolation.
