PASS ce8056ac5198bc6809a723a93716645800fbb190

## Scope

This verdict covers the whole pass `squeal--v0.2.0-beta.89..squeal--v0.2.0-beta.104`. The part through beta.100 was read in [cursor-100.md](cursor-100.md); it found no fault, but did not include run A. Run A was then completed on beta.104, which contains that whole earlier part, so cursor-100.md's OPEN is closed by this file. The added beta.100..beta.104 changes were also read here (rows 669, 685, 730/733, 676, 672, 673 and 674) through release commit `ce8056ac5198bc6809a723a93716645800fbb190`. The changes preserve current-result honesty, single delivery, store/worktree safety and published upgrade behavior. `git diff --check` is clean.

## Required A run

Beta.104 was exercised with the stock Vitest configuration, a real untracked `npm install`, and `.gitignore` containing `node_modules`. Two beds (seeds 9040 and 9041), each with two worktrees and one living session per worktree, ran 50 rounds each. Every round applied two operations before either session's hooks; both worktrees were edited in the same synchronized step in all 100 rounds. Each session received two PostToolBatch hooks per round and a final hook.

The corrected comparison used sets of `(test file, test title, state)` from `squeal status --json` and plain Vitest JSON written to an output file outside the worktree. A loaded failing test contributes its test entry; an unloadable file contributes one file-level entry on both sides. All 200 worktree-round comparisons matched; 0 differed. 99 rounds contained at least one failing test. No round ended with pending, stale or unknown Squeal results.

Operation counts across both beds were: edits 30, undone edits 16, commits 28, branch switches 19, created files 28 and deleted files 16. Both-worktrees-at-once steps: 100.

Message accounting was done independently from the two JSON hook logs by parsing FAIL/PASS/RESOLVED blocks and the “checks with one error” lists, keyed by file and title. There were 57 real PASS -> FAIL or FAIL -> PASS changes. 54 were told exactly once, 3 were in the final round after which no additional hook ran, and 0 were told twice or with the wrong state. The 20 apparent repeats were `FAIL -> FAIL, failure changed` messages (the error changed) and file-level notices paired with the test entry, both intentional.

Per session, the changes/told/untold counts were: seed 9040 worktree 0 session 0: 19/18/1; session 1: 10/10/0. Seed 9041 worktree 0 session 0: 16/15/1; session 1: 12/11/1.

## Build provenance

Run A and the targeted runs used the published beta.104 archive (`c4cbb9a711fd634b255653f11c6e479b7f6e23f8915874bf65804298f7be2f2a`); its descriptor reports binary SHA-256 `c5720dfcfa1b0508e1c869dda77239b1559f525ad821b3212ffdb5607fcf1757`. The original runs did not record `/proc/<pid>/exe`, so I started that same package's daemon once more after the runs and recorded PID 3520728: `sha256sum /proc/3520728/exe` = `c5720dfcfa1b0508e1c869dda77239b1559f525ad821b3212ffdb5607fcf1757`, equal to `sha256sum /tmp/beta104-proof/pkg/bin/squeal`.

## Targeted runs

For rows 671/677, a Vitest test read `facts.txt`, remained gated while the file changed from `1` to `2`, then resumed. Beta.104 produced the recorded current failure (`expected 1`, received `2`) with no unknown or pending result; a subsequent run reported the same failure. The run exercises a read discovered during the first run moving meanwhile, with no duplicate delivery.

For row 685, the preserved used bed contained 2,000 test files with 11,000 passes and 3,000 failures. With beta.104's daemon and a live SessionStart, the hook returned a 9,670-byte report in 627 ms and listed the 3,000 failures. The store remained current with 11,000 pass and 3,000 fail entries; no hang or unknown result occurred.

The coordinator's `bench/beta-check` upgrade and rollback checks for beta.100 through beta.104 are cited as coordinator evidence for C; I did not rerun that check.

## Finding outside this range

A repository with `node_modules` committed or without an ignore rule lets beta.89 and beta.104 observe Vitest's `node_modules/.vite/vitest/.../results.json` as a changing input and report UNKNOWN after three runs, while stable 0.1.812 ignores it. Ten-edit comparisons reproduced this on both beta.89 and beta.104 and not on stable. The bed fixture that first showed it had tracked `node_modules`; this is the inherited row 032-701, outside the cursor range, and does not change this verdict.

## Verification limits

No full local suite was run. The review used the published beta.104 package, the targeted scenarios above, and the 100-round A run; CI and the coordinator's beta-check remain the release-level gates.
