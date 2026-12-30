# Load check

What one version of Squeal costs in use, counted beside the beta before it and stable 0.1.812 (row 032-1162). It runs on GitHub, never on this host.

```sh
gh workflow run load-check.yml -f commit=<full commit or beta tag>                 # -f runs=3 also judges processor time
python3 -B bench/beta-check/load/dispatch.py <full commit or beta tag> [new folder]   # the same, waits and prints the verdict
```

The package comes from the release, or from the `rust-release.yml` run of that commit, or is built. Each version runs in a job of its own, at most 12 minutes.

## What it does

One generated project (`project.py`): 256 test files with 5,120 tests, three worktrees, CI results in a local ref, and an oxlint config whose own plugin imports files of the repository. The tests run on "another machine": a stand-in for `ssh` with a home folder of its own. A session per worktree calls the hooks as Claude Code does.

| Step | What happens |
|---|---|
| `start` | three worktrees start, take the CI results and lint |
| `rest`, `rest after` | nothing for 60 s |
| `edit` | a source file changes, eight test files import it, all still pass |
| `break`, `repair` | one test fails and passes again; the session must hear each once |
| `lint` | a file that the lint plugin imports changes, while the agent writes other files twice a second, until the linter is done |
| `commit` | the work is committed |
| `import` | a merged commit and its CI results arrive |

## What it counts

- **Rows** (`recorder.py`, `rows.py`): rows added, removed or changed, read from the pages in SQLite's write-ahead log. A row is the same one by its rowid or primary key: 5 removed and 5 others added are 10. Entries of secondary indexes and rows written again unchanged do not count. The packages are not changed for it.
- **Processes** (`processes.py`): every start and its processor time, from the kernel through bpftrace. The daemon, its children, the sessions' hooks and the other machine are apart.
- **Longest lock**: the longest time one process was seen holding a store's write lock, sampled every 10 ms. Two holds with a shorter gap read as one.
- **Written MB** is what the daemon passed to `write`; **Log MB** is only the stores' pages.

## Verdict

Red is a warning for the notes and does not hold a beta back (`docs/process.md`, step 6d).

`judge.py`. The limits and their reasons are the constants at its top. Run 1 of the candidate is judged against run 1 of stable, 2 against 2, 3 against 3, and one pair is enough. A step is **red** when its rows are above three times stable's, when its child processes or the starts of one command are and by more than the measured noise, when a message is missing, wrong or doubled, or when it never comes to rest and stable does. Rows have no floor. The noise is the looks that every version takes now and then: a step can have them or not, up to 36 processes, 4 of one command, 16 of `sh`. So 6 against 30 processes in a short step is not judged; the rows are. In `lint` a slower machine gets more saved files (`saves`), so stable's counts are raised in proportion, but not the linter's own starts. Processor time is printed; it is judged only when three runs of each version agree. No verdict (exit 2) means that a run is missing, ended early, did not come to rest in stable or measured nothing where every version has work: each version needs all its runs, each run all nine steps, a daemon, a linter, tests on the other machine and rows. It says nothing about the candidate. A fault that the good runs show stays red. `dispatch.py` takes no green from a workflow that failed.

`recorded/` has the runs of beta.256 and stable. `test_load.py` proves on them that the check is red for the two faults it was made for: the edit with tests on another machine (row 032-1211) and the linter's backlog (row 032-1209). To prove it live: `-f commit=squeal--v0.2.0-beta.256 -f previous=squeal--v0.2.0-beta.255 -f expect=start,edit,break,repair,lint,commit,import`. `break`, `repair`, `commit` and `import` are red for the edit's reason: each whole look at the disk writes about 11,000 rows again. `start` is red for 50 to 58 starts of `sh`, where stable has 2.

## Not covered

Large used stores, more than three worktrees, coverage, node:test, pytest and Jest, macOS, and the network between the two machines.
