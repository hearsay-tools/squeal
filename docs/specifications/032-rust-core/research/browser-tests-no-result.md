# Browser tests: a real failure is not told (032, hearsay-tools/squeal#313)

Tried on 2026-12-31 in clones of a large project with 145 browser test files.
Beta: 0.2.0-beta.264. Stable: 0.1.812 from its tag, with its own clone, store,
runtime, config and cache folders. The test environment of the project builds
the application and starts a server; the build, the state and the screenshots
of failed tests are in one Git-ignored folder of the project.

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
