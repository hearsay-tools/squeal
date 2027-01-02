# Browser tests: a real failure is not told (032, hearsay-tools/squeal#313)

Tried on 2026-12-31 in clones of a large project with 145 browser test files.
Beta: 0.2.0-beta.264. Stable: 0.1.812 from its tag, with its own clone, store,
runtime, config and cache folders. The test environment of the project builds
the application and starts a server; the build, the state and the screenshots
of failed tests are in one Git-ignored folder of the project.

The repairs were tried on 2027-01-01, in the last three sections: row 1318, then
rows 1333 and 1329 on top of it, then their repaired head beside stable. The
sections before them describe beta.264.

## Result

A browser test that fails writes screenshots into that folder. The beta takes
them for changed inputs, drops the run and tells no failure. Stable tells it.

| Test A, one expectation broken on purpose | Runs | Failure told |
|---|---|---|
| beta, on the remote | 3, all failed | no: "no reason was kept" |
| beta, here | 4: 1 failed to its end, 3 cancelled on the way | no: at first the old pass, marked stale, then "inputs changed during 3 runs in a row", with a path in the folder of the screenshots |
| beta, here, screenshots written outside the project | 2: 1 crashed (below), 1 failed | yes, both broken checks |
| stable, here, screenshots in the project | 2, both failed | yes, both broken checks, each time |

- The three cancelled runs ended after 5 to 16 s. Their logs say "run cancelled:
  squeal stop", but nobody stopped Squeal then; that it cancelled them for the
  changed folder is concluded from the reason in its status. One of the three
  logs has the failed check, the other two have no check at all.
- With a warm test environment the place of the screenshots was the only
  difference between the beta's rows 2 and 3. So they are the cause there.
- Stable's second run came after a changed message, so with a store that knew
  the test's inputs. It wrote the screenshots again and still told the failure.
- In the first of the beta's four runs here the application was also built anew
  (revisions 21 to 30 during the run). That run alone does not show which of the
  two refused it.

## Passing tests

| Case, beta | Result saved |
|---|---|
| Test A, remote | yes |
| Test A, here (`remote.alwaysLocal`) | yes |
| Test B, remote, 10 of 10 checks passed | no: "no reason was kept" |
| Test B, here | no: "it imports ..., a file behind the linked folder ..." |
| Test C, here | no, the same reason; the first run crashed |

Tests B and C load a script through a symbolic link that the build makes in the
Git-ignored folder. In the run of C the daemon's log names the error:
`git check-ignore`, exit 128, "pathspec ... is beyond a symbolic link".

## Crashed runs

Six local runs of the beta ended as `crashed`, five of them after about 8 to
10 s with "local run did not stop within cancellation grace". In the two that
were looked at closely, the test environment had just written its own state files, which
made a new revision. A later run of the same test went to its end. The
sixth is the `check-ignore` error above. A unit test that reads one of these
state files also got "inputs changed during 4 runs in a row".

## Not known

- Stable was tried with test A only, and only here: not with a passing test, not
  with a linked script, not on a remote.
- Why the remote's results were dropped. "No reason was kept" is itself a gap.
- Which lines of the beta decide it. No code was changed or traced.
- One or two runs for each case. One beta run of test B here began at load 11.9.
  For two short trials of the missing command the load was not read; the others
  here began below 10.

## What it means for the settings

`remote.alwaysLocal` for the browser tests does not help: tests A and B had the
same outcome in both places. For a missing command in `requires.commands`,
`status --full` says that the remote lacks it and that the files run here.

## With the repair (row 1318, commit 0a51c202af), 2027-01-01

Own build of that commit, a new clone, an empty store, dependencies installed
before the daemon started (no reinstall followed). Screenshots at their usual
place in the project. Test A, environment warm. "Told" is the message to a
simulated agent session that asks every 2 s. Times are UTC.

**Each failure was told, 6 of 6**, none with a saved result.

| Break | Edit | First run | Told after the edit | After that run's end | Runs in all |
|---|---|---|---|---|---|
| 1, here | 23:56:54.8 | 23:57:16.7 to 23:57:56.2 | 62.2 s | 0.8 s | 3 |
| 2, here | 00:02:54.3 | 00:03:17.7 to 00:03:57.2 | 63.9 s | 1.0 s | 2, then the next edit |
| 3, here | 00:04:46.2 | 00:05:01.9 to 00:05:42.3 | 59.0 s | 2.9 s | 3 |
| 4, here, after a repair | 00:10:45.9 | 00:11:03.7 to 00:11:47.9 | 64.1 s | 2.1 s | 3 |
| 5, on a remote | 00:19:56.3 | 00:20:37.8 to 00:21:50.8 | 117.9 s | 3.4 s | 1 |
| 6, here, longer wait | 00:22:57 | 00:23:56.3 to 00:24:50.2 | 115.6 s | 2 s | 2 |

| Repair | Edit | Runs | Told |
|---|---|---|---|
| back to the exact old text | 00:09:08.0 | 0: the saved pass was used | once, after 16.3 s |
| new text | 00:13:40.5 | 2, both passed: the first (71.7 s) not saved, the second (65.2 s) saved | once, after 163.0 s |

| At rest | Watched | Runs started |
|---|---|---|
| broken | 3 min 35 s after the third run | 0 |
| passing | 3 min 13 s after the saved run | 0 |

- **A pass of test A is saved**, so row 1324 does not show here: both times (first
  warm-up and repair) the first pass was refused and the second saved. During both
  refused runs the test environment rewrote its own state file, which made new
  revisions. That this is the cause is concluded from the times.
- **`squeal run browser <file> --wait` answers only after the repeats.** With a
  wait of 105 s it ended without a verdict (exit 3) in breaks 1 to 4, although the
  agent had been told after about 60 s. With 280 s (break 6) it named the 2
  failures, exit 1, after 172 s. Break 5 was cut at 92 s, before the failure.
- `squeal status <file>` shows the failure as "Stale" with "not a saved result",
  changes to "Pending" for each repeat, and exits 3. In the look taken at rest
  after break 1 the summary said "Known failures: 0", with the two failures under
  "Earlier failures".

Limits: one test, one remote run. The one-minute load at the edits was 0.8 to
9.95, mostly from other work; repair 1, break 4 and break 6 began above 9. Load
went above 10 during some trials.

## With rows 1333 and 1329 on top (commit 5db62a1d17), 2027-01-01

Own build, a new clone at the same commit of the project (the old one was gone),
an empty store, test A, environment warm, this machine only. Times are UTC.

**The waiting command answers after the first run, 3 of 3.** `squeal run browser
<file> --wait` with 105 s, exit 1, both failures named:

| Break | Edit | First run | Answer after the edit | After that run's end | Runs in all |
|---|---|---|---|---|---|
| 1 | 01:26:33.6 | 01:26:58.1 to 01:28:11.3 (73.2 s) | 99.3 s | 1.5 s | 1 seen, next edit 61 s later |
| 2 | 01:29:12.6 | 01:29:29.8 to 01:30:23.7 (53.9 s) | 72.6 s | 1.6 s | 2 |
| 3 | 01:31:47.3 | 01:32:04.9 to 01:32:52.8 (47.8 s) | 66.7 s | 1.2 s | 2 |

Before (0a51c202af): no verdict within 105 s, 4 of 4 (exit 3); with 280 s the
answer came after 172 s. Runs in all were 2 or 3.

**Repaired while the command waits: the old failure is not answered, 2 of 2.**

| Repair, after the run was seen | The run of the broken text | Answer | Runs of the repaired text |
|---|---|---|---|
| 15 s | interrupted after 37.4 s | pass, exit 0, 248.4 s after the break | 2: 69.1 s not saved, 100.2 s saved |
| 32 s | interrupted after 35.6 s | pass, exit 0, 229.3 s after the break | 2: 75.2 s not saved, 76.8 s saved |

The agent session was not told the failure of the broken text either. The command
waits for the saved pass, so for both runs.

**At rest no run started:** broken 3 min 22 s, passing 3 min 32 s.

**Status at rest, broken**, 48 looks in 3 minutes, all the same:

- `squeal status`: "Known failures: 2", as it should be (before: 0).
- `squeal status <file>` names both failures, but **exits 3 and says "Named test
  files have no verdict"**. Its help says "exit 0, 1 on known failures, 3 without
  one". `--json` says `result: "none"`, `reason: "not-current"`. Each failure is
  printed twice: as "observed at revision N, current" and, below "Unknown", as
  "seen by a run at revision N, not a saved result".

While the second run goes on, `squeal status` can show "Known failures: 0" with
"Earlier failures: 2 pending rerun" (seen once, 31 s after the answer; 6 s later
it was 2 again). Row 1333 names this limit. In the same time the status stopped to
list the run as running after about 10 s, while the run lasted 62 s.

Limits: one test. The load at the edits was 10.5 to 11.9, and up to 43 during the
runs, from other work. So the seconds of the runs do not compare with the section
above; the time after the run's end does.

## The repaired head of 1333 (commit 0fdea359af) beside stable 0.1.812, 2027-01-01

Own builds and clones, empty stores, test A, this machine only, UTC. Every 3 to 5 s
a script wrote down what the status shows and if a test process is really alive.
Three rounds on the head. One round on stable, which was cut short (below).

| | head, round 1 | round 2 | round 3 | stable, 1 round |
|---|---|---|---|---|
| First failing run | 50.0 s | 52.0 s | 71.4 s | 63.7 s |
| Answer of the waiting command after the edit | 73.9 s | 71.1 s | 89.1 s | 85.7 s |
| ... after that run's end | 1.5 s | 1.4 s | 1.4 s | 1.1 s |
| Runs for the break | 1 | 2 | 2 | 1 |
| Result of the failure saved | no | no | no | yes |
| Repair during the wait | pass, old failure not named | the same | the same | not tried |
| ... answer after the break / after the repair | 228.9 / 204.7 s | 268.1 / 232.9 s | 271.1 / 220.9 s | |
| At rest, broken, 5 minutes: runs of any test | 0 | 0 | 0 | not measured |
| `squeal status` at rest | known 2, listed once, exit 0 | the same | the same | known, exit 0 |
| `squeal status <file>` at rest | each failure once, exit 1 | the same | the same | each failure once, exit 1 |
| `--json <file>` at rest | "fail", exit 1 | the same | the same | "fail", exit 1 |

The head's three rests are 234 looks, all the same. "No verdict" and the double
list of the section above are gone. Stable's looks came after its failing run,
while it ran other tests, so not at rest.

**Is a run shown as running until its end?**

| Run | Head | Stable |
|---|---|---|
| over 60 s, no state file moves during it | yes: 7 runs, 138 of 141 looks; the other 3 are single looks 14 to 16 s in | not seen |
| the environment's state file moves during it | **no**: it vanishes from the text and from `--json` at the first move | **yes**: 13 of 13 looks, file state pending, though the file was written 12 s in |
| the repeat after a told failure | text of `status <file>`: **no**, 0 of 27 looks; `--json`: 27 of 27 with one file running | no repeat: the failure is saved |

- The moves on the head: in a run of 92.6 s at 7 and 16 s. It was missing in the 7
  looks from 9 to 39 s and then shown to its end, while its process lived all the
  time. The status said "Unknown" and no file running. The same in two runs that the
  repair cut short, and in the first run of the empty store, from 3 to 58 s; there
  the list of test files was not ready either.
- Each such move is a new revision on the head. Stable made none: its only revision
  in the round is the edit. Its first run, which built the environment, was shown in
  28 of 28 looks.
- During a repeat the head's `status <file>` goes back to "no result", exit 3, and
  the failure to "Earlier failures", for about 12 to 20 s, then it is known again. Row
  1333 names this limit.

Limits: one test. The load was 7.2 to 13.0 at the head's edits and up to 21 during
the runs, 12.3 at stable's edit, from other work. Stable had begun on its own to
run the rest of the project's tests after the first pass, with about 1,700 test
files queued, so it was stopped after the first break: no repair and no 5 minutes
at rest for it. "Running" for stable means listed as pending and counted in
`--json`; the count can hold other tests in the failing run, not in the first run.
