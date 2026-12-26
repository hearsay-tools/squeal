FAIL 7fa2828a53f83f8e5bc7cbe52bc92b23f8ae3489

# Row 032-613 joined onto the line: independent review

Range `7f5b705814..7fa2828a53`, 33 commits. Head and base were release builds from git's exact trees, made after `pnpm run build`, on rented sandboxes (Linux). The judge of every case is a plain `node --test` or `vitest run`. Node 26.13.0 unless a line says 22.19.0.

**The first verdict was PASS. It changed to FAIL on 2026-12-26**, when the review of row 1005 found a case that this review did not run.

## Blocker: a false failure that stays after a branch switch and a restart

Vitest, and a plain git link to a folder outside the worktree. The test fails on a branch without the link, which is right. Back on the first branch it has no result, which is right too. After `squeal stop` and `squeal start` it is a fail, marked as current, while a plain run passes. `run --all` and a second restart do not end it; an edit of the test does. 5 of 5 on this head, 0 of 2 on the base, 0 of 1 on stable 0.1.812. The base and stable keep an old pass on the branch without the link instead. A package from outside (npm `file:`, pnpm `link:`) and node:test do not show it. The steps are in `row-1005.md`.

The rest of this file is the first review, unchanged.

## A. A linked package

Four kinds of link: npm `file:`, `npm link`, pnpm `link:`, and a scoped package whose link leads through another link. Each with node:test, with Vitest 4.1.10 and with both. The package loads one more linked package. Changes: edit a source file, edit a data file, add, remove, rename, edit the second package, move the link, swap the whole folder, install again with another folder. Each change and its undo, with the daemon running and with the daemon stopped. Then two new worktrees, one with the same linked files and one with others.

| Build | Answers compared | Old passes |
|---|---|---|
| head, Node 26 | 468 | 0 |
| head, Node 22.19 (`file:` and scoped chain) | 234 | 0 |
| base, Node 26 (edit, add, move, install again, clone) | 57 | 23 |

- With the daemon running, a change was seen after 31.1 s in the middle case and 32.1 s at the most (108 cases). After a restart the first answer is right.
- The worktree with the same linked files takes the results over. The one with other files gets its own, right result.
- A test that does not load the package runs again only when the link itself moves inside `node_modules`. The base does the same (1 to 3 runs on both).

## B. The 36 wrong passes of 72

Both are right, each for their build.

- `n.py` on head: 504 cases, 0 wrong.
- `1a38fa06ee`, clean build with fresh bundles: 36 of 72 wrong. The same 36 with the committed bundles. So this was a real fault of that commit, not an effect of old bundles.
- The wrong ones load the nested file late, with `require` or from CommonJS. `5e310726b4` (the manifest and the link that choose a nested file are inputs too) comes after that commit and closes it.
- `n.py` has a hole: its restart column asks after `squeal stop` without a `start`. No daemon answers, the exit code is always 3, and that column proves nothing. With a real restart added: head 504 cases, 0 wrong; the old commit again 36 of 72.

## C. Projects without such links

300 Vitest and 60 node:test files; the `.venv` project has 20 pytest files more. The daemon changed base, head, head, base, head on one store.

| Project | New results at each change of build | Restart to one answer, base | head |
|---|---|---|---|
| no link | 0 | 1.51 to 1.58 s | 1.53 to 1.55 s |
| `.venv` is a link to outside | 0 | 1.84 to 1.92 s | 1.87 to 1.98 s |
| a committed link to an outside folder | 360 once, then 0; back to base 0 | 1.50 s | 1.69 to 1.79 s |

- The third row is what the text promises.
- Sibling worktrees take over all results in all three, also when one has `.venv` as a link and the other as a folder.
- An edit after the change of build is found each time.

## The five places of the join

1. **What Vite served, recorder off.** With `observe.runtimeInputs: false` a change in the package is seen after 31.1 s. A test that loads a file behind a git link to outside keeps no result, for a fixed and for a computed name. The base keeps the old pass in all three.
2. **Names and the rest.** While names came and went all the time in a folder the tests list, the change in the package still turned both tests to fail, and they stayed right 0.5 s after the names stopped. A package that writes its own file in each run comes to a pass after 95 s, and an edit after that is seen after 29.6 s.
3. **`any()` in `leads.rs`.** See C, second row: nothing runs again and siblings share. `why()` still names every link.
4. **The key of a recorder line.** The specifier is part of the key, also for a name not found. The add and remove cases in A go through it (the package tries to load a file that is not there yet), and B's late cases too.
5. **`linked.test.mjs` left out for node:test.** Right: it is the known case of a link that stays inside the project, which the base has too.

One long-lived Vitest process whose link moved four times was right each time after 29.6 to 31.1 s. The base kept the old pass each time.

## Tests on the head

| Target | Node | Result |
|---|---|---|
| `squeal-scheduler`, `squeal-keys`, `squeal-watch`, `squeal-policy` | 26.13 | 453 passed |
| `squeal-engine`: lib, keying, listing, install, outcomes | 26.13 | 226 passed |
| `squeal-engine` `assembly`, the parts for links, nested files, later names, Git entries, open modules, proof, Python | 26.13 | 128 passed, 2 failed |
| `squeal-daemon`: journal, results, boundary, history, recorded stop | 26.13 | 116 passed |
| `squeal-cli` `run::` | 26.13 | 113 passed |
| `test/runners/*`, `test/keys`, `test/code/gate` | 26.13 and 22.19 | 316 files passed, 6 key files could not load without a release tag |
| the key files again, with the tree of `squeal--v0.2.0-beta.81` as the release | 26.13 and 22.19 | 10 files, 71 passed, 2 expected failures, no change of the key format asked for |

- The two that failed, `only_an_installation_counts` and `a_nested_package_is_no_different`, saw one more start than they expect, on a machine with a load of about 20. Alone they passed 4 of 4 on head and 4 of 4 on the base.
- The two longest key tests ran into their limit of 300 s twice on one slow, loaded sandbox. On quiet sandboxes they took about 100 s (Node 22.19) and 155 s (Node 26.13) and passed on head; the base takes 152 s on Node 26.13.
- The Rust targets did not run on Node 22.19.

## One line each, none blocks

- With the daemon running, `status --wait` can give the old answer until the next look at the linked folder, about 30 s. The text says so.
- A committed link to outside makes a restart about 0.2 s slower in a project with 360 test files.
- A test that lists a folder whose names change all the time runs again about every 1.7 s, the same on the base.
- A Python package installed as editable from outside the worktree stops the listing of the pytest project, with a message that names it. The base does the same.
- Fix the restart column of `n.py` before it is used again as proof.

## Not tested

macOS, a remote machine, Jest on a real daemon, yarn, bun, pnpm's global virtual store, a link made by hand without a lockfile.
