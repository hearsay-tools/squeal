# Wave 43: no unbounded path list on one command line (row 018-111)

Use `/worker`. The human approved this row on 2026-12-12 (coordinator ee5e5c6c): "Approve". It is a correctness fix under spec 032's TypeScript maintenance mode. Row 018-108 (0.1.804) fixed the same failure for `ci export`, the gate's `--parts` and the daemon's record.

Read first:
- `tasks/018-108-notes.md`, all of it, above all "Other places that pass an unbounded path list to one command line" and the review 0.1.804 B1 repair ("names compared by their bytes").
- `src/core/fs/git-names.ts` (`fitsPathspecs`, `byteName`, `byteNames`) and `src/core/scheduler/rewritten-reads.ts` (`trackedRewrites`): the 018-108 rule to reuse.
- The board row 018-111 in `docs/board/active/018-ci-and-shared-results.md`.

## Row `018-111`

Three sites. Each must give the same answer, or run the same tests, with more paths than fit one command line as with a few.

1. `src/core/run-evidence/listings.ts` `listingMoves` (the `squeal code` keeper's `readKeepEvidence`): three `git ls-files` calls with every listing directory as a pathspec. Past the bound, list without pathspecs and filter by bytes, as 018-108 does; keep untracked paths outside the listings out of `linkedFiles`. A test that crosses the bound and checks the answer is the same as below it, including a name past ASCII (the 0.1.804 B1 case).
2. `src/runners/jest/run/run.ts` (`--runTestsByPath` with every file's absolute path) and `src/runners/pytest/run/run.ts` (every file's path): a tier's test files on the runner's command line. Use the channel each tool has if a sound one exists (a file or stdin list); otherwise split the tier into several runs under a byte bound that fits Windows' 32,767 characters as well as Linux. Splitting changes how many runner processes a tier starts and how results merge: read how a tier's results, timings, coverage and failures are collected before choosing, and say in your notes what a split tier reports. Use the bound in one place, not per runner. Tests with generated paths, no large real fixture.
3. `src/core/runner-host/remote/tree.ts` `treePathsFor`: caps at 256 paths with no byte cap. Add a byte cap with the same meaning as the count cap. If that changes what crosses the runner-host protocol (a frozen surface of spec 032), stop and report to your parent before writing it.

Spec 032 D13: every TypeScript behaviour fix adds a regression case both implementations must pass, under `test/contracts/` (see `test/contracts/ci/` and `test/contracts/cli/ci-cases.ts` from row 018-110, and `test/contracts/binary-gaps.ts` for cases Rust does not run yet). Propose in your notes which cases each site gets and add them; the coordinator asks coordinator 4398b747 for the rust-parity rows. `test/contracts/` must otherwise pass unchanged.

Hard rules:
- No repository path hardcoded in Squeal code or defaults.
- No credential read, printed or written.
- Never `npm install` or `npm ci`; this repository uses pnpm.
- Run tests directly under `timeout 600` with `--maxWorkers=2`; leave no vitest process running.
- No local full suite. Never `pnpm run build`.
- Never commit absolute home paths (write `~`).
- Read the host load (`cat /proc/loadavg`) before a heavy run; hold above 12.
- Selection, export, carry-forward and proof stay runner-agnostic. Never weaken what an existing test checks.
- Spec 032 freezes the key inputs, `KEY_FORMAT_VERSION`, the store schemas and encodings and the runner-host protocol. Ask your parent before touching any of them.

## Finish

- Commit on your branch with the trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Notes in `tasks/018-111-notes.md`: the mechanism per site, the bound and why, what a split tier reports, tests on Node 26 and the 22.19 floor (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`), the shared cases, and whether `test/keys/key-format.test.ts` needed a validity case (it fails on changed lines no case runs).
- Use `squeal status --wait 60000 <changed paths>` and say what it reported. A change on a hook path: run `test/harness/work-per-call.test.ts` too.
- Do not edit `docs/board/`, `spec.md` or `status.md`; propose spec wording in your notes. Ask your parent before any frozen-surface change or product decision.
