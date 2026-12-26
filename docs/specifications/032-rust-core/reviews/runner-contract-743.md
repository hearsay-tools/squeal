# Review of row 032-743, the free files ask the runner facts (S2, first part): PASS

Commit `df792c6a53e611b85370f54eed75af67449edc9a`, base `4e8f6f3e69de109916eb24ef8c83b471d7b6fba2`. The reviewer wrote none of it. 2026-12-26.

**0 blockers, 0 should-fix, 5 notes.** All three required runs are done. Base and head gave the same runs, verdicts, keys and texts in every project tried. Every wrong cell that a replaced line reads turns a test red.

Paths without a folder are under `rust/crates/squeal-engine/src/assembly/`.

## Checks

All Rust ran on one boat.dev sandbox (8 vCPU, Linux x64). The results in this table come from a clean clone that was never changed: `git rev-parse HEAD` gave the commit and `git status --short` was empty before and after. Wrong copies had their own clones and target directories.

| Check | Result |
| --- | --- |
| `cargo fmt --check` | clean |
| `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings` | clean |
| `cargo test --locked -p squeal-engine --lib` | 72 passed, 1 ignored |
| `--lib facts:: -- --include-ignored`, Node 22.19.0 and 26.13.0 | 28 passed on each |
| `--lib facts::`, five times beside other work | 5 of 5 passed, about 4 s each |
| `--test assembly`, without Node | 80 passed |
| `--test assembly <group> -- --include-ignored`, Node 22.19.0 and 26.13.0, Python 3.13 | on each: `contract::` 39, `project_node::` 10, `failed_runner::` 10, `container::` 26, `remote::` 137, `python` 8 passed |
| `cargo test --locked -p squeal-policy -p squeal-remote` | all passed |

## Required run 1: wrong cells and wrong lines

My own script, written before the worker's was looked for: one change at a time, then `--lib facts::` without the ignored test. **63 changes, 61 red, 2 green, none hung.** The slowest took 32 s. Neither green one is a wrong answer; both are explained below.

**Cells, 37 changes:**

| What | Changed | Test that failed |
| --- | --- | --- |
| `native`, each of the 4 runners | 4 of 4 red | `native_and_the_two_names_of_a_part` |
| `own_node`, each runner | 4 of 4 red | `own_node` |
| `wake_globs`, each runner | 4 of 4 red | `wake_globs` |
| `needs_node`, each of the 6 places | 6 of 6 red | `needs_node`; `own_node` too for JS here and the container |
| Conversion, each runner to another one | 4 of 4 red | `conversion` and others |
| Id, each runner | 4 of 4 red | `conversion`, `native_and_the_two_names_of_a_part` |
| Configuration key, each runner | node:test, pytest, Jest red; **Vitest green** | `native_and_the_two_names_of_a_part` and others |
| `REMOTE_RUNNERS` without node:test, without pytest (the wake loop now walks this list) | 2 of 2 red | `the_lane_of_each_js_runner`, `wake_globs` for node:test; many for pytest |
| How they are joined: `own_node` without the place, or without the runner; `Spec::at` with a wrong place (2); `Spec::kind` without pytest | 5 of 5 red | `own_node`, `native_and_the_two_names_of_a_part`, `slot` |

The Vitest key is green because no replaced line reads it: Vitest has no list of projects and its `wake_globs` is no.

**Lines, 26 changes:**

| Line | Wrong question put back | Result |
| --- | --- | --- |
| `config.rs`, `native` | `own_node`, `wake_globs`, `dormant_listing`, negated | 4 of 4 red |
| `config.rs`, `attempt` | always, never, negated, `dormant_listing` | 4 of 4 red, `own_node` |
| `gap.rs`, `record_bad_nodes` | any part, no part, any JS project, the runner without its place, `dormant_listing` | 4 red, `own_node`; **`dormant_listing` green** |
| `gap.rs`, `Spec::runner` | `name`, `key`, another text for a command | 3 of 3 red |
| `remote/wake.rs` | `own_node`, `native`, `dormant_listing`, all, none, `id` in place of `key` | 6 of 6 red, `wake_globs` |
| `host/routed.rs` | always Vitest, node:test, pytest, Jest | 4 of 4 red, `the_lane_of_each_js_runner` |

`dormant_listing` in `record_bad_nodes` is the same answer today: it adds only Vitest, and a Vitest part has no project name to match.

The wrong wake lines fail after about 23 s, so what fails there is the machine that did not wake. The wrong cells of `wake_globs` fail at once, at the literal.

**The literals are the base's answers.** The four product files were put back to the base and the tests left at the head (after `cargo clean -p squeal-engine`): 27 passed, 1 ignored.

## Required run 2: the same projects through base and head

**Engine.** A test module of mine (`review743.rs`, nine tests, not committed) was added to `--test assembly` on both sides, with the existing stand-ins: `container.rs` for Docker, `remote/routing.rs` with `peer.cjs` for the machine. Both sides used the same checkout path and the same project paths, so nothing had to be masked. Each case writes down every run with its end, files, verdicts, keys, fingerprints and error text, every failed runner, every problem, and whether the machine sleeps. Node 22.19.0, the project's own Node 26.13.0, Python 3.13 with pytest 9.2.0.

`cargo test --locked -p squeal-engine --test assembly rv_ -- --ignored`, base twice and head once: 9 passed each time.

| Compared | Result |
| --- | --- |
| Base against base | 36 of 36 transcripts equal, 53 runs; one has its runs in another order |
| **Base against head** | **36 of 36 equal, 53 runs; 35 byte for byte, the same one in another order** |

The order differs in `all-beside`, where four runners run at the same time. It differs between two runs of the base as well.

| Situation | Test | What was seen on both sides |
| --- | --- | --- |
| node:test with its own Node, pytest and Vitest beside it; all fail, heal; then the Node goes and comes back | `rv_all_beside` | each project's own Node version in its error text; one failed runner while it is gone |
| Own Node not valid at the first start: missing, not executable, no interpreter, a script that exits; then repaired | `rv_own_node_bad` | `cannot verify its Node executable ./tool` for the first three, `the runner is unavailable` for the script that exits; then the file runs |
| The part failed for another reason, and its Node is gone at the retry | `rv_retry_without_its_node` | the reason changes to `cannot verify its Node executable ./tool: entity not found` |
| Every runner fails beside one that works: Vitest, node:test, Jest, pytest, a container for each of the last three, a command | `rv_failed_texts` | seven failed runners and a crashed command |
| One failing runner alone, and two node:test projects with bad Nodes | `rv_alone` | the text for the whole listing |
| A run that dies or is too slow | `rv_crash_and_timeout` | `pytest: pytest ended without a complete report ...`, `process: command terminated by signal 9`, `timed out after 6 s` |
| pytest in a container: no consent, pass, fail, no report. node:test there, also with a `node` that is not there | `rv_containers` | runs on `container backend`; no `verify its Node` text |
| A sleeping machine. Edit of `notes.txt` and of an `.odd` file outside the pattern, then of one inside | `rv_wake` | node:test, pytest, both with a `cwd`, both together and a container's `include` wake it; Jest's does not; the other files never do |
| Each runner on a machine that takes all runners, only this one, only another one | `rv_routed` | the same runner starts there, or none |

**Does this comparison see a wrong line?** The head with one wrong line, only the cases that meet it: see [below](#the-comparison-with-a-wrong-line).

**Real binary.** `squeal` built from each side, one project at one path: node:test, node:test with `"node": "./tool"`, Vitest, pytest 9.2.0, and a pytest project without Python. `squeal start`, then `status --wait` and `status --json` with the Node missing, there, all tests broken, healed, and the Node gone again; then `stop` and a read of the store. 14 files of output. After masking the commit id, `after N s` and the heartbeat, only `recordedAt` and `loadPerCpu` differ, in one JSON. The failed runners' texts, the runs and the stored results are equal.

## Required run 3: counts and CI

`node check.mjs <commit>` from `origin/main`:

| | Base | Head |
| --- | --- | --- |
| Exit | 0 | 1 |
| A | 95 lines, 24 files | 91 lines, 24 files |
| B | 16 lines, 9 files | 15 lines, 8 files |
| C | 255 | 255 |

It names five lines as `GONE` and none as `NOT CLASSIFIED`. They are exactly the replaced ones. The sixth, in `host/routed.rs`, was never counted, because the script leaves out `host/`.

**For the coordinator:** remove these five rows from `branches.tsv`. Tried on a copy: the script then exits 0 on the head, with 13 runner facts left in A and none in B.

- `config.rs` 79 (`native`) and 196 (`own_node`)
- `gap.rs` 85 (`runner_id`) and 303 (`own_node`)
- `remote/wake.rs` 27 (`wake_globs`)

**The new CI line** was cut out of `rust-parity.yml` with `grep` and run as it stands, in `rust/`, after `pnpm install --frozen-lockfile`, with Node 26 on `PATH` as in that step:

| `SQUEAL_NODE` | Result |
| --- | --- |
| 22.19.0 | `running 1 test`, `what_a_js_walk_names ... ok` |
| 26.13.0 | the same |

It sees what CI could not see before: `closure_names_imports` changed for Vitest, node:test and Jest, one at a time, and the line failed 3 of 3 times. That closes finding 1 of the [review of 725](runner-contract-725.md).

## By reading

- **Taken back alone.** The worker's claim was checked for all six commits after the first, not only two. `git revert` had no conflict, clippy for `squeal-engine` was clean and the facts tests passed each time. Each commit on the way also builds and passes. The first one, visibility, carries the others and cannot go alone; its message says so.
- **Expected answers.** `native`, `own_node`, both sides of `record_bad_nodes`, `wake_globs`, the runner's text and the lane are literals now. None comes from a table.
- **The order in `remote/wake.rs`** is the same: `REMOTE_RUNNERS` has node:test before pytest. It would not matter, because any matching rule wakes the machine.
- **The marks.** Without them the compiler reports six warnings, one for each mark: four of the six re-exported names, seven of the ten fields of `RunnerFacts`, four methods of `At`, `Host::place`, two variants of `Place`, and most fields of `PlaceFacts`. So no mark stands on something that is wholly used. A mark that is no longer needed is itself a warning, which CI denies.
- **`host::facts` in the whole assembly.** The callers need `kind` and `runner`. Every item in the module already said `pub(in crate::assembly)`, so nothing got wider than it was declared, and nothing leaves the assembly. The next slices need `Place`, `Slot` and `StartupReads` from it.
- **The wake test with 20 seconds.** It still proves the wake: the loop ends as soon as the machine is awake, and a machine that never wakes fails after 20 s (run 1, six wrong lines). Could another cause wake it late and hide a missed wake? The cases that must not wake are watched for only 1 s, so they do not answer that. I gave them 20 s as well: 3 of 3 tests of that file passed. Nothing else wakes it.
- **Readability.** `gap.rs` is shorter and clearer. `config.rs` and `remote/wake.rs` are a little longer than what they replaced, but still say what they ask.

## Notes

1. **The comment in `host/facts.rs` promises too much. Plausible.** It says the marks go "S6 of the design at the latest". `closure_names_imports` is asked by no line of any slice: `learn.rs` looks at the walk itself. If that stays so, `RunnerFacts` needs its mark after S6 as well. Say so in the comment, or decide in S3 whether `learn.rs` asks the fact.
2. **A mark on a whole item hides the next unused thing in it.** Case: a new method of `At` that nobody calls gives no warning while the mark on the `impl` stands. Acceptable until S3, which removes most of it.
3. **`native` still means pytest at that line.** `config.rs` asks "does it need no Node host" and then builds `Spec::Pytest`. Case: a fifth, native runner would be started as pytest, and the compiler would not say so. The old line had its own form of this gap. Note it for the day a fifth runner comes.
4. **The same list still stands in `squeal-cli/src/status_wait/wake.rs`** (`["nodeTest", "pytest"]`). It is outside this row and in the inventory (set C). Until it asks the same fact, a change of `wake_globs` would change the engine and not the CLI.
5. **`check.mjs` does not count the new calls.** A line that asks `facts::runner(..)` or `.at()` matches no pattern. That is right for its purpose, which is to count what is left.

## The comparison with a wrong line

| Wrong line | Cases run | Seen |
| --- | --- | --- |
| `attempt` never checks the Node | `rv_retry_without_its_node` | yes: the reason becomes `the runner is unavailable` |
| `record_bad_nodes` finds no part | `rv_own_node_bad` | yes in the three cases it meets: the whole listing fails, and no other runner runs. The script that exits is a valid file, so that case does not ask this line |
| The wake loop asks `own_node` | `rv_wake` | yes: the pytest machine stays asleep |
| The runner's `name` in place of its id | `rv_alone` | yes for node:test and Jest. For pytest both are `pytest` |

## Not tested

- macOS, real Docker and a real remote machine. The container and the machine are the existing stand-ins.
- Hosted CI: `rust-parity.yml` itself did not run. Its new line was run by hand, not under the job's cache and time limit.
- Jest with a real install through base and head. Jest was compared as a failed runner, in a container without consent and on the stand-in machine; its walk was run by the ignored test.
- The full engine suite, and speed. The worker's `@quick` run is the coordinator's to read.
