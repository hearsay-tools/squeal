# Inventory: where the engine asks what runner it has

For [runner-contract.md](runner-contract.md). Coordinator `1d14fa2f`, 2026-12-25. Read at `afa251cac3` (0.2.0-beta.100). Every line of both tranches was `read in source code` with its surroundings. The first tranche is the engine's assembly; [the second](#second-tranche-the-other-crates) is the other crates (row 032-724).

## Method

`probes/runner-branches/check.mjs <commit>` runs two patterns over `rust/crates/squeal-engine/src/assembly/`, leaves out `host/` and comment lines, and compares the result with the classified lines in `branches.tsv`. It exits 1 and names every line that is new or gone.

- **Pattern A** gives the count the planning session reported: 95 lines in 24 files.
- **Pattern B** adds what A misses: 16 lines in 9 files, mostly `Host::Failed`.

A third pattern, set C, covers the second tranche the same way, against `crates.tsv`.

Limits: a pattern finds text. It misses a branch on a local variable (`vitest_batch` in `drive.rs`) and a match inside `host/`, which is the seam itself.

## Result

| Class | A | B | All | In protected files |
| --- | --- | --- | --- | --- |
| Runner fact | 17 | 1 | 18 | 1 |
| Place fact | 33 | 3 | 36 | 6 |
| Operation | 39 | 1 | 40 | 4 |
| Exception | 6 | 11 | 17 | 6 |
| **Total** | 95 | 16 | 111 | 17 |

- **Half are facts** (54 of 111), and they ask 24 different questions. A table can answer them.
- **40 are operations**, 9 of them building a host, which has to name the type somewhere.
- **5 exceptions are real.** They stay, each with its reason:
  - `failed-slot`: a slot whose runner could not start. It is a state, not a runner.
  - `vitest-session-beside`: a second Vitest session that runs a long pass while the first one lists.
  - `node-test-prepare`: a node:test project with a `prepare` command cannot be listed while the remote sleeps.
  - `handshake-probe`: the remote check starts an empty node:test session in a private directory.
  - `process-without-admission`: the internal process runner has no install to admit.

## First tranche, line by line

Line numbers are those of `afa251cac3`.

| Runner fact | Lines | Where |
| --- | --- | --- |
| `config_key` | 3 | `config.rs` 70, 71, 72 |
| `separate_pass` | 3 | `drive.rs` 194; `run/launch.rs` 75, 98 |
| `runner_id` | 3 | `gap.rs` 85; `remote/discover.rs` 379, 380 |
| `startup_reads` | 3 | `run/claims.rs` 64, 65, 66 |
| `own_node` | 2 | `config.rs` 196; `gap.rs` 303 |
| `missing_imports_block_reuse` | 1 | `complete.rs` 69 |
| `native` | 1 | `config.rs` 79 |
| `dormant_listing` | 1 | `remote/dormant/mod.rs` 150 |
| `wake_globs` | 1 | `remote/wake.rs` 27 |

| Place fact | Lines | Where |
| --- | --- | --- |
| `evidence` | 6 | `learn.rs` 151; `run.rs` 50; `run/claims.rs` 68; `run/launch.rs` 24; `standing.rs` 26, 33 |
| `routable` | 5 | `remote/mod.rs` 84, 153, 154, 75, 78 |
| `loss_owner` | 4 | `gap.rs` 212, 226, 252; `run/poll.rs` 74 |
| `producer_proof` | 3 | `complete.rs` 311; `run/poll.rs` 159; `scan/proof.rs` 11 |
| `needs_node` | 3 | `config.rs` 103; `gap.rs` 278; `plan.rs` 50 |
| `partial_listing` | 3 | `scan.rs` 150, 151, 166 |
| `keeps_walks` | 3 | `scan/cache.rs` 41, 73, 74 |
| `exclusive` | 2 | `drive.rs` 215; `plan.rs` 169 |
| `tentative_keys` | 1 | `complete.rs` 65 |
| `records_empty_crash` | 1 | `complete.rs` 135 |
| `confirms_refresh` | 1 | `confirm.rs` 21 |
| `joins_discovery` | 1 | `confirm.rs` 43 |
| `compares_routed` | 1 | `confirm.rs` 56 |
| `first_look` | 1 | `first_look.rs` 62 |
| `host_logs` | 1 | `run/launch.rs` 137 |

| Operation | Lines | Where |
| --- | --- | --- |
| `build` | 9 | `config.rs` 67, 76, 80, 87, 92, 137, 149, 177; `remote/dormant/list.rs` 90 |
| `list` | 6 | `scan.rs` 161, 200, 203, 204, 205, 326 |
| `cancel` | 3 | `quiet.rs` 222; `run/flight.rs` 158, 202 |
| `ended` | 3 | `rest.rs` 35, 36, 38 |
| `instance` | 3 | `run/launch.rs` 101, 112, 243 |
| `stage` | 3 | `run/launch.rs` 127, 162, 177 |
| `affected` | 2 | `edit.rs` 33, 34 |
| `widths` | 2 | `plan.rs` 182, 183 |
| `settle` | 2 | `run.rs` 173; `run/poll.rs` 61 |
| `prove` | 2 | `run/poll.rs` 142, 148 |
| `attempt` | 1 | `config.rs` 195 |
| `place` | 1 | `remote/mod.rs` 296 |
| `retire` | 1 | `run/flight.rs` 230 |
| `options` | 1 | `run/launch.rs` 147 |
| `peer_install` | 1 | `remote/discover.rs` 228 |

| Exception | Lines | Where |
| --- | --- | --- |
| `failed-slot` | 11 | `confirm.rs` 19, 22; `drive.rs` 273; `gap.rs` 131, 236, 242, 321, 371; `rest.rs` 37; `scan.rs` 141; `status.rs` 253 |
| `vitest-session-beside` | 3 | `complete.rs` 211; `drive.rs` 223; `run/launch.rs` 102 |
| `node-test-prepare` | 1 | `remote/dormant/list.rs` 93 |
| `handshake-probe` | 1 | `remote/mod.rs` 107 |
| `process-without-admission` | 1 | `scan.rs` 224 |

## How fast it goes stale

The same check on two other trees, 2026-12-25:

- `origin/main` (`464d0b4d60`): 89 lines in 23 files. One line is new and nine are gone, because main is behind the beta line.
- Row 613's branch (`3a8344e008`): 94 lines in 25 files. It adds a new branch in a new file, `folders.rs:31`, and removes three.

So run it again on the freeze SHA, before S1.

## Second tranche: the other crates

Row 032-724, 2026-12-25, read at `afa251cac3`. Every line was `read in source code` with its surroundings, and every list was compared with TypeScript at the same commit. Nothing was run except the probe.

The first count was 302 lines in 94 files. `check.mjs` now runs that pattern as set **C** and accounts for all of them:

| Lines | What |
| --- | --- |
| 255 | classified, in 83 files (`crates.tsv`) |
| 37 | inline unit tests: `#[cfg(test)]` items, `#[test]` functions and files a parent declares `#[cfg(test)]` |
| 5 | only the module name `failed_runners` (2 more are inside tests) |
| 5 | `use` lines, which ask nothing. The brief did not name these |

### Result

| Crate | Runner fact | Place fact | Operation | Exception | All |
| --- | --- | --- | --- | --- | --- |
| `squeal-cli` | 17 | 0 | 69 | 17 | 103 |
| `squeal-policy` | 25 | 0 | 8 | 10 | 43 |
| `squeal-ci` | 7 | 0 | 28 | 2 | 37 |
| `squeal-remote` | 11 | 0 | 1 | 4 | 16 |
| `squeal-daemon` | 5 | 0 | 6 | 2 | 13 |
| `squeal-ps` | 0 | 0 | 8 | 0 | 8 |
| `squeal-hooks` | 1 | 0 | 5 | 0 | 6 |
| `squeal-hosts` | 1 | 0 | 5 | 0 | 6 |
| `squeal-impact` | 5 | 0 | 0 | 0 | 5 |
| `squeal-wire` | 5 | 0 | 0 | 0 | 5 |
| `squeal-code` | 4 | 0 | 0 | 0 | 4 |
| `squeal-engine` | 4 | 0 | 0 | 0 | 4 |
| `squeal-sections` | 2 | 0 | 0 | 0 | 2 |
| `squeal-status` | 0 | 0 | 0 | 2 | 2 |
| `squeal-states` | 0 | 0 | 0 | 1 | 1 |
| **Total** | 87 | 0 | 130 | 38 | 255 |

11 of the 255 lines are in protected crates: `squeal-hooks` 6 and `squeal-wire` 5. `squeal-store` has none left.

- **No place fact.** Outside the engine nothing holds a `Host` or a `Spec`, so the place table stays inside the engine.
- **A third are runner facts** (87), and they ask 19 questions. 41 of the lines only write a runner's id, key or name. The table in `squeal-policy/src/runners.rs` has all three already.
- **Half are operations** (130), most of them in `squeal setup`, `squeal ci` and the code gate. They read or write one runner's own format and have to name it.
- **38 are exceptions**, with five reasons:
  - `vitest-excludes` (17): Vitest has one settings object, not a list of projects, so its excludes are read by name.
  - `vitest-by-default` (10): a project that no list names is Vitest's (003 D7).
  - `node-test-prepare` (5): only a node:test entry has a `prepare` command. The first tranche has the same exception.
  - `jest-names-yield` (5): a Jest project whose name is taken is skipped or renamed.
  - `jest-not-grouped-hint` (1): `checks[].runner: "jest"` gets its own hint.

### Lists that leave a runner out

Paths starting `R/` are under `rust/crates/`, `T/` under `src/`.

**No reason found, or a wrong one:**

| List | Leaves out | TypeScript too? | Reason | Row |
| --- | --- | --- | --- | --- |
| `R/squeal-daemon/src/registration/analysis/code.rs` 233, which tests give coverage | node:test, Jest, pytest | **No.** `T/core/code/coverage/runtime.ts:46` leaves out only pytest | none for node:test and Jest | A |
| `R/squeal-policy/src/facts.rs` 113, `listing_runners`, as read by `failed_runner.rs` 106 and `warmup/mod.rs` 36 | Jest | The list, yes (`T/core/state/header.ts:269`). These two uses, no | none: both callers have a Jest arm that never runs | B |
| `R/squeal-daemon/src/context/paths.rs` 145 and `R/squeal-hooks/src/news/mod.rs` 136, runners that load Node packages | Jest, pytest | Yes, `T/core/delivery/attribution.ts:294` | pytest: 007-40. Jest: none | C |
| `R/squeal-cli/src/checks/containers.rs` 80 (and 99 to 105) and `setup/plan.rs` 211, projects that can run in a container | Jest | Yes, `T/cli/container-blocked.ts:56` to 59 and `T/cli/setup/runners.ts:208` | none: `R/squeal-policy/src/settle.rs` 50 takes Jest's `container` | D |
| `R/squeal-cli/src/code_gate/runs.rs` 9 and `runner.rs` 79 to 94, runners the gate runs | Jest, pytest | Yes, `T/core/code/gate/types.ts:251` | none found in the code or in spec 015 | E |
| `R/squeal-ps/src/model/processes.rs` 197 to 208, processes it can name | Jest | Yes, `T/core/ps/processes.ts:194` to 196 | none | F |
| `R/squeal-policy/src/status.rs` 171, whether Vitest runs here | pytest, Jest | Yes, `T/core/status/snapshot.ts:329` | none: `facts.rs` 109 asks the same question of every list | G |
| `R/squeal-policy/src/facts.rs` 70, `groups.rs` 98 and `R/squeal-cli/src/checks/mod.rs` 156, entries marked slow | Jest | Yes, `T/core/daemon/check-groups.ts:58`, `T/core/slow/classify.ts:52` | known: 011-452 | 011-452 |
| `R/squeal-policy/src/facts.rs` 113, as read by the header and by `retry/evidence.rs` 68 | Jest | Yes, `T/core/state/header.ts:269`, `T/cli/retry-unlisted.ts:219` | known: 011-452 | 011-452 |
| `R/squeal-cli/src/status_wait/wake.rs` 156, test globs that wake a remote | Jest | Yes, `T/core/scheduler/wake-hint.ts:166` | known: 011-452. Harmless for code files: line 43 wakes on their extension first | 011-452 |

**With a reason:**

| List | Leaves out | TypeScript too? | Reason |
| --- | --- | --- | --- |
| `R/squeal-policy/src/checks.rs` 14, `deferred.rs` 11, `settle.rs` 170; `R/squeal-cli/src/checks/mod.rs` 182 | Jest (`settle.rs` also Vitest) | Yes, `T/core/daemon/check-groups.ts:35`, `T/core/daemon/policy-checks-settle.ts:61` | A check cannot name Jest, and the hint says so. Vitest's projects are not in the policy |
| `R/squeal-policy/src/runners.rs` 16, `deferred.rs` 70; `R/squeal-daemon/src/commands/source.rs` 144; `R/squeal-policy/src/settle.rs` 50; `R/squeal-cli/src/setup/candidates.rs` 153 | Vitest | Yes, `T/core/types/runner-kinds.ts` (`ListedKind`), `T/core/daemon/policy-containers.ts:99` | Vitest has no project list |
| `R/squeal-policy/src/settle.rs` 14, `R/squeal-cli/src/setup/jest.rs` 225 | Vitest, Jest | Yes, `T/core/daemon/policy.ts:236` | The names a Jest project must not take |
| `R/squeal-daemon/src/hook_registration/mod.rs` 259; `R/squeal-impact/src/coverage.rs` 54, 84, `report.rs` 106, 198 | names only pytest | Yes, `T/core/delivery/code-runners.ts:22`, `T/core/reach/stale-coverage.ts:125` | pytest gives no coverage. The product does not keep this for node:test and Jest: row A |
| `R/squeal-impact/src/report.rs` 133 | names only Vitest | Yes, `T/core/reach/report.ts:174` | The others count when they have a walk (015-116) |
| `R/squeal-ci` record and export | Jest, pytest | Yes, `T/core/ci/parts.ts:88` | Later work by spec 018 (lines 274 and 517) |
| `R/squeal-ci/src/transfer/environment.rs` 72 to 76, `R/squeal-sections/src/imports/descriptor.rs` 271 to 274 | Jest, pytest | Yes, `T/core/keys/environment-descriptor.ts:255` to 258 | CI exports neither, so there is nothing to tolerate |
| `R/squeal-cli/src/setup/candidates.rs` 67 to 82, 134 and `config.rs` 134 to 155, excludes and slow candidates | pytest, Jest | Yes, `T/cli/setup/exclude.ts:27` to 34, `T/cli/setup/candidates.ts:145` | 004 D7 names only `vitest.exclude` and `nodeTest[].exclude`. Setup offers less; it says nothing wrong |
| `R/squeal-cli/src/init/mod.rs` 73, 104 | pytest, Jest | Yes, `T/cli/init.ts:240` | `squeal setup` seeds those two (`setup/config.rs` 240, `plan.rs` 99) |
| `R/squeal-cli/src/status_at/inputs.rs` 105 | all but node:test | Yes, `T/runners/node-test/adapter-project.ts:92` is the only sender | The others read "does not tell whether the static closure is complete" |
| `R/squeal-cli/src/why/log.rs` 29 | all but node:test | Yes, `T/core/status/run-log.ts:60` | Only node:test writes a log for each file. Another run's folder is named |
| `R/squeal-engine/src/keying/mod.rs` 254 to 259 | Vitest | not looked up | Vitest names its modules itself |
| `R/squeal-cli/src/warmup/mod.rs` 38 | node:test, pytest | no such message there | Neither needs `node_modules` |

No runner is missing from `R/squeal-ci/src/versions.rs` 20 to 30, `R/squeal-remote/src/settings/mod.rs` 20, `R/squeal-wire/src/tags.rs` 53, `R/squeal-code/src/words.rs` 86, `R/squeal-cli/src/setup/block.rs` 135 (Vitest is added at 146) or the command matchers in `R/squeal-daemon/src/commands/source.rs`.

### Proposed rows

The cases follow from the source. None was run, so each row starts with a failing test. The coordinator gives the numbers.

**Only in Rust:**

- **A. node:test and Jest coverage is dropped (first).** The session's first message says "Coverage comes from Vitest, node:test and Jest runs only" (`R/squeal-daemon/src/surfaces/code/mod.rs`, `seed`). But `R/squeal-engine/src/assembly/host/events.rs` 130 to 148 (`retain_coverage`) keeps only Vitest's records, and `code.rs` 233 gives every other runner "no record".
  - **Case 1:** a node:test project, `coverage.enabled`, and a new function of complexity 25 in a file that a test loads but does not call. Stable reports it over the CRAP limit. Rust reports nothing, and its status says "from a test file with no coverage record".
  - **Case 2:** a source file that one Vitest file and one node:test file load. One unknown loader makes the whole file unknown (`R/squeal-code-pass/src/crap/signature.rs` 94 to 98), so Vitest's result for it is lost too.
  - Both places have to change. `events.rs` is inside `host/`, which neither tranche counts.
- **B. Warm-up forgets Jest.** `listing_runners` never holds Jest, so two Jest arms are dead code.
  - **Case 1:** a repository with only Jest, before `npm install`: `squeal setup --yes`. The line "skipped warm-up: install the repository's dependencies first" does not come, and the warm-up starts.
  - **Case 2:** Jest and pytest, and a warm-up without a verdict. The advice is "or `pytest`", without `npx jest`.

**In TypeScript too:**

- **C. A Jest failure gets no "No dependencies are installed".** **Case:** a new worktree without `node_modules`, inside a checkout whose Jest it finds; a Jest test fails with "Cannot find module". The same failure under Vitest gets the sentence. One of the two lines is in `squeal-hooks`, so this waits for the freeze.
- **D. A Jest container project that is not allowed is not named.** **Case:** `jest: [{name: "web", container: "backend"}]` with `backend` not allowed. `squeal checks` shows the `tests` count without "(excluding unlisted container projects: web)". If a `checks` key exists and the count is 0, the `tests` check is not shown at all (`R/squeal-cli/src/checks/mod.rs` 88 to 93). After a daemon has listed files, the setup plan leaves out Jest's unlisted container files as well.
- **E. The code gate says no test loads a file that Jest or pytest tests.** **Case:** a Jest project covers `src/cart.ts`; change a function there and run `squeal code gate`. The reason is "no test Squeal runs loads its file" (`R/squeal-cli/src/code_gate/report.rs` 7), but Squeal runs that Jest test. The smallest fix is the text; running Jest in the gate is a product decision.
- **F. `squeal ps` cannot name a Jest process.** **Case:** `squeal ps` during a Jest run shows an empty detail for the process, where pytest shows its files.
- **G. Status reports Vitest excludes in a repository without Vitest.** **Case:** `jest` or `pytest` projects, no Vitest, and an old `vitest.exclude`. Status prints "Not run: ... excluded by squeal.config.json". With `nodeTest` projects it does not. Small.

**011-452 needs its Rust places.** It is proposed for TypeScript and waits for the human. In Rust the same behaviour is in `facts.rs` 70 and 113, `groups.rs` 98, `checks/mod.rs` 156 and `wake.rs` 156. Its cases hold there:

- `jest[].slow: true` marks nothing slow, so those files run at each edit.
- A new Jest file gets "is not a test file Squeal has keyed" from `squeal retry`, not "Not listed yet".
- While listing, the header does not name Jest.

### Not decided

- **Every line has a class.** Two were close. `code_gate/runs.rs` 9 orders a report as well as naming the gate's runners; it is `gated`. `setup/plan.rs` 211 counts files and finds containers; it is `count_files`, and its container half is in row D.
- **B, case 1:** what the warm-up prints after it starts was not traced.
- **C:** that Jest resolves from the outer checkout was not tested.
- **E:** whether leaving Jest and pytest out of the gate was a decision. No text says so.
- **011-452's other two places**, the slow tier's runner per project and the observed names in the heartbeat, do not match this pattern. Their Rust counterparts were not looked for.
- **Lists the pattern cannot see:** those written with field access (`policy.jest`) or a local variable.

### Second tranche, line by line

Line numbers are those of `afa251cac3`. Paths leave out `/src`.

| Runner fact | Lines | Where |
| --- | --- | --- |
| `runner_id` | 18 | `squeal-hosts/pytest/environment/mod.rs` 81; `squeal-policy/runners.rs` 22, 23, 24, 25; `squeal-remote/daemon_lane/host.rs` 14; `squeal-remote/settings/lane.rs` 194, 195; `squeal-remote/settings/mod.rs` 20, 21, 22, 23, 24; `squeal-wire/start.rs` 39; `squeal-wire/tags.rs` 54, 55, 56, 57 |
| `config_key` | 12 | `squeal-cli/checks/containers.rs` 99, 103, 105; `squeal-cli/setup/candidates.rs` 153; `squeal-daemon/commands/source.rs` 144; `squeal-policy/defaults.rs` 39, 40, 41; `squeal-policy/runners.rs` 32, 33, 34, 35 |
| `name` | 11 | `squeal-cli/setup/block.rs` 136, 137, 138; `squeal-code/words.rs` 87, 88, 89, 90; `squeal-policy/runners.rs` 42, 43, 44, 45 |
| `records_coverage` | 7 | `squeal-daemon/hook_registration/mod.rs` 259, 263; `squeal-daemon/registration/analysis/code.rs` 233; `squeal-impact/coverage.rs` 54, 84; `squeal-impact/report.rs` 106, 198 |
| `import_tolerates` | 5 | `squeal-ci/transfer/environment.rs` 72, 73, 76; `squeal-sections/imports/descriptor.rs` 271, 274 |
| `grouped` | 5 | `squeal-cli/checks/mod.rs` 182; `squeal-policy/checks.rs` 14; `squeal-policy/deferred.rs` 11; `squeal-policy/settle.rs` 170; `squeal-remote/daemon_lane/factory.rs` 56 |
| `listed` | 5 | `squeal-policy/deferred.rs` 70; `squeal-policy/runners.rs` 16, 52; `squeal-remote/daemon_lane/factory.rs` 69; `squeal-remote/dormant.rs` 13 |
| `adapter_version` | 4 | `squeal-ci/versions.rs` 21, 22, 23, 28 |
| `by_hand` | 4 | `squeal-cli/failed_runner.rs` 109, 110, 111, 112 |
| `marks_slow` | 3 | `squeal-cli/checks/mod.rs` 156; `squeal-policy/facts.rs` 70; `squeal-policy/groups.rs` 98 |
| `containable` | 2 | `squeal-cli/checks/containers.rs` 80; `squeal-policy/settle.rs` 50 |
| `loads_node_packages` | 2 | `squeal-daemon/context/paths.rs` 145; `squeal-hooks/news/mod.rs` 136 |
| `native` | 2 | `squeal-engine/keying/identity.rs` 178, 183 |
| `reads_are_modules` | 2 | `squeal-engine/keying/mod.rs` 255, 256 |
| `gated` | 1 | `squeal-cli/code_gate/runs.rs` 9 |
| `wake_globs` | 1 | `squeal-cli/status_wait/wake.rs` 156 |
| `needs_node_modules` | 1 | `squeal-cli/warmup/mod.rs` 38 |
| `stores_walks` | 1 | `squeal-impact/report.rs` 133 |
| `header_names` | 1 | `squeal-policy/facts.rs` 113 |

| Operation | Lines | Where |
| --- | --- | --- |
| `seed` | 14 | `squeal-cli/init/mod.rs` 73, 104; `squeal-cli/setup/config.rs` 240; `squeal-cli/setup/jest.rs` 162, 163, 232; `squeal-cli/setup/plan.rs` 88, 89, 99; `squeal-cli/setup/projects.rs` 14, 15, 71, 72, 102 |
| `exclude_files` | 13 | `squeal-cli/setup/candidates.rs` 67, 68, 70, 82; `squeal-cli/setup/config.rs` 116, 137, 138, 140, 144, 153; `squeal-cli/setup/format.rs` 17; `squeal-cli/setup/plan.rs` 104, 110 |
| `build` | 10 | `squeal-ci/export/host.rs` 52, 57; `squeal-cli/code_gate/runner.rs` 79, 85, 129, 131, 140, 142; `squeal-hosts/pytest/run/command.rs` 120; `squeal-remote/daemon_lane/runner.rs` 41 |
| `match_command` | 10 | `squeal-daemon/commands/source.rs` 156, 175, 223, 244, 252; `squeal-hooks/before/command.rs` 84, 166, 167, 168, 202 |
| `test_arguments` | 9 | `squeal-ci/select/args.rs` 93; `squeal-ci/select/format.rs` 26, 35, 36, 117, 126, 133, 134, 135 |
| `record_part` | 8 | `squeal-ci/record/args.rs` 120; `squeal-ci/record/raw/flags.rs` 41; `squeal-ci/record/raw/node.rs` 192; `squeal-ci/record/raw/project.rs` 51, 52; `squeal-ci/record/raw/vitest.rs` 72; `squeal-ci/record/start.rs` 32, 118 |
| `detect` | 8 | `squeal-cli/setup/jest.rs` 36, 149, 154; `squeal-cli/setup/plan.rs` 297; `squeal-cli/setup/projects.rs` 275; `squeal-daemon/commands/source.rs` 69; `squeal-policy/status.rs` 215, 232 |
| `recognise_process` | 8 | `squeal-ps/model/processes.rs` 200, 203, 206, 213, 214, 223, 227; `squeal-ps/render/table.rs` 157 |
| `export_part` | 6 | `squeal-ci/export/mod.rs` 30, 96, 100; `squeal-ci/export/node.rs` 73, 106, 228 |
| `read_projects` | 6 | `squeal-policy/projects.rs` 88, 92, 96; `squeal-policy/shape.rs` 42, 43, 44 |
| `logs` | 5 | `squeal-cli/code_gate/logs.rs` 92; `squeal-cli/why/log.rs` 29, 154; `squeal-cli/why/output.rs` 184, 265 |
| `slow_candidates` | 5 | `squeal-cli/setup/candidates.rs` 134, 136, 142, 161, 172 |
| `list_files` | 5 | `squeal-cli/setup/candidates.rs` 150, 158; `squeal-cli/setup/format/sections.rs` 340; `squeal-cli/setup/listing.rs` 29, 158 |
| `plan_text` | 5 | `squeal-cli/setup/format/sections.rs` 135, 136, 138, 147; `squeal-cli/setup/projects.rs` 282 |
| `read_config` | 4 | `squeal-hosts/pytest/environment/toml.rs` 25, 27, 61, 64 |
| `new_projects` | 3 | `squeal-ci/select/plan.rs` 68, 69, 85 |
| `tell_closures` | 3 | `squeal-cli/code_gate/collect.rs` 122, 222; `squeal-cli/status_at/inputs.rs` 105 |
| `count_files` | 3 | `squeal-cli/setup/plan.rs` 199, 204, 211 |
| `import_part` | 2 | `squeal-cli/code_gate/parts.rs` 100; `squeal-cli/code_gate/runs.rs` 51 |
| `map_coverage` | 1 | `squeal-cli/code_gate/coverage.rs` 159 |
| `widths` | 1 | `squeal-cli/code_gate/estimate.rs` 16 |
| `gate_report` | 1 | `squeal-cli/code_gate/runs.rs` 54 |

| Exception | Lines | Where |
| --- | --- | --- |
| `vitest-excludes` | 17 | `squeal-ci/export/host.rs` 43, 44; `squeal-cli/checks/mod.rs` 238, 243; `squeal-cli/code_gate/runner.rs` 126; `squeal-cli/retry/evidence.rs` 70; `squeal-cli/setup/format.rs` 67; `squeal-cli/setup/plan.rs` 280, 312; `squeal-cli/status_wait/selection.rs` 149; `squeal-daemon/commands/evidence.rs` 160; `squeal-daemon/commands/mod.rs` 105; `squeal-policy/defaults.rs` 43; `squeal-policy/shape.rs` 47; `squeal-policy/status.rs` 159; `squeal-status/policy.rs` 147, 148 |
| `vitest-by-default` | 10 | `squeal-cli/setup/block.rs` 145; `squeal-cli/setup/candidates.rs` 156; `squeal-policy/facts.rs` 111; `squeal-policy/runners.rs` 70; `squeal-policy/status.rs` 171; `squeal-remote/daemon_lane/host.rs` 54; `squeal-remote/dormant.rs` 26; `squeal-remote/lane/mod.rs` 268; `squeal-remote/pool_router/options.rs` 34; `squeal-states/outstanding.rs` 288 |
| `node-test-prepare` | 5 | `squeal-cli/code_gate/runner/prepare.rs` 23, 27, 31, 32; `squeal-cli/code_gate/runs.rs` 57 |
| `jest-names-yield` | 5 | `squeal-cli/setup/jest.rs` 225, 227; `squeal-policy/settle.rs` 14, 19, 39 |
| `jest-not-grouped-hint` | 1 | `squeal-policy/checks.rs` 71 |
