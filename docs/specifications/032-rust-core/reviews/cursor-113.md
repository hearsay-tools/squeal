PASS a25bbd8c8f143b6b88b58a8f3c5304e5d3649e17

# Joint review of beta.105 to beta.113

Range: `ce8056ac51` (beta.104) to `a25bbd8c8f` (beta.113), all code outside `docs/`. The code of 113 was read and run at `c3ab9e726e`. The stamped commit differs from it by version strings only (43 files, 69 lines, checked by diff), as `f995cc2f1d` (112) does from `597244572c`.

The review looked for four things: a wrong test result; a failure or a fix that is not told, told twice or told to the wrong session; damage to files, store or computer; an upgrade or rollback that breaks. In the range: no blocking fault. Two faults were shown and stay outside the verdict. One is older than the range (F1). One is the same in the stable (F2). @6524 agreed to both.

## Findings outside the verdict

### F1. After one crash the daemon of a clone does not start again (older than the range, proven, row 711)

- Where: `rust/crates/squeal-daemon/src/service/temp.rs:40` and `registration/temp.rs:98`. Neither changed in the range. Beta.104 does it as well. Stable 0.1.812 does not (7 of 7 starts fine).
- What happens: the daemon is killed during a Vitest run. The next start clears the old registration folder. The orphaned runner still lives and makes the folder again with the normal mode, 775 or 755. The start after that wants exactly 0700, and the daemon ends with an error. So does every later start.
- How to see it: a Vitest repository with coverage on (the default). Edit a source, 0.4 s later `kill -9` the daemon, `squeal start`, let it settle, `squeal stop` in each worktree, `squeal start`. First try on beta.104 and on 113.
- Output: `no daemon could be reached or started for <root>: daemon exited before ready: exit status: 1`. The daemon itself says `need canonical private registration temp parent`. SessionStart exits 0 and says nothing, so the agent is not told that it has no Squeal.
- Way out: `chmod 700` on the folder, or clear the runtime folder.
- Fix for one worker: a leftover folder of the same user in the private parent never stops a start. Clear it, or leave it and go on. A start that fails is told at SessionStart.

### F2. A failure from a computed Python import stays after the repair (row 740, parity with the stable, proven, row 712)

- A new pytest file loads a source through a computed import, `importlib.import_module("lib." + name)`. That source does not load at that moment: a syntax error, an error while it loads, or no file. The run fails and is saved as `fail, current`. The source that failed is not among the reads of the run, so it is not in the key.
- After the repair nothing runs again. The runner passes, Squeal keeps `fail, current`, and the fix is never told. `status --wait <source>` says `no test file's closure holds lib/za.py`. This lasts until something else that the test reads changes, or until `squeal retry`.
- Shown: 4 of 4 forms on 113 and 4 of 4 on stable 0.1.812. Beta.104 gives no result for such a file (`unknown`). Random run A met it once.
- The reverse, a test that catches the error and passes, is the limit that `tests/assembly/proof/computed.rs` already names. The lasting failure is not named there.
- Possible fix: take the file of the error, or the missing module, into the reads of the failed run.

## What I ran

All of it ran on two sandboxes of my own (8 vCPU each), in real repositories with Vitest 5.0.3, node:test and pytest 8.3.4, on Node 24. The hash of `/proc/<daemon pid>/exe` was compared at the start and the end of each run.

| build | sha256 of `bin/squeal` |
| --- | --- |
| 113, my release build of `c3ab9e726e` | `2671ab33a254...` |
| 113, the package from CI for `a25bbd8c8f` | `66854ec5fe25...` |
| 104, published | `c5720dfcfa1b...` |

### A. Random rounds: 807 judged, required 150

Two worktrees and two sessions per bed, both worktrees at once. All hooks of a session came from one living process. Titles were unique. The operations: break, fix, taken-back edit, edit during a run, edit without a hook, data file, listed folder, absent file, new, renamed and deleted tests, syntax error, commit, switch to a commit with 12 other sources and back. Another 1 in 5 rounds went straight into the next one.

After each round every test in `squeal status` and in the store was compared with a plain run of the same runner. The last word told of each test was compared with its state, and a repeated PASS counted as a fault.

- 371 rounds with Vitest, node:test and pytest on my build: no fault.
- 372 rounds with Vitest and node:test only on my build: no fault. This second bed is needed. A pytest project in the repository turns off the short save path of row 602 (`confirm.rs:14`).
- 64 rounds on the CI package: one fault, F2.
- About 400 earlier rounds, in which my driver read grouped messages wrongly, are not in these counts. Their comparison of status and runner found no difference either.

### B. Row 602, forced

- **Held save.** 68 cases on a build of the same commit that waits at a named place: before the last look at the disk, after it, before the write, after the write. The marker file proved the wait in each case. During the wait: nothing, break, fix, undo of either, delete and rename of a test and of a source, new `squeal.config.json`, new Vitest config, an installed package that breaks and one that repairs, `kill -9` after a break and after a fix, the same edit in both worktrees. No wrong result, no fix or failure left untold.
- **Other bytes during the run.** 110 cases on the 113 package. A gate inside the test decides when it reads. The run reads other bytes than those at rest, and these are put back before its end, at its end or after it, by a write, a rename or with the old mtime. No result of the other bytes was kept.
- One of these cases, a kill and a new start, led to F1.

### C. Upgrade and rollback

Three chains, each with failures on record and rounds of A after each step (125 rounds on 113): 104, 113, stable, 113; stable, 113, stable, 113; and the first chain with the CI package. After each step the known failures on record equalled the runners, SessionStart named them, and `PRAGMA integrity_check` said `ok`. The old daemon was stopped before each switch, as `install.sh` does. With the old daemon alive, 113 refuses, says so and names the way out.

### Rows 640, 634, 625, 690 (110 and 109)

264 cases: 198 on the package, 66 with the engine held. A fix or a failure is saved and untold. Then something else moves: the source, the source with its old mtime, a rename, a listed folder, a declared file, an absent file, an installed package. The hook follows 0, 50 or 300 ms later (after an edit, after a read, before an edit, prompt, Stop). News that the disk had overtaken was told in some cases. Each time it carried `stale` or `revision N pending`, and with the engine held also `workspace not confirmed`. It was never told as current, and the later state was told once.

### Row 734

- 140 switches of 12 to 24 sources, JavaScript and Python: inside a listing (30 of the rounds on a build that waits there), right after a run ended, and back at once. Every file got its result. No engine was ever seen that waits with work open and nothing running.
- An installed Python package that changes: found after about 30 s on 104, 109 and 113 alike, or with the next edit. The stable needs 23 to 31 s.

### Tests of the coordinator

`cargo test -p squeal-engine -p squeal-scheduler`: 490 passed, 0 failed, 461 ignored (they need Node paths that I did not set).

CI of `a25bbd8c8f`: `CI`, `Rust release bundles` and `Private material` passed. `Rust parity` failed with one test, `project_node::changed_at_inventory_ack_bars_the_report_even_if_restored_before_next_step`. By reading only (plausible): the test waits for an inventory write, and since 602 a run whose reads are all in its walk is saved without a listing, so that write need not come. That is a race in the test. @6524.35 has it. `Rust` still ran on macOS when I looked.

### By reading only

680, 684, 688 (105), 681 (106), 686 (107), 679 (108), the 602 repair `597244572c`, and the join of 734 with 740. No fault found.

## Not tested

- macOS and arm64. A real agent: the hooks were called as Claude Code calls them, with no model behind them. Other harnesses.
- `install.sh` and `install.sh --rollback` themselves. In the range the script changed only in its version strings.
- Jest, containers, runs on another machine, the slow tier, coverage and lint messages, very large repositories.
- The 461 ignored engine tests, and the daemon and CLI suites.
- The busy daemon of row 681 and the missing folder of row 686 under load.

## Notes

- node:test records the modules a test loads, not the files it opens. A changed data file leaves `pass, current` unless it is named in `inputs`. Same in 104 and in the stable. The policy page of the skill says node:test workers are observed (`references/policy.md`, `observe.runtimeInputs`), which misleads.
- By reading (plausible): a source that changes and changes back while the pytest graph is built could stay in the kept graph until the next change. No run showed it.
- A settled daemon with two worktrees used about 1% of one core and 35 to 55 MB.
