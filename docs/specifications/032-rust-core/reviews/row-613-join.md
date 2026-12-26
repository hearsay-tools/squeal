FAIL 1a38fa06ee0e95dddf095b17f71a4ec7a69a1cbe

**One blocker, B3.** After a checkout changes a nested package's `main`,
`const load = createRequire(import.meta.url); load('./lib')` keeps a wrong
pass. Name the same function `require` and the test fails correctly. Calling
`createRequire(import.meta.url)('./lib')` directly also keeps the wrong pass.
Beta.136 gave no verdict for the direct call; the join calls it current.

## B3 (proven): a different entry in a nested checkout

A developer switches the branch of a library checked out under the app.
Both entry files still exist; the library now points at the other one.
This needs neither a race nor a change in the app.

1. In a Git project, make `lib` another Git repository. Commit `index.js`
   (`module.exports=1`), `two.js` (`module.exports=2`) and a `package.json`
   with `"main":"index.js"`. Make a second branch changing only `main` to
   `two.js`. Start on the first. Configure `nodeTest` for `a.test.mjs` and
   `baseline.onStart` as `lookup-then-run-missing`.
2. Start Squeal and get a current pass for this file:

   ```js
   import test from 'node:test';
   import { createRequire } from 'node:module';
   const load = createRequire(import.meta.url);
   const x = load('./lib');
   test('entry', () => { if (x !== 1) throw Error('BADFRUIT ' + x); });
   ```

3. `git -C lib checkout release` (the second branch). `node --test a.test.mjs`
   exits 1, `BADFRUIT 2`. After 32 s `squeal status --wait 15000 a.test.mjs`
   exits 0 current, the registered Codex hook has no failure and
   `squeal run tests a.test.mjs --wait 18000` exits 0 without queuing a run.
   Stop and start: still 0. Same for the direct call and for CJS
   `const dir='./lib'; require(dir)`. Only the literal call through a binding
   named `require` gave 1, a failure message, and 1 after restart.

`rust/crates/squeal-engine/src/keying/plan.rs:303–308` adds alternatives for
observed modules. `keying/instead.rs:16–36` considers extensions, an index's
parent and a mock, not the manifest resolving the directory. A saved result
for the old file is insufficient. Track the resolving `package.json` (also
when missing) for runtime directory loads, or withhold the reader's result
when resolution cannot be proved. Cover both loader spellings, CJS and a
store seeded by this build; don't depend on a binding's name.

## Controls and notes (032-947, 032-948)

Independent stores, same hot edit per row. Each Squeal cell is the exit code
of **named status at +32 s / named run / status after restart**. `0` is a
wrong current pass, `3` unknown. The plain command is `node --test` on the
same file. B3 uses the direct call and an edit of `main` in place; beta.136
was unknown even at the start and named `lib/two.js` after the edit. The
other cases started green on all three builds.

| Change | Join | beta.136 | 0.1.812 | Plain |
|---|---|---|---|---|
| B3 nested `main` | 0/0/0 | 3/3/3 | 0/0/0 | 1 |
| B1 Yarn Classic `link:../fruit`, edit `fruit/index.js` | 0/0/0 | 0/0/0 | 0/0/0 | 1 |
| B2 npm `file:../fruit`, `require('./dist')`, edit target of `dist` link | 0/0/0 | 0/0/0 | 0/0/0 | 1 |
| B4 ignored `local/`, `local/deep` links out, change `a.txt` there | 0/0/0 | 0/0/0 | 0/0/0 | 1 |
| `readFileSync('lib/flags.json')`, nested checkout, toggle flag | 0/0/0 | 0/0/0 | 0/0/0 | 1 |
| Same JSON fixture, `lib` linked to sibling instead | 0/0/0 | 0/0/0 | 0/0/0 | 1 |

- **B1, proven:** ordinary Yarn sibling development; `squeal-keys/src/packages/mod.rs:242–252` keys the whole metadata file, not the linked bytes. Limit the promise to supported installs.
- **B2, proven:** shared generated output behind a second, non-install link; `squeal-engine/src/install/folder.rs:141–145` hashes the link text. As in `row-613.md` N1, distinguish this from a linked dependency's own install.
- **B4, proven:** shared ignored fixtures, `inputs: ["local/**/*.txt"]`, observation off; `listing/declared.rs:129–138` lists a link as a file, not its children. Mark unproved matches; a linked leaf under `local/**` also stayed green.
- **Data, proven:** a fixture read rather than an import, default observation; `keying/plan.rs:445–467` distinguishes imports from reads at boundaries. Check the read's target or explicitly require a tracked copy.

## Invariants recorded before the probes and earlier reviews

- 001 D3–5 and 011 C3–4, C11: reuse needs the effective install and source closure. The join extends the old outside-entry exclusion: account for mutable linked sources within 30 s, including stopped and concurrent edits and shared stores, or say what is not followed.
- `policy.md` (`inputs`, `observe.runtimeInputs`): worktree-relative globs select whole paths, maps only their named tests. Ignored matches still count, including additions and removals. pytest observes imports, not arbitrary opens.
- 001 D2 and 011 C2–4: the outer link sets the ignore class. A linked install remains an install. Broad discovery stops at other repositories and cannot prove an escaping read. A known input needs separate evidence or an unknown result, including when a previously missing path appears.

## Verification on the pinned build

`GIT_NO_REPLACE_OBJECTS=1`; `git rev-parse HEAD` as above. Merge base with
`cez/60735288-line165`: `7ee7ab9d66054e44e1cc32aea7d86389213476e6` (032-895),
nine commits past line134 `d65844f0de`, the latest complete line contained.
151 commits from that base; review focused on the join after `1318916cf8`.
`git diff --check` clean. Isolated Linux x64, four CPUs. Exported `rust` and
`src` tree IDs matched the candidate. Node 26.13.0, pnpm 12.15.0:
`pnpm install --frozen-lockfile`, `pnpm run lint` (5,606 files, three warnings,
two infos), `pnpm run typecheck`, `pnpm run build` exited 0, tree clean.
Rust 1.100.1: `cargo fmt --check` and `cargo build --locked --release -p squeal-cli`
exited 0. Built CLI and live `/proc/<pid>/exe` SHA-256
`aef2f9c702ebac975209a95f907e455ff0b3e38b91b600abd581786646f20d26`;
runner bundle `19d8cf2c8463abd24939fae0134e7cc437def62cd250c378703c6fb3fae41ba7`.

`pnpm exec vitest run` on `test/runners/` Vitest closure-packages,
outside-imports and sources-linked, node-test run-preload, run-reads-fidelity
and run, and Jest adapter: 82/82 on both 26.13.0 and 22.19.0.
`cargo test --locked --release` filtered vectors `packages::` 21/21;
assembly `linked_ nested_repository --include-ignored` 47/47.
CLI `--test cli -- run::ignored_inputs:: run::linked_outside:: run::nested_absent:: run::nested_repository:: --include-ignored` 17/17. The initial `--test run` named a nonexistent target and ran nothing.

`gh run list --commit` returned `[]`; `squeal checks` listed no checks and
both `status --wait 60000` attempts on the touched sources timed out before
revision 47 was listed. Affected checks, full CI and the standard paired
benchmark are unverified. No full repository suite ran.

### What held

- Fresh fixtures used npm 11.20.0, pnpm 10.34.5, Yarn 1.22.22. Workspace links in all three, npm `file:` and `npm link`, pnpm `link:` and `pnpm link`, a pnpm `file:` installed hard link, linked `node_modules`, an npm chain and a cycle all reached the plain failure. Yarn `file:` copied the file; even `yarn install --force` after the source edit left Squeal green on all three builds although Node failed.
- node:test caught a stopped edit, atomic replacement, checkout and an edit after the first run loaded the old value. Two Git worktrees sharing a sibling package both reported the failure at 31 s and the recovery, one after restart. Status can prompt a look; these are not passive notification latencies.
- Vitest 5.0.3 and Jest 30.2.0 caught npm and clean pnpm package changes. Overlaying a different runner install on pnpm metadata instead left both green; that mixed setup is not a clean install. Static nested imports and a real submodule checkout updated. Ordinary external directory, file and two-hop imports withheld the result; named runs returned 1.
- pytest 8.4.2 in a venv saw the in-project `pip install -e` edit and failed again after restart. An editable package outside was refused, not a pass. Plain runs used a fresh bytecode directory.

### Earlier reports, checked last

`row-613.md` through `row-613-5.md`: the filtered engine tests passed for
package self-writes, repeated saves, save/undo, Vitest configuration imports
and consecutive tries. The fifth review had no blocker. I did not repeat its
long random sessions. No `row-717*.md` or `*nested*.md` review was present
in the records; I used the 717 task, `brief-review-nested.md`, `row-880.md`
and `row-880-b.md`. A new ignored `local/**` file broke all four runners
correctly (child `cat` for JS, direct open for Python); node:test also caught
edits, deletions and a wildcard prefix.

The missing computed import in an ignored nested repo now failed on addition,
fresh and after switching from stable. Beta.136 had no initial verdict; the
join still caught the addition. Dynamic pytest `import_module`, Jest's
computed directory require with `main: lib/value.js`, and Vitest computed
imports through a project link all gave unknown status and a failing named
run, both fresh and on stores seeded green by beta.136 or stable. This checks
upgrade reuse on those releases, not the earlier unpublished review build.

### Cost and rollback

One quiet sample each: a sibling pnpm workspace, 1,000 `link:` dependencies,
one node:test importing one package. From `start` through first current named
status, then 33 s idle after settling. CPU is process time including waited
children, sampled from the daemon and live runner, not wall time.

| Fixture | First result | Idle CPU | Recorded runs before → after |
|---|---:|---:|---:|
| Stable | 1.385 s | 0.10 s | 1 → 1 |
| Join | 2.125 s | 0.50 s | 1 → 1 |
| Join, one link, installed pnpm lock names a different target plus an unlisted package on disk | 1.096 s | 0.48 s | 1 → 1 |

No endless listing observed. The mismatched install then caught the edit to
the actual target. On a single SQLite store, `update --yes --version` with
`--prerelease` switched the published Linux beta.136 to the locally packaged
join (explicit target because its stamp is beta.81). The join caught an npm
linked edit before startup, then its repair. `update --yes --rollback` selected
0.1.812, which passed and then failed on a test edit. Same database inode,
`PRAGMA quick_check` returned `ok` at each step. No remote or container claim.

## Second look

**FAIL `1a38fa06ee0e95dddf095b17f71a4ec7a69a1cbe` + `fe1e1aa78e`, `5db79f7edb`, `e306e3af91a2f6355df9fe7e282ad4d5b1e7325f`.**

On boat.dev, release-built `e306e3af91` with Node 26.13.0 retained a current
pass after a real nested Git checkout's `package.json` changed from `index.js`
to `two.js`; the plain `node --test` failed with `BAD 2`. The same wrong pass
held after daemon restart. The four node:test forms (main file, valid subfolder,
valid other folder, and adding a previously absent manifest) all reproduced this;
Node 22.19.0 reproduced the main-file case. This is a proven B3 blocker: the
nested package's manifest/targets are still not all inputs. Published beta.152,
beta.165 and beta.175 had no saved nested result (status 3 before/after/restart),
so this is new to the candidate rather than an inherited wrong pass. Jest/Vitest
runs were unverified because their temporary runner configurations failed to
list; that does not affect the node:test blocker.

The requested computed-import control was also run: on `e306e3af91`, adding the
initially absent file made plain Node fail and Squeal status fail, including after
restart; beta.136 and beta.152 had no result (status 3), so it is not an
additional blocker. A 300-file ordinary project showed one initial run and no
extra run after an unrelated edit (candidate only; base timing comparison is
unverified). A nested symlink cycle edit failed plainly and Squeal reported the
failure both live and after restart.
