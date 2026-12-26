PASS ddb1c5ad5c0dec1d0cf985df2c0d46233128395d (runs only; `4b890181b4..ddb1c5ad5c`)

# Row 032-926: the runs that decide

Base `4b890181b4`, head `ddb1c5ad5c`, stable 0.1.812. Release builds, real hook programs, one project copy per build and harness, 8 virtual CPUs (AMD EPYC). Every message that calls a result current was compared with a plain Vitest run on the files as they were when the hook answered.

## What must hold (written before the author's texts)

1. A message without doubt is true for the files on disk when the hook answers, but for the last moment that no reader can close.
2. That moment is not longer than on the base.
3. No failure and no fix is lost, and none is told twice more often than on the base.
4. A real change of the project's environment is still seen, also one of order only.
5. No hook runs over its limit where the base does not.

## (a) Wrong "current"

The disk changed from 50 ms before the hook started until it answered: save, rename over, `git checkout`, config, new import, a file that takes an import's place, deleted file; failures and fixes; about a third with a second session that made the change and asked too.

| | tries | changed before the answer | wrong "current" | of them, change 15 ms or more before the answer | lost |
|---|---|---|---|---|---|
| tool call and Stop, base | 615 | 501 | 11 | 1 (18 ms) | 0 |
| tool call and Stop, head | 628 | 529 | 9 | 1 (15 ms) | 0 |
| shell command after a closed edit, base | 320 | 217 | 4 | 0 | 0 |
| shell command after a closed edit, head | 318 | 250 | 24 | 0 | 0 |

- **In the row's own case the head gives more wrong messages than the base: 24 against 4.** All 24 are a fix told as current, 0 to 14 ms after the disk changed again; in all 24 a later hook told the failure.
- The open moment did not grow. Earlier than 15 ms before the answer the head missed none of 220 changes in that case, and the base none of 198. Within the last 15 ms the head called the old result current for 24 of 30 changes, on Claude Code (11 of 15) and Codex (13 of 15). Codex on the base did the same, 4 of 4.
- Claude Code on the base had 0 of 15 there only because it marks every fix after a shell command "not confirmed", also the right ones (53 of 53).
- I count this as a PASS because the comparison ends before the answer is written, and no build can see a change after it. Read strictly, the brief's "a wrong current is a blocker" would fail both builds. Stable's moment is longer: in a short trial it called results current up to 166 ms after the change.
- The same outcome told twice in a row: head 0, base 1.

**Order of imports.** It can change what a test does. Two side-effect imports were swapped in a test file, a source file, a setup file and the config, and two setup files in a list that the config imports: base, head and stable told all five failures and all five fixes, as plain Vitest gave them. (A) sorts only the list of files. The content hash of each file and the order of the imports inside it are still compared, and so is the resolved config. So (A) hides none of these swaps.

## (c) "Not confirmed" beside a right result

Project of 2,000 test files, Claude Code.

| news told with doubt | base | head | stable |
|---|---|---|---|
| failures, shell command or Stop next | 0 of 24 | 0 of 24 | 0 of 24 |
| fixes, the same | 0 of 24 | 0 of 24 | 0 of 24 |
| failures, a read and then a shell command | 0 of 24 | 0 of 24 | 0 of 24 |
| **fixes, a read and then a shell command** | **24 of 24** | **0 of 24** | 0 of 24 |

- 6 failures and 6 fixes of the first two rows came right after a daemon start; none had doubt.
- None was lost or told twice.
- Beside an edit made 5 to 120 ms before the hook, both builds still say "not confirmed" (head 25 of 25, base 28 of 29). The row does not change that.

## (b) Time, by the way

| 2,000 test files | tool hook median / worst | Stop median / worst | hooks that used their whole 1.8 s |
|---|---|---|---|
| 8 CPUs, base | 19 / 364 ms | 504 / 1,808 ms | 24 of 71 Stops |
| 8 CPUs, head | 18 / 234 ms | 509 / 1,807 ms | 25 of 69 Stops |
| 8 CPUs, stable | 98 / 289 ms | 158 / 297 ms | 0 of 71 |
| 2 CPUs, base | 24 / 451 ms | 573 / 1,808 ms | 18 of 95 Stops |
| 2 CPUs, head | 25 / 332 ms | 618 / 1,813 ms | 14 of 97 Stops |

The long Stops are on the base as well, so they are not from this row; stable has none.

## Found beside it, on base and head alike

2,000 test files, 2 CPUs, an edit of another file every 0.4 s: 10 of 28 news on the base and 7 of 30 on the head did not come within 25 s. Stable told all 36 within 1.4 s. This is row 032-998.

## Not tested

- Races with a slow comparison: only 6 tries on 2,000 files in the row's own case, and 72 in another with 600 files. The wait of up to 1.2 s was not forced.
- A race right after a daemon start.
- A slow disk, and the hook times of Codex on 2,000 files.
- Edits by a program other than an agent or git, macOS, pytest and Jest.
- Stable in the full race: 22 tries only, and none in the row's own case.
