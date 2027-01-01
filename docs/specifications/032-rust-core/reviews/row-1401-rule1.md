# 032-1401 rule 1: names in ignored folders

PASS `288fc25b6d1b5c5872485d9276ea95d9731335b7` against `73a5494d21`. No blockers.
One delay compared with base and two older gaps, all reproduced on stable 0.1.812.

## Checks

Linux, archived sources, Node 26.13.0, peer 22.19.0. `git diff --check` clean.

```text
cargo test --locked -p squeal-watch --test native -- --include-ignored --test-threads=3 a_name_in_a_folder_is_news_if_a_test_lists_the_folder
cargo test --locked -p squeal-engine --test assembly -- --include-ignored --test-threads=3 git_fails::listed git_fails::ignored
```

Head passed 1/1 and 8/8. With base sources and references to the new `listed` field
removed from the native test, 0/1 and 6/8 passed. Base reported `out/held` as well as
`out/listed`, asked Git three times instead of zero and timed out on the first listing
while names came and went.

My [random hunt](https://github.com/hearsay-tools/squeal/actions/runs/53213612649)
passed 3 seeds of 22 steps with `beside=true`: 129, 82 and 100 `git status` calls beside
an ignored-folder writer. It exercised two worktrees, imports and restarts. The author's
16 seeds and Private material also passed. No full-suite CI result on this head.

## Real CLI comparisons

With the measuring kit's Vitest project, both Rust builds caught adds, removals and
nested renames under a recursive listing. Reads, existence checks, listings, globs and
a declared glob caught changes under a previously absent folder and after restart.
A tracked file, a nested repository and its conversion to a gitlink each gave fail,
pass, fail on successive edits. A negated ignore rule exposed the new failure. A
folder symlink and its retarget gave `not-current` on both builds, never a pass.

## Proven notes

- `squeal-watch/src/inotify.rs:491`: have Vitest check only whether a missing folder
  exists, create it, then remove its rule from `.git/info/exclude` and immediately add
  a failing test there. Base saw it by 4 s. Plain `status` on head and stable still
  called the one-file checkpoint current at 4, 12 and 24 s. Both showed the failure
  by 36 s without another edit. On head `status --wait 12000 .` at 4 s failed in
  364 ms. PostToolUse was silent. Stop did not block, but 1.5 s later status showed
  the failure and the next PostToolUse delivered it. Base Stop blocked; stable's hooks
  stayed silent. No hook announced a pass after the edit. Global excludes and `git add -f`
  showed the same initial delay. With a `.gitignore` edit or a never-ignored folder,
  all three showed the failure by 4 s. Check Git metadata before trusting a checkpoint.
- Keep the folder ignored but explicitly include its tests in Vitest or node:test.
  All three passed `status --wait 12000 .` with just the old file. Naming the new
  failing test gave 3 (`not-run`) on both Rust builds, 1 on stable. Restart found it
  on both builds. Recheck runner discovery for ignored paths on a named wait.
- With node:test, listing or reading under that initially missing ignored folder
  stayed green on all three after adding `bad`. Direct `node --test` failed the listing
  case. Check which missing paths node:test records before the folder exists.

Not tested: macOS, live CI import, release builds, JS gates or the performance benchmark.
Squeal was stopped in this review worktree; it listed no tests and gave no verdict.
