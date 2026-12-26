PASS 37e352f42b72d0a8fecee9f98e1185b2665c752a

FAIL 4e8f6f3e69de109916eb24ef8c83b471d7b6fba2 (row 713 only)

PASS 6ab5dcce714ca98f9b96ac9016cd713054a1147f (rows 725 and 714, its six commits on 8146073be5)

# Joint review of beta.118, beta.119 and rows 713, 725 and 714

A Claude Opus reviewer wrote this, who wrote none of the code.

| verdict | commit | from | what is in it |
| --- | --- | --- | --- |
| PASS | `37e352f42b` | `e41074d218` | beta.118 and 119: rows 699, 702, 691, 692, `3b256c919d`, 718 |
| FAIL | `4e8f6f3e69` | `37e352f42b` | row 713. Its row 725 is fine |
| PASS | `6ab5dcce71` | `8146073be5` | rows 725 and 714, six commits. Row 713 is not in it |

`37e352f42b` can go to main alone. Its adapter and plugin files are the same as in `4e8f6f3e69`, which changes Rust files only.

I ran rows 725 and 714 at `7ca02ef27b`. Its six commits are equal to those of `6ab5dcce71` (`git range-diff`, all six equal). `7ca02ef27b` has row 768 below them and does not have row 767. I did not review 768 and 767, and I did not run `6ab5dcce71` itself.

## Row 713: two blocking faults

### 1. A folder that a running test makes again keeps Squeal from starting

- When: the folder with the runtime files is deleted in the middle of a run, and a program of that run still has its temporary folder in there. Vitest then makes the path again, with the normal mode (0755 or 0775).
- What the user sees: each `squeal start` ends with 1 and "unsafe clone layout". Tool calls are silent. Only a new session start says that Squeal does not run. It stays so until a person deletes the folder.
- Without `XDG_RUNTIME_DIR`, `/tmp/squeal-<uid>` deleted 0.2 to 1.5 s after an edit: 4 of 7 tries.
- With `XDG_RUNTIME_DIR`, that folder itself deleted 0.2 to 1.5 s after an edit, umask 022 or 002: 8 of 8. At rest, 2 s later or with umask 077 it heals.
- Only `<runtime>/squeal` or the owner's folder deleted: it heals.
- Beta.115 does not come back either. Stable 0.1.812 sets the folder back to 0700 and has right results.
- Smallest step: the rule of the stable, `repairablePrivateDir` in `src/core/daemon/paths.ts`: a real folder of this user gets 0700 again when nobody else can write in it. The group may have the write bit when it is the user's own primary group, which umask 002 needs.

### 2. A daemon that starts while the runtime folder is missing cannot be reached later

- When: `XDG_RUNTIME_DIR` points to a folder that is gone. The daemon then puts its socket below `/tmp/squeal-<uid>`. Then the folder is there again.
- What the user sees: tool calls take 1.80 s and say nothing. `squeal start` takes 30 s and ends with 1, "pid N holds the lock". `stop` does not reach the daemon either, so it stays until it is killed. Results are still recorded, and nobody is told.
- Beta.115 does the same. The stable makes the missing folder itself.
- Smallest step: make the missing folder as the stable does, or look for the living daemon at the place where it registered.

### What works at `4e8f6f3e69`

- Socket, owner's folder, temporary folders, their contents, both: Squeal was back after 0.8 to 16 s, with the next call or start. Four seeds with Vitest and node:test, at rest and in the middle of runs, with a session that calls tools all the time. No false failure was told or saved. Beta.115 was not back after 100 s once the owner's folder was gone.
- The daemon and the files of a neighbour clone were not touched when only the folders of this clone were deleted.
- Two rollbacks to 0.1.812 and forward on one store, with deletions between: right at each step, store intact.
- `lost_temp` in `squeal-engine`: 2 passed on Node 26.13.0 and 22.19.0.

## What I ran on `37e352f42b`

On two test machines of my own (8 vCPU each), with real repositories, Vitest 5.0.3 and node:test. The hash of `/proc/<daemon pid>/exe` was read in each run.

| build | sha256 of the running daemon |
| --- | --- |
| `37e352f42b` | `02a88e0e800a90d7...` |
| `4e8f6f3e69` | `da379a839baefe44...` |
| `7ca02ef27b` (rows 725 and 714) | `e09c83711491cdb1...` |
| `e41074d218` | `e65b7fc94eb5e863...` |
| beta.115, the package from CI | `d04b841723fd9157...` |

### Row 718

The project's own Vitest was the judge after each step.

| check | result |
| --- | --- |
| 28 cases (tsconfig targets, `extends`, `rootDirs`, module suffixes, aliases, extensions, resolving plugins, chains, two projects), new file in the open worktree | 27 right. Wrong: `plugin-server` (note 1) |
| the same 28 in a second worktree that takes results over | 28 right |
| the same 28 after an upgrade from beta.115 with its wrong passes on record | 28 right at rest and after `run --all`. Some old wrong passes are told for a short time after the start |
| random rounds that add, delete, rename and edit files, 6 seeds | 126 rounds, 3,240 answers: 1 wrong look (note 2), and in 3 seeds one or two files without a result (note 3) |
| the same on `4e8f6f3e69` (same adapter), 4 other seeds | 160 rounds, 4,032 answers, none wrong |
| beta.115, for comparison | 2 seeds, 50 rounds: 28 wrong looks |
| random rounds on beta.115, then the upgrade to `37e352f42b`, 5 seeds | no wrong result told after it; the files of note 3 stay without one |

Touched tests (`ci-record`, `longer-extensions` and `taken-over` of `test/runners/vitest/`, and `test/keys/validity`): 12 files, 97 passed on Node 26.13.0 and on 22.19.0.

### Hooks: rows 699, 702, 691, 692

Two sessions in one worktree and one in another, edits, new tests and changed settings at any moment, each Git call 0 to 3 s, hooks of all kinds. Each message was compared with the files from before the hook to after it.

| build | runs | hook calls | told what the files denied | told twice | longest hook |
| --- | --- | --- | --- | --- | --- |
| `37e352f42b` | 6 node:test, 4 Vitest | 1,779 | 0 | 0 | 1.81 s |
| beta.115, same seeds | 4 node:test, 2 Vitest | 1,036 | 0 | 0 | 1.81 s |

- With quick Git each owed failure and fix came with the next tool call, 44 of 44 times on `37e352f42b`.
- With slow Git it came with the next call 28 of 33 times. In the other 5 a fix was not told (note 4). Beta.115: 19 of 22, and 3 not told.
- One edit at rest, Git at 0.3, 1, 2 and 3 s for each call: told after about 2.2 to 3.6, 8 to 10, 16 to 19 and 25 to 28 s, the same on beta.115.
- A failure and its fix together with a new test, other settings, another file or other failures, in both worktrees, Git at 0.3 and 1 s: 11 beds, all told with the first or second call after the record, as on beta.115.
- `test_news` in `squeal-daemon` (43) and all tests of `squeal-states`: passed.

### Rollback

Stable 0.1.812, new build, stable, new, stable, new, on one store with edits at each step: 3 of 3 seeds right, told right, store intact.

### The start test that failed in the CI of beta.119

`daemon::native_hooks_share_detached_clone` was red once on Linux x64 at `62c9d5c83d` (`37e352f42b` with its version): the first SessionStart was empty. I ran it by turns on `39de67a7df` (the code of beta.118) and `37e352f42b`:

| setting | `39de67a7df`, failed | `37e352f42b`, failed |
| --- | --- | --- |
| alone | 0 of 40 | 0 of 40 |
| one CPU | 0 of 40 | 0 of 40 |
| two CPUs | 0 of 40 | 0 of 40 |
| 8 copies at once on 1 or 2 CPUs | 75 of 432, of these 29 with the empty first start | 68 of 432, of these 26 with the empty first start |

It is a slow first start on a crowded machine, the same on both. A start hook that has 0.15 s left hands its request to the daemon, which is still starting, and ends without a word. No Rust code on the start path differs between the two.

## Rows 725 and 714

**725.** No product code calls the fact tables: `mod facts` is marked as dead code, and a search finds no caller outside its own tests. The change of `host/routed/tests.rs` is a test.

**714, by reading.** The copy of the stable's proofs runs in jobs of 8 files, with a note of what is owed. No engine of the worktree exists before the copy ends. Each file is checked against the rows of its own job, and a file that has a proof is left alone. The second part reads the code rows beside the first registration. That thread writes nothing, and nobody waits for it.

**714, run at `7ca02ef27b`.** Stores of stable 0.1.812 with 240 and 400 test files. The daemon was killed 1 to 3 times in the middle of the copy, with 0 to 144 files copied:

| after the stable | rounds | result |
| --- | --- | --- |
| the new build, not killed | 6 | right after 1 s, no test runs again |
| killed, then the new build goes on | 6 | right, all proofs there, the note gone. All tests run again (note 7) |
| killed, the stable works on the store with edits, then the new build | 2 | right, all tests run again |
| killed, `37e352f42b` works on it with edits, then the new build | 6 | right, only the 2 to 4 edited files run |

- In 4 more rounds of the third kind, with umask 002, the new build stayed silent. That is row 770 (note 6), not this copy.
- `PRAGMA integrity_check` said `ok` each time.
- Stable, new, stable, new, stable, new on one store: 2 of 2 seeds right and told right.
- The hook test from above: 2 node:test seeds without a fault. One Vitest seed had the untold fix of note 4.
- Not measured: the time of the first message with a cold disk cache, the reason for this row. My stores are small.

## CI, by job

- Beta.119, `62c9d5c83d`: `CI`, `Private material` and `Rust release bundles` green. `Rust parity` green in all jobs. `Rust`: Linux arm64 green, Linux x64 red with the one test above, macOS still ran.
- Beta.118, `07468acbdd`: all green but `Cargo (macos-26)`, 8 tests. Four are in the list of `cursor-117.md`. The other four are `owners_polling_every_25_ms_cost_no_rounds_between_rechecks`, `a_socket_is_typescripts_read_error_and_the_defaults`, `stdout_eof_before_exit_still_drains_bounded_diagnostic` and `eof_without_exit_is_not_enough`. Not looked into, so CI does not prove macOS.

## Notes

1 to 6 and 8 are older than this range.

1. **`plugin-server`.** A plugin reads a data file that it does not declare. An edit of that file keeps the old pass while Vitest stays open. Beta.115 and the stable do the same. A restart heals it.
2. **An import inside a virtual module of a plugin.** Row 718 asks an import again only when the importing file is a real one. In one of 126 random rounds a new file below an alias kept an old pass that way (`virtual:hub`). The same thing as a single case ended right on `37e352f42b`. Beta.115 stays wrong, also after a restart, so this is better than before. Worth a row: keep the question for virtual importers too.
3. **A test file without a result, for good.** With an alias to a file that does not exist, or a virtual module that imports it, some files end as "no result: inputs changed during 4 runs in a row", also at rest, and `run --all` leaves them out. Beta.115 and `e41074d218` do the same on the same seeds. Nothing false is told, but the reason is wrong: no input changed. Worth a row.
4. **A fix that is not told while Git stays slow.** 5 of 33 times on `37e352f42b`, 3 of 22 on beta.115, three of them on the same seed and test. The result on record is right and `status` shows it. A session hears the old failure until Git is quick again. I did not find the trigger; the single cases above are right.
5. **Very slow Git (0.6 to 3 s for each call), edits all the time.** Results can need more than 80 s after the last edit. They are right 0 to 4 s after Git is quick again. Beta.115 does the same.
6. **Silent hooks after the change from the stable** (rows 769 and 770; beta.115 has both).
   - 769: the stable's daemon is still alive. Session start and tool calls of the new build say nothing, also in a new session and after `squeal start`. Two daemons live side by side. No healing in 40 s. After `squeal stop` the next session start speaks.
   - 770: the stable was stopped with `squeal stop` and the umask is 002. Hooks say nothing and an edit is not tested until `squeal start`. With umask 022 it works.
   - I placed the builds by hand and did not run `install.sh`.
7. **A kill of the daemon makes tests run again.** After a kill in the middle of the copy of row 714 all tests ran again, although the proofs were complete in the end. `37e352f42b`, killed right after its copy, also ran 100 of 240 again. It costs time once; no result is wrong.
8. **Old wrong passes that the upgrade does not heal, also not with `run --all`:** a file in `public/`, a file that is read with `require`, an edited package in `node_modules` (also a nested one), a broken or shown package manifest. Live, a pass stays old after an edit of a `tsconfig.json` that Vitest has read, and after a new file that Git ignores. I checked three of the live ones on beta.115 and on the stable: both do it too.

## Not tested

- macOS and arm64, a real agent, other harnesses, Jest, pytest, containers, runs on another machine, very large repositories.
- `install.sh` and its `--rollback`.
- The full suites. They are read from CI.
- The merged line with rows 767 and 768. The daemon tests of `boundary` on my machines: many failed beside two running builds, and I stopped them, so they are read from CI.
