# Causes of the pytest and Jest faults (731, 732, 736, 737)

Status: complete. Published beta.99 (`b3ed3eee35`) against stable 0.1.812 (`ace84ed8f3`), 2026-12-25, one boat.dev sandbox, one run per case. "734" is a build of `cez/60735288-runners-734` (`0acb934f96`). No product code was changed; a "copy" is beta.99 with only the change named beside it. Paths without a folder are under `rust/crates/squeal-engine/src/`.

## Answers

| Fault | Cause | Where | Whom it hits | Label |
| --- | --- | --- | --- | --- |
| 736: a second worktree takes over no pytest result | The keys are equal. One condition skips every runner that is not a local JavaScript host | `assembly/complete.rs:65` | pytest, and **every runner in a container** (node:test in Docker too) | proven |
| 736 for local Jest and node:test | No fault: 60 of 60 each, as stable | | | proven |
| 731: a pytest process dies, its finished file is lost | Any failure of the run returns before the finished files are read | `assembly/host/report.rs:89` | local pytest only | proven |
| 732: the same in a container, at the time limit | An ended container command returns an empty report before its events are read | `assembly/host/container/mod.rs`, `execute` | pytest in a container | proven by run, place read |
| New: a pytest file with a computed import never gets a result | The file is marked "incomplete", and the result of a marked file is not saved | `assembly/run.rs:104`, mark from `assembly/host/graph.rs:129` | pytest only; one `conftest.py` stops its whole folder | proven |
| New: `squeal stop` drops files that had finished | The shutdown cancels the runs and never reads their reports | `assembly/host/worker/retirement.rs:97` | **core**: Vitest, Jest and pytest | proven by run, place read |
| 737: a crashed run's files are called "never run" | Nothing writes the reason | see [737](#737-files-whose-run-crashed-are-called-never-run) | **core** | proven |

All of it is still so on 734, as far as tested: 736, 731 and the computed import by run, the others by diff (that branch does not change their places).

The most urgent is the computed import: a valid test runs, passes and has no result, on every try.

## 736: no pytest result is taken over by a second worktree

**Evidence.** Two worktrees at one commit; the first runs all, the second starts. "Equal" counts the test files with the same stored key in both (`test_file_keys`); "taken" counts `known_states` rows with `origin_kind = 'inherited'` in the second.

| Case | Files | Equal | Taken, stable | Taken, beta.99 | Taken, copy without the condition |
| --- | --- | --- | --- | --- | --- |
| pytest | 60 | 60 | 60 | **0** | 60, in 0.4 s |
| pytest, 734 | 60 | 60 | | **0** | 60 |
| Jest | 60 | 60 | 60 | 60 | |
| node:test | 60 | 60 | 60 | 60 | |
| pytest in Docker | 12 | 12 | 12 | **0** | 12 |
| node:test in Docker | 12 | 12 | 12 | **0** | 12 |

The published beta and my unchanged build of its source gave the same 0, so the copy differs by the condition alone. The copy is without this first line:

```rust
if !matches!(self.hosts[part], Host::Js(_))
    || !index.is_current(&self.ledger, key)
    || (/* node:test without imports */)
{ continue; }
```

**Why it is there.** It came with row 032-318 (`8c9a087660`, `317f56b1e4`, 2026-12-16), whose brief covers JavaScript results only. I found no safety reason in the brief, the commits, the reviews wave-10c-1 to r6 or the notes (read). **Corrected by the coordinator, 2026-12-25: there is one, for pytest.** `assembly/plan/evidence.rs` trusts a pytest result only with a proof of the local Python that made it, and stored results do not carry that proof. It came from two proven wrong passes (reviews wave-8b-r2 and r3, B2a). So the condition is not the whole repair; row 032-736 first has to show what the key does not cover.

**What a take-over must refuse.** Tested with pytest, 20 files; stable and the copy did the same in each case.

| The second worktree has | Taken | Right? |
| --- | --- | --- |
| one more package in its venv | 0 of 20 | yes |
| another version of one source file | 19 of 20, not the file that imports it | yes |
| another version of a data file that a test only opens | 20 of 20, one of them a wrong pass | no; a known limit of stable, not made by this repair |

A repair must also keep, all read in source:

- the skip of files marked incomplete (`complete.rs:53`);
- `index.is_current`;
- the checks in `squeal-daemon/src/results/dormant.rs`;
- the node:test condition. It names the local host only, so **a repair that opens containers must add node:test in a container to it**. Its reason: what a computed import loads can differ between worktrees at the same key. The same holds for a pytest file whose mark is lifted (below). Stable takes those over.

**Repair.** Shared code, `complete.rs` only. @6524's branches change this file often, though not this condition; expect a merge conflict.

**Red test.** Two worktrees at one commit, pytest; the first has run all. The second starts: every file is inherited and no run is recorded there. Again with node:test in a container.

## New: a pytest file with a computed import never gets a result

**Cause.** `graph.py` marks a test file incomplete when it, a `conftest.py` or any module it reaches calls `importlib.import_module` or `__import__` with something other than a plain text constant, or when one of them does not parse. `run.rs:104` then gives the finished run no key to save under, and `run.rs:209` reports the file as unknown. Status says "never run". It was made on purpose, as a guard (`285d8d1124`, 032-279 B1 S1; kept by 032-306).

Stable makes the same mark and only writes a note: "keyed by what their runs import" (`src/runners/pytest/adapter.ts:189`).

**Evidence.** `dyn.mjs`, 6 files. After the full run, the script edits the module that only the computed import names.

| The computed import is in | Stable | beta.99 | Copy without the mark, after the edit |
| --- | --- | --- | --- |
| one test file | 6 have a result | 1 never gets one | 1 failure, as stable |
| a module that 3 tests use | 6 | those 3 never | 3 failures, as stable |
| the `conftest.py` | 6 | **all 6 never** | 1 failure, as stable |

- 734: 0 of 6 with the `conftest.py`, and 10 of 20 where every second file has such an import. `bb0aefcee5` does not change it.
- Vitest and node:test with every second file like that: 20 of 20 on both sides.
- So the beta's key already covers what the run really imported, and the edit is found.

**The same guard hides syntax errors** (added by the coordinator, 2026-12-25; published beta.102 `c9f1a3cf0e` against stable 0.1.812, `syn.mjs`, one run per case, 6 files). An edit leaves an open bracket; "alert" is the hook text the agent gets.

| The edit breaks | Runner | Stable | beta.102 |
| --- | --- | --- | --- |
| a module's syntax | pytest | alert after 2.0 s, `status --wait` exits 1 | **no alert**, exits 3, 0 known failures; `run --all` exits 3, "checkpoint ended abandoned" |
| a test file's syntax | pytest | alert after 2.1 s | **no alert**, the same |
| a module's or a test file's syntax | Vitest, Jest, node:test | alert | alert |
| a value, no syntax error (control) | pytest | alert after 2.0 s | alert after 1.9 s |

The test `k3_syntax_break_runs_and_recovers` expects this today. The reason "does not parse" comes from `graph.py`; the result is dropped at the same line as above.

**Not tested:** a first run during which the hidden module changes. The key before that run does not name the module, so a repair must refuse that result.

**Repair.** The pytest part: when a run's observed imports are in the key, the mark no longer bars its result (`run.rs`, `graph.rs`, and the readers of `inventory.incomplete`). @6524's branches change `run.rs` often, and 734 changes `graph.rs`.

**Red test.** A `conftest.py` with `importlib.import_module("app." + name)`: after `run --all`, every file has a result. Then break that module: the tests that use it run again and fail.

## 731: a pytest process that dies loses its finished file

**Evidence.** Three files; the second kills its process after the first has ended (`MODE=kill`).

| Runner | Stable keeps | beta.99 keeps |
| --- | --- | --- |
| pytest | the first file | nothing; 734 the same |
| Jest | the first file | the first file |
| Vitest | nothing | nothing |
| node:test | the other two, the second failed | the same |

At the time limit (`MODE=hang`, local) both sides keep the two good files.

**Cause.** `Report::pytest` returns at once when `RunReport.failure` is set, with `r.completed` unread. A copy with `report.failure.is_some() && r.completed.is_empty()` keeps the first file.

**That copy is not the repair.** `failure` stands for two cases (`squeal-hosts/src/pytest/run/finish.rs`, about 170 to 195): "pytest ended without a complete report", where the finished files are good, and a failure that belongs to no file, or refused flags, where they are not. The report must tell them apart. Stable does (`src/runners/pytest/run/batches.ts:57`).

**Repair.** The pytest part: `host/report.rs` and `pytest/run/finish.rs`. No branch of @6524 changes them.

**Red test.** The project above: the first file is current, the other two are not, and status gives the reason.

## 732: the same in a container

| Case, pytest in Docker | Stable | beta.99 |
| --- | --- | --- |
| one file never ends, limit 12 s | first file kept, 3 runs | first file **runs a second time**, 4 runs |
| a test kills its process | first file kept, reason given | all three files run 3 times, nothing kept; then "inputs changed during 3 runs in a row", which is **false** |

**Cause (read).** Two places, before any finished file is used:

- `execute` returns an empty report when the command ended by the time limit or was cancelled, before the events file is read.
- `assembly/host/container/pytest.rs:191` turns every incomplete report into an error, so a dead process counts as a lost host. The run is tried again, and the text for repeated runs without a named path is "inputs changed" (`outcomes/report.rs:247`).

Stable runs the same runner code inside the container as outside, so it has no second path.

**Repair.** The container's pytest part, with the same distinction as 731, and the text in shared code. 734 changes two lines of `container/mod.rs`; many branches change `outcomes/report.rs`.

**Red test.** Both rows of the table, in Docker: the first file runs once and stays current, and no text says that inputs changed.

## New: `squeal stop` drops files that had finished

**Evidence.** Three files, one that never ends; `squeal stop` after 12 s.

| Runner | Stable keeps | beta.99 keeps |
| --- | --- | --- |
| Vitest | two files | nothing |
| Jest | one | nothing |
| pytest, local and Docker | one | nothing |
| node:test | one | one |

The work is repeated; no result is wrong. I found no decision that allows it (read: rows 627 and 664, and 032-362 in the spec).

**Every end of a worktree's daemon goes this way** (read): `squeal-daemon/src/registration/mod.rs:276` to `WorktreeEngine::shutdown`. There is no `squeal restart` command on either side. A session end alone stops nothing: 20 s later both daemons still had the same run going.

**Repair.** Shared code, `retirement.rs` and its caller. The branches `b28`, `check-661`, `check-76` and `records` touch `retirement.rs`.

**Red test.** Vitest, one file done and one hanging: after `squeal stop` and a new start, the finished file is current without a run.

## Would a declared fact prevent this?

| Fault | A declared fact in [runner-contract.md](runner-contract.md) |
| --- | --- |
| 736 | **Yes.** "Takes over results of other worktrees" must be answered for each runner and each place. The table's `missing_imports_block_reuse` already said "not asked" for pytest |
| Computed import | **Yes.** "A computed import bars the result" would stand as yes for pytest and no for the others |
| 731, 732, `squeal stop` | No. Behaviour is missing. One contract test for all runners and places would catch it: "a run that ends early keeps its finished files", ended by a crash, the time limit and a stop |
| 737 | No. A record is missing; `records_empty_crash` covers a part of it |

## Not looked at

- Jest in Docker: my project lists no tests there, on stable either.
- Vitest in Docker, for 736 and 732. The code path is the container's, so 736 is plausible there.
- Remote hosts, `xdist`, Windows and macOS.
- 734 with the JavaScript runners: its build refused the published runner files.
- Whether 732's repeated runs also happen when a container itself is stopped from outside.
- Speed. Every number is one run.

## 737: files whose run crashed are called "never run"

**Cause, in short.** Status looks up why a file has no result in one store record, `unknown-files:<worktree>`. Stable writes it whenever a run leaves a file without a result. The Rust code only reads it: nothing writes it. So status falls through to its last answer, "never run". It is in the shared code and hits every runner.

### The test file

Three test files that pass; the second one also has a test that kills its own process. `MODE=kill` of [die.mjs](probes/pytest-jest-causes/die.mjs) makes the project.

Vitest and Jest, added to `test/m1.test.js`:

```js
test("dies", async () => { await new Promise((r) => setTimeout(r, 300)); process.kill(process.pid, "SIGKILL"); });
```

pytest, added to `py/tests/test_m1.py`:

```python
import os, signal, time


def test_dies():
    time.sleep(0.3)
    os.kill(os.getpid(), signal.SIGKILL)
```

`squeal.config.json` has `"baseline": { "onStart": "lookup-only" }`. All three files are one run.

### The commands

```
MODE=kill node in/die.mjs beta /home/user/beta vitest results/die-b-vitest-kill.json
MODE=kill node in/die.mjs stable /home/user/stable/plugins/claude-code vitest results/die-s-vitest-kill.json
```

The same with `jest` and `pytest`. In the project the script calls the SessionStart hook, `squeal start`, `squeal run --all --wait 25000`, and 15 s later `squeal status`. One run each (`verified by experiment`).

### The text

`squeal run --all` on beta.99, exit 3, for all three runners the same but for the ID:

```
Checkpoint 2b469c9d-8824-4a0a-af0f-fd1a5e959365 has no verdict: checkpoint ended abandoned
Checkpoint 2b469c9d-8824-4a0a-af0f-fd1a5e959365 started at revision 0: 3 test files to run, 0 already current
```

`squeal status` on beta.99, below `Outstanding:`

| Runner | Text |
| --- | --- |
| Vitest | `3 test files never run at their inputs, nothing queued them (the baseline is lookup-only): test/m0.test.js, test/m1.test.js, test/m2.test.js; ``squeal retry test/m0.test.js test/m1.test.js test/m2.test.js`` runs each once` |
| Jest | `2 test files never run at their inputs, nothing queued them (the baseline is lookup-only): jest: test/m1.test.js, jest: test/m2.test.js; ``squeal retry test/m1.test.js test/m2.test.js`` runs each once` |
| pytest | `3 test files never run at their inputs, nothing queued them (the baseline is lookup-only): py: py/tests/test_m0.py, py: py/tests/test_m1.py, py: py/tests/test_m2.py; ``squeal retry py/tests/test_m0.py py/tests/test_m1.py py/tests/test_m2.py`` runs each once` |

(The doubled backticks are single ones in the output.)

`squeal run --all` on stable, exit 3. pytest:

```
Checkpoint e495ded9-85e4-4da8-9098-3a6b24cb0946 has no verdict: it was abandoned before every test file had a result (a newer request replaced it, a test file's inputs never held still, a tier crashed or timed out, or the daemon stopped). Without a result: 2 test files, listed below; the first: py: py/tests/test_m1.py: no result: pytest: pytest ended without a complete report for py/tests/test_m1.py, py/tests/test_m2.py (signal SIGKILL)
Checkpoint e495ded9-85e4-4da8-9098-3a6b24cb0946 started at revision 0: 3 test files to run, 0 already current
```

After these lines stable prints the whole status. For Vitest and Jest the first line is the same up to "Without a result:", then `3 test files` or `2 test files`, and after `no result: ` the first 300 or so characters of the reason below, cut with `...`.

`squeal status` on stable, below `Outstanding:`

pytest:

```
  2 test files without a result: pytest: pytest ended without a complete report for py/tests/test_m1.py, py/tests/test_m2.py (signal SIGKILL): py: py/tests/test_m1.py, py: py/tests/test_m2.py; `squeal retry py/tests/test_m1.py py/tests/test_m2.py` runs each once
```

Jest:

```
  2 test files without a result: jest: jest ended without a result for test/m1.test.js, test/m2.test.js (signal SIGKILL: squeal: warm jest worker 62348 ended its batch abnormally | (node:62348) ExperimentalWarning: localStorage is not available because --localstorage-file was not provided. | (Use `node --trace-warnings ...` to show where the warning was created)): jest: test/m1.test.js, jest: test/m2.test.js; `squeal retry test/m1.test.js test/m2.test.js` runs each once
```

Vitest:

```
  3 test files without a result: vitest: unhandled error outside any test file: Error: [vitest-pool]: Worker forks emitted error.
    at EventEmitter.onTaskError (node_modules/vitest/dist/chunks/index.DpLw24bj.js:11532:21)
    at EventEmitter.emit (node:events:514:20)
    at ChildProcess.emitUnexpectedExit (node_modules/vitest/dist/chunks/index.DpLw24bj.js:11007:22)
    at ChildProcess.emit (node:events:514:20)
    at ChildProcess._handle.onexit (node:internal/child_process:323:12)
Caused by: Error: Worker exited unexpectedly with signal SIGKILL during started state while running test file test/m1.test.js
    at ChildProcess.emitUnexpectedExit (node_modules/vitest/dist/chunks/index.DpLw24bj.js:11005:33)
    at ChildProcess.emit (node:events:514:20)
    at ChildProcess._handle.onexit (node:internal/child_process:323:12): test/m0.test.js, test/m1.test.js, test/m2.test.js; `squeal retry test/m0.test.js test/m1.test.js test/m2.test.js` runs each once
```

### The store

| Version, runner | `runs.end_state` (one row, `test_files` holds all three) | Entries in `meta`, `unknown-files:<worktree>` |
| --- | --- | --- |
| beta.99 Vitest | `crashed` | no such record |
| beta.99 Jest | `completed` | no such record |
| beta.99 pytest | `crashed` | no such record |
| stable Vitest | `crashed` | has the reason |
| stable Jest | `completed` | has the reason |
| stable pytest | `completed` | has the reason |

So `end_state` alone cannot tell it: with Jest the run `completed` and two of its files have no result. The runs row of beta.99 with Vitest, without its ID, log folder and times:

```
{"revision":0,"test_files":"[{\"project\":\"\",\"path\":\"test/m0.test.js\"},{\"project\":\"\",\"path\":\"test/m1.test.js\"},{\"project\":\"\",\"path\":\"test/m2.test.js\"}]","end_state":"crashed","checkpoint_id":"2b469c9d-8824-4a0a-af0f-fd1a5e959365"}
```

An entry of stable (pytest):

```
{"testFile":{"project":"py","path":"py/tests/test_m1.py"},"key":"cab5e922...","reason":"pytest: pytest ended without a complete report for py/tests/test_m1.py, py/tests/test_m2.py (signal SIGKILL)","ran":false,"samples":[],"notRun":null,"revision":0,"at":1798215891485}
```

Stable also writes the same reason to `meta`, `unknown-runs`; on beta.99 that record is absent too.

### Where the text is made

Paths under `rust/crates/`, on beta.99 (`read in source code`).

1. `squeal-text/src/work/next_step.rs` 151 makes the short line, "never run at {its} inputs". `squeal-states/src/unknown.rs` 197 to 203 gives it the cause `never-run`, with the text "never run at this key", which `status --full` prints per file. `squeal-sections/src/unknown.rs` 266 to 273 is a second copy of that code.
2. Both first ask the record: `of_counted` in `squeal-states/src/unknown.rs` reads `unknown-files:` (line 241) and takes its `reason` when the entry's key is the file's key. These readers look right. They find nothing.
3. No line writes that record. `grep -rn 'unknown-files' --include=*.rs squeal-*/src` finds four reads (`squeal-states`, `squeal-sections`, two in `squeal-cli`: `retry/evidence.rs` 131 and `remote/outage_store.rs` 101) and comments. The missing record in all three beta stores agrees. **Proven.**
4. The other record, `unknown-runs`, is written in `squeal-daemon/src/results/remote.rs` 67, only when the pending run has a `notRun`. `pending_not_run` (`squeal-engine/src/assembly/run.rs` 47) answers only for a run sent to another machine. `squeal-engine/src/outcomes/mod.rs` 288 also gives a file an unknown state only for such an outage. A crash here passes neither.
5. The reason itself is there when the run ends: `ResultBatch.failure` (`outcomes/mod.rs` 313) holds it. For pytest it is the text stable prints without the leading `pytest: `.
6. `run --all`: `squeal-cli/src/run/live/checkpoint.rs` 120 makes "checkpoint ended {end}" and names no file. Stable's text is in `src/cli/run.ts` 204.

In stable the writer is `src/core/scheduler/unknown-files.ts`, called from `src/core/scheduler/ledger.ts`.

### Beside it

- **A time limit** gives the same false text. pytest with a test that never ends, `runner.timeoutMs` 12000: beta.99 says `1 test file never run at its inputs, nothing queued it (the baseline is lookup-only): py: py/tests/test_m1.py`, and the store has two runs of that file with `end_state: timed-out`. Stable says `1 test file timed out after 12 s; Squeal does not run it again at these inputs by itself: py: py/tests/test_m1.py; ``squeal retry py/tests/test_m1.py`` runs it once`.
- **node:test** is not affected by the killed process: both versions report `test/m1.test.js` as failed and keep the other two files. A time limit with node:test, Vitest and Jest was not run.
- On `cez/60735288-runners-734` the pytest text is the same. Vitest and Jest were not run there.

**A red test, in words:** a run of three files ends with a failure text and a report that lacks two of them. After it is saved, status names those two as "without a result" with that text, and none as "never run". The same for a run that passed its time limit. A new edit to such a file, or a passing run, removes the entry.
