FAIL f609f2146b44cb749e5ab31369c4b03fbb43430e

# Row 032-886, second review (beside the Codex review)

Range `2c7b103ee8..f609f2146b` on `cez/60735288-886-r2`. One blocker, with a one-line repair that I tried. Controls: `base` is 2c7b103ee8, `stable` is 0.1.812.

## Invariants, written before reading the code

1. A name that a load missed is in the key, or a random part makes it unreachable. When it appears later (live, with the daemon stopped, in a sibling worktree), the test runs again.
2. A missed name excuses only itself. Any other read of it keeps the old refusal.
3. No name that the base recorded gets lost.

## Blocker: a name after a failing `stat` is lost, and a wrong pass is kept (invariants 1 and 3)

`src/runners/observe/recorder.cjs`, `folder()`: the new `statSync(name, { throwIfNoEntry: false })` can throw. The `catch` around it then drops this name and every name after it. The base recorded them.

Shape: `lib/box/index.js` exists, and `lib/box.js` is a link to a file that the user may not read (EACCES). A Vitest test requires `./lib/box`; Node skips the link and loads the folder. Then `lib/box.js` becomes a real file, or `lib/box.json` appears.

| Tree | Result |
|---|---|
| f609f2146b | saves the pass and keeps it, a plain Vitest run fails: live, after a daemon stop, and in a sibling worktree |
| base | saves nothing ("inputs changed during 3 runs in a row"), never wrong |
| stable | its daemon stops at such a link, no verdict |

Repair that I tried: a `stat` that throws records the name as before.

```js
let kind = "f";
try {
  if (statSync(name, { throwIfNoEntry: false }) === undefined) kind = "a";
} catch {}
record(kind, name);
```

With it, both forms save nothing, as on the base, and the row's own shapes (a standing folder, a made and removed folder) still save and still notice the name. The red test wants both forms: the link becomes a file, and a later name (`box.json`) appears.

The same repair covers a link that points to itself (ELOOP). That one is wrong on stable too, so alone it is a note.

## What ran

Every saved pass was compared with a plain Vitest run after the change.

- **Run B, shapes:** 47 shapes on the candidate, each live, with the daemon stopped and in a sibling worktree, plus controls where nothing changes (the pass is handed on). Wrong only on the candidate: the two forms of the blocker.
- **Run B, second reads:** 24 kinds (stat, lstat, access, promises, stream, blob, realpath, copy, opendir, readdir, glob, open, exists, load, import, worker, child, grandchild, late child and others). Candidate and base give the same result in all.
- **Run C:** `test/runners/observe` and `test/keys/key-format.test.ts`: 25 files, 150 tests pass on Node 26.13.0 and on 22.19.0.
- **909:** the `record` tests of `squeal-ci`: 12 and 19 pass. The parts that `ci record` writes for three shapes (standing folder, made and removed folder, the blocker's link) name the same observed and evidence paths on candidate and base. So the blocker does not reach the CI evidence.
- **783, 885:** the daemon killed with -9 idle, and 0.1 and 1.5 s after an edit, with a missed name that comes meanwhile, plus controls without the name; 7 shapes, candidate and base, 98 cells: no wrong pass. One candidate cell (`js`, killed idle) gave no result in time; 4 repeats on each tree were right.
- **945:** a late child that loads the folder after the test ended, and a child that holds the process group open: right in all cells above.
- **Rust suites on the candidate (Node 26.13.0):** engine `unanswered shutdown own_folders missed_names own_names later_names` with the ignored ones, 46 pass; `scratch`, 9 pass; `squeal-wire`, all pass; `squeal-cli` remote pytest wakes (759), 2 pass.
- **934 and 885 in `squeal-daemon`** (`slow killed unanswered handover faults`, feature `dev-harness`): all pass, and 18 ignored ones that need a real Node (`killed unanswered handover`) pass too.

## Notes, no blockers

- Wrong on the base too: `#` or `%20` in the name (`lib/b#x`), a dangling link whose target appears, `package.json` with `main: "in"` and a later `box/in.js`, `index.json` loaded and a later `index.js`. Stable is also wrong for `#`, the dangling link and `index.json`.
- Wrong on the base too: another process has `lib/box/package.json` there for a moment, and Node keeps it in its cache for a later load.
- A folder that is a link (`lib/box -> ../real`) is never saved on the candidate. Not wrong, and the base does the same.

## Not tested

- macOS, Windows, Jest, pytest on a real remote machine.
- The exact moment between the decision on `absent` and a late child's record, forced by a pause in the code. Only timed runs.
- A full suite. That is CI's part.
