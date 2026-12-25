# Causes of the pytest and Jest faults (731, 732, 736, 737)

Status: **first part**, section 737 only; the rest follows. Published beta.99 (`b3ed3eee35`) against stable 0.1.812 (`ace84ed8f3`), 2026-12-25, one boat.dev sandbox. No product code was changed.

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
