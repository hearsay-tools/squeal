# 032-1401: preparing names once

PASS `1cc7f68d19..4ef37eed1f316c4c10462bd8e503d3e5683d7620`. No findings.
`GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD`: `2ba7dd8cf6cf1a7e0a115ecae72d991adaa5e46d`,
the clean merge of that head into `1d12f53e0c` (line268). Local checks and the hunt used this merge.

## Checks

- `pnpm install --frozen-lockfile`, `pnpm run lint` (5,697 files, 22 warnings,
  2 infos), `pnpm run typecheck`, `pnpm run build`, `cargo fmt --all -- --check`:
  exit 0. `git status --short` empty. Squeal stopped at revision 0. Private material
  passed on the candidate (53230505640); no full-suite result.
- `cargo test --locked -p squeal-engine` with two test threads: `--lib` filtered to
  `listing:: paths:: assembly::scan::` passed 62, including the claim between
  questions. `--test paths --test listing` passed 34, one timing probe ignored.
  `--test assembly` with `--include-ignored` passed 21 for `gathered:: gathered_edit::`
  and 32 for `scratch::` (Node 26.13.0).
- `gh workflow run random-hunt.yml --ref cez/bcf62a47-names-hunt -f seeds=4 -f steps=28 -f beside=true`:
  run 53244020502, `HUNT CLEAN` for all four seeds. Git status beside a writer:
  136, 98, 101 and 102 times respectively.

## Why a tracked name stays an input

- `paths.rs:30-67`, `listing/git.rs:340-345,514-529`: Git records are NUL-delimited.
  Interning rejects empty, dot and parent components, including trailing slashes.
  `Walk` gets ledger names or prefixes made from their components. Directory reads
  bypass `validate` but supply single entries without `.` or `..`; the root is the
  empty prefix. `scratch.rs:258-329` and `scratch/never.rs` check report names
  before asking the new maps. Folding still uses lossy lowercase for scratch only;
  the path table keeps raw bytes. Neither key type normalizes Unicode.
- `scratch/launch.rs:226-313` caches the launch snapshot only. `shared` and `stood`
  are borrowed anew. `assembly/learn.rs:559-576` drops the cache after judgment
  and shares writes with launches on **both** sides of this run. `inspect.rs:486-498`
  converts closed names back to `PathBuf` and sorts before splitting the work.
  `again::verify_all` still gets parents before descendants, not hash order.
- Temporary Linux test `review_names_git_roundtrip`: all eight combinations of
  `core.quotePath`, `core.ignoreCase` and `core.precomposeUnicode` passed. Deleted
  tracked names included a tab, composed and decomposed accents and raw `ff`.
  Neither aliases nor malformed paths became scratch. `PKG/New` claimed by a second
  run excluded `pkg/new` both before and after dropping the cache. I separated
  malformed names from the positive control: `pkg//new` beside `pkg/new` already
  counts as two writers in the unchanged `PathBuf` map before validation.
- Skipping folding for Git members alone failed that test: `pkg/one` became scratch
  despite tracked `pkg/One`. Making `fold` return its argument also failed
  `only_a_complete_view_of_the_launch_proves_absence` at `src/one`.

Not tested on macOS or a case-insensitive volume. No independent timing run;
53231755519 is the author's three-pair measurement (8% less daemon CPU on first edits), not a release gate.
