# Row 032-981: what must hold after the two repairs

## Row 032-981, part one: what must hold

Head e2e6ad7fd7 on cez/60735288-speed-pytest, base 57765c695f, seven commits.
Paths are below rust/crates/squeal-engine/src/assembly.

### 1. When a pytest listing may stand after a run

All of these, in this order (`can_verify_tier`, `verify_tier` in complete.rs, `can_ask_producers` in confirm.rs):

1. The listing is published and whole: not a first part, not of a sleeping daemon.
2. Nothing was withdrawn since the listing began. `Inventory.withdrawals` equals the engine's count, and the index is fresh.
3. No edit waits: no changed path, no invalidation, no withdrawal that is due.
4. Every runner of the worktree is here and alive. A failed runner may be there, a container or another machine may not.
5. The run had the environment that is published (`selected`), and its keys are the published ones (`stood`).
6. The published producer, asked again on a thread of its own, says plainly "as listed" (`producers_stand`).
7. After that answer one whole look at the disk finds no edit. The order matters: first the producer, then the disk.

### 2. What lists again

- Any edit, a new, renamed or removed test file, a changed conftest.py, pytest.ini or pyproject.toml, a changed value of the environment or the settings.
- An install that the answer of the producer sees.
- "No", an error, or no answer in time. Doubt is never a yes.
- New files that the run read and its key did not hold.
- A linked folder that moved.
- Every run in a container or on another machine, as before.

Known and unchanged: an install that ends after the producer answered does not refuse the run, which had the packages from before. The next question of a hook finds it. Test: the case `Install` with `HookAsks` in tests/assembly/pytest_stands.rs.

### 3. When a listing takes over work from the one before

- The import walk of pytest is kept only at the same count of withdrawals and with a current environment.
- Python is asked for its version again only if its program changed (host/python.rs).

### 4. What the Jest repair may keep

An edit cuts the runs of the files it affects. Only a second look at a new failure may end instead (`looks_and_ends_soon` in run/flight.rs, `may_end` in drive.rs), and only if all of this holds:

- Jest here, not in a container or on another machine (`cut_ends_worker`).
- Every file of the run is a second look, and no restart is due.
- It should end within 1 s, or is at most 1 s past its last time. After that it is cut.

What it keeps is the worker process, never the result: its files stay barred, so its report is not accepted for the new key. The edit gets its own run after it.

### 5. Where the tests are

- tests/assembly/pytest_stands.rs: eight kinds of change at four moments, and how often a listing is made.
- tests/assembly/jest_looks.rs: a repair, a second break and a repair that is taken back, during the second look.
- src/assembly/host/facts/tests: listed.rs, runs.rs.

### 6. Not tested

macOS, large projects, containers, Jest with coverage on a large project.

## Row 032-981, part two: the bell of a busy owner. What must hold

Head 6b18f530ca on cez/60735288-speed-pytest, four commits on top of part one (e2e6ad7fd7):

- 4df27231e9 tests only: what holds between the writes of an edit. Green on the code before the change too.
- ad52d09981 the change: a write or a runner's answer ends the owner's pause.
- 0e1c5f5437 tests only: a renamed function of the standard library.
- 6b18f530ca tests only: a dying runner rings as well, private rights for a test folder.

Paths are below rust/crates.

### What changed

The owner of a worktree runs steps in a loop. While a write or an answer was open, it slept 5 ms and looked again. An edit has about ten such waits. Now it sleeps on the bell it already had for its long rest (squeal-daemon/src/bell.rs), for the same time at most. The store's writer rang that bell before. New is that these ring too: an answer of a JS session (Vitest, Jest, node:test), of a native worker (pytest, a command, a container), and of the question to a producer.

The change moves when the owner looks. It does not change what a step may do.

### 1. No wake-up is lost

- Whoever rings has put the change in place first: the answer is sent, then the ring comes (Pending::reply in squeal-wire/src/client/pump.rs, Answer::send in squeal-engine/src/assembly/host/worker.rs, tx.send before ring() in host/admission.rs).
- The bell keeps a ring. One from before the sleep ends it at once. The sleeper marks itself asleep, then looks at the ring and at the mailbox, then sleeps (Sleeper::sleep). So a ring between the check and the sleep is heard.
- The ring is cleared after the sleep and before the step (Mailbox::next in squeal-daemon/src/registration/handle/mailbox.rs). A ring during the step stays for the next sleep.
- The timer stays below it. A ring that never comes costs at most the old wait, 5 ms while busy and 25 ms otherwise.

### 2. No busy loop

- Only an answer, the end of a runner host, a write that ended and what rang before can ring. The events of a run do not. One ring gives at most one extra step.
- Measured, see section 6.

### 3. What a run may start on

- A run starts only after the write of its keys is acknowledged, however often the owner wakes meanwhile.
- An owner that dies right after any of the four writes of an edit (three before the run, one after it) loses nothing: the next owner finds the edit, runs it, and never shows the pass from before it as current.

### 4. What keeps only the timer

A lane on another machine, the events of a run, a deadline, and the moment a run is cut or stopped. The answer that ends a cut run rings like every other. The end of a runner rings since this change, and its descriptor still ends a rest as before.

### 5. Tests

- squeal-daemon/tests/registration/rests.rs
  - a_ring_ends_the_pause_of_a_busy_owner_wherever_it_comes: 5,000 rings from another thread against pauses of 20 s.
  - writes_and_answers_end_the_pauses_of_an_edit: at least 6 pauses of an edit end by a ring. With a deaf bell the timer alone still finishes the edit.
  - the_death_of_a_runner_ends_the_sleep: by descriptor and ring, by descriptor alone, by neither.
- squeal-daemon/tests/registration/edit_writes.rs
  - no_run_starts_before_its_keys_are_saved: the writer is held at the revision, then at the inventory, and the owner is woken 60 times.
  - an_owner_that_dies_between_the_writes_of_an_edit_loses_nothing: once after each of the four writes.
- squeal-wire/src/client/tests.rs, each_answer_and_the_end_ring_once_they_can_be_taken.

The 5,000 rings do not hit the moment between the check and the sleep on purpose. That it is covered rests on their number and on the order in Sleeper::sleep.
The owner's death is made after a write was acknowledged, not in the middle of one.

### 6. Figures

GitHub run 52034663019: three rounds, medians in ms, before / now / stable.

| | with a pause | without |
|---|---|---|
| Vitest | 473 / 436 / 422 | 520 / 486 / 425 |
| node:test | 355 / 340 / 408 | 379 / 342 / 394 |
| Jest | 499 / 461 / 437 | 516 / 481 / 450 |
| pytest | 428 / 394 / 365 | 447 / 395 / 371 |

Owner wake-ups for 20 edits in one worktree, before > now: Vitest 3982 > 3644, node:test 2760 > 3554, Jest 2795 > 2780, pytest 2838 > 3437. Processor time of the whole daemon for them: the same or up to 3 percent less. One idle minute: 92 > 92. With three worktrees the wake-ups move by -6 to +11 percent and the processor time by at most 2 percent.

### 7. Checks

- rust-parity.yml on 6b18f530ca: run 52034856886, green, 14 jobs. It runs only the tests that need Node, so the first test of section 5 and the last one are not in it.
- a_ring_ends_the_pause: green in run 52034857994. each_answer_and_the_end: green in run 52034176665, on ad52d09981 (squeal-wire has not changed since).
- rust.yml on 6b18f530ca, run 52040524657: Linux and Linux ARM green, 4,419 tests on each. macOS stopped in clippy at an unused constant of tests/assembly/memory.rs that the base has too, so no macOS test ran there. The merge 76bf01c692 has it fixed; its run is 52041153244.

Not tested: containers (they get the ring too, but no figure of them exists), large projects, lanes on another machine (they do not ring), the TypeScript suites. Speed on macOS is not measured.
