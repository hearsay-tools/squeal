# 032-1227: sharing import lists between worktrees

**Rule.** Refuse a list if a fresh walk here could follow different imports. The project settings, install, configuration, links and public files must agree, as must the bytes or absence of each path, nearby names, manifests and package lookups. A bare package name that could stand for a missing alias target is not proof of absence. A new source file can also displace a file with several script endings. With incomplete evidence, walk locally (`shared_walks/mod.rs:204-225`, `print.rs:83-101`, 032 D15).

**PASS f1720ce84258c574a6d055f3e557a10629d2ac62** against `d317669293c3e0690809a51297fe9cada6caa08b`. No blockers, one proven pre-existing defect, no nits. Stopped at the first wrong candidate list and notified the coordinator. The brief classifies a fault on both sides as a note.

## Verification

- The prepared review checkout started at `d9324486e7`, not the candidate. `git rev-parse origin/cez/60735288-shared-lists-1227 f1720ce842^` identified the candidate and base above. Used `GIT_NO_REPLACE_OBJECTS=1` and pinned both on Linux. No local builds or live store access.
- Run 52809622956: `git rev-parse HEAD` printed each pinned SHA in turn. `cargo test --locked -p squeal-engine --lib --no-run` with an appended test-only comparison helper, then each test binary with filter `shared_walks`: base `12 passed; 0 failed; 1 ignored`, candidate `15 passed; 0 failed; 1 ignored`. The ignored test was the helper. The probe driver failed before comparing because Vitest set `MODE=test`. Run 52810188714 could not find the binaries after test setup redirected the temporary directory.
- Run 52810493960, probe `02e6f9b110`, `pnpm exec vitest run test/probe/share.test.ts`: reused both binaries with matching digests. The reported cases completed. The independent cases stopped with `Error: wrong list viaworkspace`. The failing run is evidence, not a green check.

The probe created a Git checkout and a detached worktree at the same commit, with separate installations. A new Vitest adapter in each read the test files, closures and environments. With static inputs, the helper fed the first tree's closures to `keepable` and an in-memory `WalkStore`, then called `take` against the second tree and checked each taken list with `same` against its fresh walk. This tests the decision before background confirmation, not the timing of a status call.

## What fits

| Import | First walk to fresh second walk | Base | Candidate |
| --- | --- | --- | --- |
| `@/later` | bare `@` to `src/later.ts` | wrong list taken | not stored |
| `./d.js` | `d.js.jsx` to `d.ts` | wrong list taken | refused |
| `./b.js.jsx` | `b.js.jsx.js` to `b.js.tsx` | wrong list taken | refused |
| `./constant` | `constant.ts` unchanged | taken, correct | taken, correct |

- Not stored: `paths` with `tsconfigPaths` directly and through `extends`, and `customResolver` (no walk settings); object, array and regexp aliases (all three wrong on base); `#gone` via `imports`, conditional `exports`, a direct linked workspace subpath and `import.meta.glob`.
- Stored but refused: a new `index.js` ahead of `index.ts`, a new `main.js` selected by `package.json`, an alias switched by an environment variable, a new Git-ignored `src/gone.ts` (confirmed by `git check-ignore`), and either `Gone.ts` or `gone.ts` alongside `Gone.js.jsx`. Only the exact case changed resolution on Linux.

## Proven note: an alias into a linked workspace still loses a path

`rust/crates/squeal-engine/src/assembly/shared_walks/aliases.rs:59-60` skips every replacement containing `/node_modules/`. `src/runners/vitest/shared-walk.ts:236-237` supplies text but no target path for it. A package there can be a link back into the worktree.

In both trees, link `node_modules/viaworkspace` to `../packages/viaworkspace` with a manifest naming `viaworkspace`. Set `resolve.alias` to `{opt: import.meta.dirname + '/node_modules/viaworkspace'}`. Use `import('opt/gone').catch(() => 0)` in `case.test.ts`. Add `packages/viaworkspace/gone.ts` only in the second tree. Run 52810493960, snapshot paths omitted:

```text
viaworkspace case.test.ts base=W head=W
{"paths":["case.test.ts"],"bare":["vitest","opt"]}
-> {"paths":["case.test.ts","packages/viaworkspace/gone.ts"],"bare":["vitest"]}
```

Both took the first list. The lookup checks `opt`, not the linked package it denotes. The first key can therefore omit the new input. For the next repair, include such aliases in the existing veto unless their targets are proven to stay inside the installation. Add this pair alongside the direct linked-package control and require the second tree's first keys to match an unshared run.

## Not tested

The stop rule left the three random seeds, planted fault and repository-wide sharing counts unrun. No CLI false-pass reproduction, separate assembly integration run, stable comparison, full CI, lint, typecheck, bundle build, benchmark or non-Linux run. Local affected results at the prepared checkout cannot verify this SHA.

---

# Second round

**PASS dbd116241612a6dc224a0430d257f50e7f13c66f** against base `d317669293c3e0690809a51297fe9cada6caa08b`. No blockers. One proven note: four import forms still give a wrong list, and the base gives the same one. Two cost notes. Reviewer: Claude Opus, as is the author.

**What must stay true**, written before the author's tests were read: a list is taken only if a fresh walk here gives the same paths, packages and imports. A name that led nowhere proves nothing if an alias can take it. An alias to a linked package is an alias to project files. A new better match, a deletion or an edit refuses the list. An alias that finds its file is no reason to refuse. The settled answer and key are those of a worktree that shares nothing.

By reading the diff, the head takes no list that the base refuses. It adds one reason to refuse (`mod.rs:207-210`), and the new `stem` (`print.rs:89-101`) brings together every pair of names that the old one did, and more.

## Runs

Run 52814910634, probe commit `d41d5f31db` on `probe/review-1227-lists2`, Linux, all eight jobs green. `git rev-parse HEAD` was printed for each build. The base judge and that of `f1720ce842` are the first round's binaries (run 52809622956). The head judge was built here, and its `shared_walks` tests gave `15 passed; 0 failed; 1 ignored`. The probe compares the two walks itself, apart from the engine's `same`. The two never disagreed.

`T` taken and right, `W` taken and wrong, `N` not stored, `R` refused. The plant is the head with an empty alias list.

### 1. The linked package behind an alias

| Import | Base | `f1720ce842` | Head | Plant |
| --- | --- | --- | --- | --- |
| `opt/gone`, `opt` to `node_modules/viaworkspace` | W | W | N | W |
| `viaworkspace/gone`, the direct control | N | N | N | N |
| `opt/here`, a file in both trees | T | T | T | T |
| `opt/gone`, `opt` to the name `viaworkspace` | W | N | N | W |
| `opt-gone`, a regexp to `node_modules/viaworkspace/$1` | W | W | N | W |
| `@/gone`, `@/gone?raw`, `$lib/gone` | W | N | N | W |
| `#/gone`, `#` to `src` | N | N | N | N |

### 2. Random series

Each seed: 16 projects of 90 test files, 1,440 pairs. Four alias sets (object, array of strings and regexps, mixed, regexps without a fixed start), to `src`, to a linked workspace package and to an installed one. `.js` names answered by `.ts`; files new, deleted, edited, shadowed, in one tree only, or in another case; 40% through a module between.

| Seed | Pairs that differ | Head T / W / N / R | Base W | Plant W |
| --- | --- | --- | --- | --- |
| 7120391 | 656 | 262 / **0** / 797 / 381 | 226 | 222 |
| 55180274 | 682 | 285 / **0** / 777 / 378 | 247 | 242 |
| 930446617 | 663 | 263 / **0** / 803 / 374 | 243 | 239 |

The head took 810 lists, all right. The base took 716 wrong ones on the same pairs, and the plant 703. All 810 were of imports that are the same in both trees (648) or lead nowhere in both (162).

### 3. How many lists are still shared

| Project | Lists | Base | Head |
| --- | --- | --- | --- |
| Squeal's own repository at the head | 3,011 | 3,002 | 3,002 |
| Made up: `@` to `src`, 300 tests that find their files, 5 of `@/laterN` | 305 | 305 | 300 |
| The same, with an alias to the installed package `inst` by its path | 305 | 305 | **67** |

The nine of Squeal's own that are not shared are walks that the runner marks as its own, on both sides. The author counted 2,965 lists where this run listed 3,011. The reason was not looked for; nine are left out in both counts. The usual `@` costs nothing but the lists that the rule is about.

### 4. The real program

Debug build of each side, npm workspace, Vitest 5.0.3. Worktree B has three files that A lacks, and each makes one test fail. `solo` is another clone with B's files and an empty store. Plain Vitest: `alias`, `ending`, `linked` fail, `control` passes.

| | Taken over | First answer of `status --wait 60000` in B | Settled |
| --- | --- | --- | --- |
| Base | 44 of 44 | exit 0, "no known failures; 4 test files, each with a current result" | 3 failures, after about 0.4 s |
| Head | 41, 1 refused, 2 never stored | exit 1, the 3 failures | the same |

On the head the keys of all four files were the same at the first answer, when settled and in `solo` (`a731a9f705`, `9d9799e52b`, `b6dd53f90b`, `ea2ae5ec53`). On the base the three failing files first had other keys (`9fec4e73cd`, `56853bd05d`, `9a041142fa`) with a pass from A. So the fault was a pass told for a failing test, and the head ends it for these three.

## Proven note: four forms still take a wrong list, on the base too

Only the second tree has the file. Base, `f1720ce842` and head all took the first tree's list (`W`):

| Alias | Import | What the first walk says of it |
| --- | --- | --- |
| `{util: src/util}` | `util/gone` | the built-in `util`; `printed` reads `imports`, not `builtins` |
| `/^app:(.*)$/` to `src/$1` | `app:gone` | nothing: `packageName` gives null for a name with `:` (`graph.ts`, `add`) |
| `/^\.\/virt-(.*)$/` to `src/$1` | `./virt-gone` | the paths beside the importer, not those of the alias |
| `/^\/app\/(.*)$/` to `src/$1` | `/app/gone` | the paths below the root, not those of the alias |

```text
builtin-folder case.test.ts base=W first=W head=W
{"paths":["case.test.ts"],"names":["vitest"],"builtins":["util"]}
-> {"paths":["case.test.ts","src/util/gone.ts"],"names":["vitest"],"builtins":[]}
```

Not a blocker: the base has all four, and they are rare. Stable 0.1.812 does not have this code. The effect should be that of the base in part 4, a wrong pass until the background check; that was not run for these four. The comment at the top of `aliases.rs` promises more than the code does until then.

Bounded fix, one worker:
- ask `Aliases::take` about `packages.builtins` too;
- let the runner say `ownWalk` where `add` in `graph.ts` drops a name;
- refuse a walk with a missing path if an alias can begin with `.` or `/`.

Add the four rows above as cases.

## Notes on cost, no fault

- **An alias to an installed package by its path**, as `react` to `node_modules/react`: every test that reaches the package walks for itself. 238 of 305 lists in the made-up project, among them the 5 of `@/laterN`. An exception for a target that is an installed folder and no link, in both trees, would give them back (`Tree::package` can tell).
- **A regexp without a fixed start**, `/zz\/(.*)$/` or `/^(?:kit|set)\+/`: nothing of the project is shared. None of the 614 lists behind these two was taken, as `None` stands for any name and each test imports `vitest`.

## Not tested

- The four forms above through the real program.
- Aliases that a plugin adds, `vi.mock` of an alias, several Vitest projects in one repository, pnpm or Yarn workspaces in the real program.
- Vite 6 and 7, Vitest 4, macOS, file systems that do not tell case.
- An edit while a list is taken over; the author's integration test `a_file_that_only_this_worktree_has_is_not_left_out` (read, not run).
- Sharing counts of a real project other than Squeal; time won or lost.
- Lint, typecheck, full CI and the benchmark at this SHA.
