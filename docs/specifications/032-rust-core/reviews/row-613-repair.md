PASS d4de61ba0e

# Row 032-613, the repair for a link that goes and comes back: independent review

Range `7c148210cb..d4de61ba0e`, 2 commits. Release builds of `bac2c212ae` (base), `7c148210cb` (before the repair) and `d4de61ba0e` (head) from git's exact trees, after `pnpm run build`, on rented sandboxes (Linux, Node 26.13.0, Vitest 4.1.10). A plain `node --test` or `vitest run` is the judge of every answer.

No blocker. The blocker of `row-613-join.md` is gone, and so is its second form.

## A. The link goes and comes back

**The named cases.** `pr8.py`, `pr3.py`, `pr4.py` in both runners: no old fail on head after the switch back, after a stop and start, after `run --all` and after a second restart. With an outside link the test keeps no result there, as the text promises. My own sequence (link, branch without it, link, restart) shows the old fail in Vitest on `7c148210cb`, for a link to a file and for an import without an extension, and not on head.

**Random histories.** One link in two worktrees that share a store: to folder 1, to folder 2, absent, a real folder 1, a real folder 2. Changes by branch, by hand, with the daemon stopped, and while a run was open; restarts between them; with and without a second outside link in the project. 24 histories per build, the same steps on each. Tests that import (static, through another module, computed, `require`, in a `try`, and for Vitest a folder import):

| Link leads | Runner | Build | Answers | Wrong | No result |
|---|---|---|---:|---:|---:|
| outside | both | base | 1,280 | 88 | 494 |
| outside | both | `7c148210cb` | 1,760 | 9 | 870 |
| outside | both | head | 1,760 | **0** | 890 |
| inside | node:test | base | 800 | 22 | 350 |
| inside | node:test | `7c148210cb` | 800 | 0 | 350 |
| inside | node:test | head | 800 | **0** | 140 |
| inside | Vitest | base | 960 | 162 | 70 |
| inside | Vitest | `7c148210cb` | 960 | 47 | 310 |
| inside | Vitest | head | 960 | 60 | **0** |

- For Vitest with an outside link, base ran only the static, indirect and folder imports: it gives no result at all in a project with the other kinds.
- The 60 wrong ones are row 1005: a link that moves from one inside folder to another, or that goes, is in no key. See the first note.
- Also right on head with an outside link, both runners: a link to a single file, a link that leads through another link, both also by a computed name.
- A real folder that becomes a link inside the project again has its result on head in both runners. `7c148210cb` had none for good.

**No result where base has one.** Two cases, neither from the repair:

- A test that loads through an outside link keeps no result. That is the rule of row 880.
- While a second outside link stays, a test whose link became a real folder has no result until the next restart. `7c148210cb` does the same. After a restart it was right in all the sequences that I repeated.

## B. Packages from outside

npm `file:`, `npm link`, pnpm `link:`, each with node:test and with Vitest, two worktrees. Edited, edited back, one worktree installed with another folder and back, edited while stopped, the link removed from `node_modules`, installed again, the folder swapped. 480 answers on head.

- A static import and a file read from the package: every answer right, each change seen within 4.0 s.
- 4 answers right after a restart were "no result" within the 5 s that I waited; right at the next question. `7c148210cb` does it too.
- **20 wrong, all of one kind:** Vitest, a computed import of the package (`import(['l','ib'].join(''))`). It keeps its pass after an edit. The same on `7c148210cb` (13 in two cases) and on base (7 in one case, beside 14 for the static import and the read). Not from the repair.

## C. Projects without a link to outside

120 Vitest and 30 node:test files, base and head in turn on one store.

| Project | Keys changed | Runs after the update | One file's edit, base / head | All files, base / head |
|---|---:|---:|---|---|
| no link | 0 of 150 | 0 | 0.50 to 0.57 / 0.52 to 0.59 s | 8.0 to 9.4 / 7.9 to 9.2 s |
| npm workspace | 0 of 150 | 0 | 0.54 to 0.64 / 0.52 to 0.65 s | 8.2 to 8.8 / 8.4 to 9.1 s |
| pnpm workspace | 0 of 150 | 0 | 0.58 to 0.64 / 0.58 to 0.69 s | 8.8 to 9.9 / 8.8 to 10.6 s |
| 301 links inside | 0 of 150 | 0 | 0.59 to 0.66 / 0.57 to 0.69 s | 7.6 to 8.0 / 7.4 to 8.2 s |

No run in 20 s without an edit. Two new worktrees took over every result. An edit that breaks a file was found.

## Tests on head

| Target | Result |
|---|---|
| `squeal-engine` `keying`, the ignored ones included | 66 passed |
| `squeal-engine`, all targets, without the ignored ones | all passed |
| `squeal-cli` `run::`, the ignored ones included (`link_away` among them) | 117 passed |
| `squeal-engine` `assembly` `missed_imports`, the ignored ones included | 5 passed, 1 failed |

The one that failed, `an_import_through_a_link_gets_a_result`, expects a saved result for a file outside the project. Row 880 rules that out, so the test is old, not the code. `b69f7cae7a`, the next commit on the branch, changes only this test; with its version 6 of 6 pass on head's code. **It has to land with the repair.**

## Notes, none blocks

- **Row 1005 should follow soon.** The repair gives results where `7c148210cb` was silent. In 30 of the 60 wrong Vitest answers above that build had no result. Base has 162 wrong there, so it is no step back from what is out.
- A node:test file that reads through a link with `readFileSync`, `readdirSync` or `existsSync` keeps old answers, and also when the read goes to a real folder. The numbers of head and `7c148210cb` are equal. Base gives no result for any test of such a project while the link is there.
- node:test, a static import through an inside link into a folder that has a `package.json`: no result, on all three builds. Without that file head is right.

## Not tested

macOS, a remote machine, Jest, pytest, Node 22.19, Yarn, Bun, stable beside these builds, a store that base filled and head then took over while a link moved (only `pr5.py`, which shows row 1005 on head), `preserveSymlinks` (only the repair's own test), the other ignored tests of `squeal-engine` `assembly`.
