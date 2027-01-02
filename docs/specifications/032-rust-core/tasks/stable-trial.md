# First trial of the stable 0.2 candidate

2027-01-02. One branch, `cez/60735288-stable-trial`, joins the line of the betas, the 0.2 release
line (row [032-1170](032-1170.md), Rust as the default) and main. It shows what does not fit before
the day of the release. Nothing is released from it. The steps of the release itself are in the
[release plan](../research/stable-02-release-plan.md).

## The merges

| Part | Commit |
|---|---|
| Line of the betas: beta.269 and one test commit | `74d10a2e1a` |
| 0.2 release line `dca5de5066` merged into it | `631caa66f7` |
| main `e464ab1da9` merged into that | `abca645d67` |
| Line of beta.270, the source `e1b5685873` and not the stamped commit | `884e333f8e` |
| main `26f0b7afd7` | `73cf9a1e3a` |
| `cez/60735288-stable-docs` `413ed2e097` | `c7657f3de9` |
| `cez/60735288-stable-small` `e1dc11bac3`, without its job `installer` in `rust-parity.yml` | `716021055e` |

`pnpm run build` changes no bundle after the merges. Main brings no product change: only bench,
tests and pages.

| Conflict | Settled |
|---|---|
| `.github/workflows/rust.yml` | Both lists of paths: `install.sh`, `test/cli/install-sh-rust.test.ts` and `scripts/ci-comparison.sh`. |
| `test/cli/install-sh-rust.test.ts` | The line's kill tests, split in parts of 300 s each. The release line's 900 s stay for the first switch. |
| `test/bench/beta-check-boat.test.ts` | The line's test of the load and main's four counts of trees: both. |
| Pages 032-1332, 1376 and 1390 | As on main. |
| Pages 032-706, 1162, 1356 and 1395 | As on the line, where the text is newer. |

## Findings

Read in the code, except where a run is named.

1. **The job `installer` has no comparison packages.** `rust.yml`, job "Installer with the Rust
   program" (032-1260), came with the betas. The release line gave `scripts/ci-comparison.sh start`
   to every other job that runs tests against the TypeScript version, not to this one, which it did
   not know. On a tree with the stamp 0.2.0 the packages in `plugins/` forward to Rust, so there is
   no TypeScript version to compare with. Run 53280834059 tried both on the stamped tree: without the
   packages 41 of 137 installer tests and 48 of 126 of `update::` fail, with them none. Repaired here:
   the job has the same step. Its price: the script sets `package.json` and `install.sh` back to
   0.1.812 for the job, as in the other jobs. So no job runs `install.sh` with the stamp 0.2.0.
2. **A session can miss why it has no results.** Row 1232 made a session start say "No results in
   this session: `<name>` differs". It marks the sentence as told before it is printed
   (`squeal-cli/src/hook/provider.rs`, `prepare`; `squeal-daemon/src/waiter_lock/hung.rs`,
   `tell_differs`). The release line registers a session in the background after an install
   (`src/harness/native-install.ts`, `SQUEAL_BACKGROUND_REGISTRATION`), with its output closed. So
   the mark is set and nobody heard the sentence. Every later start of that session is silent.
   `tell_full`, for a full list of sessions, has the same order. Repaired in the line (`b8a0348292`):
   a mark counts only once its output was written, otherwise it is taken back.
3. **Going back to beta.261 or older, killed in between.** With more than 32 MB of saved files the
   record of a switch has the form of row 1229. If the way back is killed after `current` names the
   old beta, that beta does not know the form and stops with "unknown state in … pending.json"
   (`update/install/pending.rs` and `install.sh` of beta.261). The next session start of the 0.2
   plugin repairs it, and so does a newer `install.sh --recover`. The record's own note says so.
   A known limit, no change proposed.
4. **The limit of 360 MB for saved files** (row 1229) also holds for the install in the background.
   The session hears the reason through `install.json`. Each new session tries again, and downloads
   again. No change proposed.
5. **main moves, and the stamp refuses.** `scripts/prepare-version.ts` needs a base that is an
   ancestor of the head. One commit on main after the last merge is enough to stop it (run
   53279533012). On the day: merge main, stamp, and hold main until the candidate is on it.
6. **Two branches of row 1206 were in neither line.** Both are merged now. `stable-docs` has the
   amendments of spec 011. `stable-small` has the key-format test that compares with the last stable
   release; before, `test/keys/validity/trees.ts` took the newest tag `squeal--v*`, which is a beta.
   Its job `installer` in `rust-parity.yml` is left out: it expects exactly 68 tests, and `rust.yml`
   has the job. Since that branch, the tests of `install-sh-rust.test.ts` that need the Rust program
   are skipped unless `SQUEAL_BIN` names it. So both steps in `rust.yml` that run them now name it.
   One consequence: 0.1.812 has the recorder 7, node:test 12 and Vitest 3, and the betas have 10, 14
   and 4. So on this branch the test cannot ask for the raise to 11 that row 032-1424 needs. That
   raise must be in the line of the betas before it comes here, as the checklist below says.

These fit together: `--recover` in both languages knows the way back `rollback/0.1.812`; the release
line's changes to `record_switch` go through the journal of row 1229; Codex runtimes that only
forward are left out of the switch; the bundle's manifest has the same form, so the kept bundles
still pass their check; and no function of `install.sh` has the name of another.

## Checks

| Run | Tree | Result |
|---|---|---|
| 53279174507 | `abca645d67` | fmt, clippy, lint, typecheck and bundles passed. `update::`: 126 of 126. Install, harness and bench tests: 2,869 passed, 34 skipped, 2 failed. `install-sh-rust.test.ts`: 136 passed, 1 skipped, 22 minutes. |
| 53279533012 | the same with the stamp 0.2.0 | lint, typecheck, build, clippy and 53 release tests passed. The installer jobs stopped at the stamp, see finding 5. |
| 53280834059 | the same, base of the stamp fixed | lint, typecheck, build, clippy and the release tests passed. Installer job as it is: 41 and 48 tests failed. With the comparison packages: `install-sh-rust.test.ts` 136 passed, 1 skipped, 23 minutes; `update::` 126 of 126. |

The two failures come from the set-up of the run. `stable-rust-install.test.ts`, "a switch killed at
any write", had no tag `squeal--v0.1.812` in a shallow checkout; it passes in the stamped run, with
all tags. `pytest-bundle.test.ts` had no `uv`. Not run yet: the full `rust.yml`, `rust-parity.yml`
and `ci.yml`.

After the merge of beta.270's line, here: `pnpm run build` changes no bundle; lint, typecheck, fmt and the
board and private checks pass. On `b034a3d978`, also here: clippy of cli, daemon and engine with the
dev-harness is clean, and `update::` passes 126 of 126, none left out. The full runs are still to come.

## What a stable release still needs

| What | Where |
|---|---|
| One install with the stamped `install.sh` | by hand on a fresh computer before the release: install, a start of Squeal, the way back to 0.1.812. No job does it, see finding 1. |
| The stamp 0.2.0 | `node scripts/prepare-version.ts origin/main 0.2.0`, commit, then the same with `--check`. It writes `package.json`, `install.sh`, seven manifests and the bundles. |
| The Codex adapter | `plugins/codex/.codex-plugin/plugin.json` stays at 1.0.4, and its seed at 0.1.368. The merges do not change `plugins/codex`, so there is nothing to raise. |
| Recorder 10 to 11, once | see "The recorder from 10 to 11": with the next beta after beta.270. |
| The sentence on globs | `plugins/{claude-code,antigravity,codex-runtime,pi}/skills/squeal/references/policy.md:30`, `inputs`: "A glob also takes files that Git ignores, if it names their folder before its first `**` (`dist/**`, not `**/*.js`). Above 10,000 such files no result of these tests is saved." |
| The flags of `squeal update` | `--yes`, `--check`, `--rollback`, `--prerelease`, `--version` and `--source` are missing: `reference/commands.json` has `"flags": []`, and `references/catalog.md` of the plugins follows. |
| README, "Install" and "Setup, update, and uninstall" | `README.md` does not name the supported systems (Linux and macOS, x64 and arm64), the Rust program, or the way back to 0.1.812. The READMEs of the plugins do not either. |
| The name `0.2.0-beta.104` | `install.sh:290`, `:437` and `:3291`, `src/harness/antigravity/build.ts:76`. Rules for one old beta, without effect at 0.2.0. Can stay. |

## The recorder from 10 to 11

A plan, not built. Read in the code; the costs are not measured.

**Why now.** Row 032-1424 makes the source of a folder copy an input as a whole. Before it, a test
that copies a fixture folder and cleans up keeps its pass after a change in that folder, in beta.268
and mostly in 0.1.812. The key-format test refuses the repair without the raise, and is right: only
new keys drop the passes that are already saved. They also drop those of [032-1380](032-1380.md).

**What moves.**

| Version | Now | Then | Where |
|---|---|---|---|
| `RECORDER_VERSION` | 10 | 11 | `src/runners/observe/runtime.ts:20`. In the keys of Vitest and Jest with `observe.runtimeInputs` on, which is the default. |
| `NODE_TEST_ADAPTER_VERSION` | 14 | 15 | `src/runners/node-test/version.ts:46`. Its keys do not hold the recorder's version. |
| `VITEST_ADAPTER_VERSION` | 4 | 5 | `src/runners/vitest/version.ts:12`. For projects with the option off: `squeal ci record` still records there (found at the raise to 8). |
| The same numbers for CI | | | `rust/crates/squeal-ci/src/versions.rs`: `VITEST`, `OBSERVED_VITEST`, `NODE_TEST`, `RECORDER` |
| `PYTEST_ADAPTER_VERSION`, `JEST_ADAPTER_VERSION` | 4, 1 | stay | pytest has a recorder of its own. They move only if the record is emptied. |

**What a user pays.** Each test file runs once more per clone, not per worktree. With
`baseline.onStart: "lookup-only"`, the default, nothing starts by itself: a file runs when an edit
reaches it or somebody asks, and until then a status calls it unknown. With
`"lookup-then-run-missing"` all of them run in the background after the first start. A user of 0.1.812
pays nothing extra for Vitest and node:test, as 0.2 has new keys for these anyway. A failure that was
told stays known.

**CI.** A project pins Squeal's action by commit. Results that an older beta exports no longer match:
`versions::current` refuses them, for import, `select` and `--carry`. Nothing wrong comes in, but
nothing is saved either until the pin moves. The shortest gap has this order:

1. Before the beta: a pull request in the project that moves the pin, ready but not merged, since it
   needs the commit of the beta's tag. Squawk pins beta.250 at five places of its `ci.yml`.
2. The beta is published, its commit goes into the pull request, and the human merges. The run of the
   merge queue already uses the new pin and publishes the first results with the new keys.
3. When `refs/squeal/<sha>` of that merge is there: update the computers. A worktree that starts from
   that main, or merges it, takes CI's results at its next start and runs almost nothing.

In between, computers still on the older beta keep what they have and only miss CI's results for the
newest commits of main. That is one run of the queue. The other way round, computers first, each of
them runs all its tests itself. A worktree that stays on an older main has no CI results until it
merges main, in either order.

**Reading the results of both versions for a while: not safe.** An old pass does not say that an
input is missing, and that is the fault. For a copied folder the row holds only the folder's name, as
for a test that just asks whether it exists. For 032-1380 it shows nothing at all. So each old pass
taken over can be one of the wrong ones. Old failures are not lost either way.

**The job that empties the record of reads: advised against.** It is not needed for the raise. It would take out names that
no test reads any more (a third of the record is files that are gone). But:

- The record is how an edit of a file that a test only reads finds that test. Once it is empty, and
  with "lookup-only", such an edit starts nothing until each test has run once.
- The way back becomes unsafe: the older beta would make its old keys without these reads, and one of
  them can be a pass from before the read was known. So the saved results would have to go too.
- pytest and Jest would need new versions as well. For a user of 0.1.812 with pytest that is one
  more run of everything.

Without it the long record stays as it is: more runs than needed, no wrong result. If it is wanted
all the same, the job runs before the daemon is ready, as `results/upgrade.rs` does for 032-1108, with
a mark of its own. It deletes the four `observed*` families and the saved results, and sets the files
to pending. To check first: a daemon of 0.1.812 in another worktree of the same clone.

**Which beta.** The next one after beta.270, with row 032-1424 and any other open change to
`src/runners/observe` (row 032-1437 is one), so that there is one raise and not two. Checks: a used
store of a beta and one of 0.1.812, each with an old wrong pass of a copied folder that must be gone;
an export of beta.250 that must be refused; the way back to the beta before.

### Checklist

Decided 2027-01-02: no emptying of the record, no reading of both versions. N is the beta's number.

Before the beta is cut:

- [ ] The repairs of 032-1424 (copied folder) and 032-1437 are in the line, each reviewed.
- [ ] `RECORDER_VERSION` 11, `NODE_TEST_ADAPTER_VERSION` 15, `VITEST_ADAPTER_VERSION` 5, each with a
      sentence of why in its comment; the four numbers in `squeal-ci/src/versions.rs`.
- [ ] `pnpm run build`, the bundles committed. `test/keys` on both Nodes, `squeal-ci` whole, and the
      engine test `assembly::later_names`.
- [ ] A used store of beta.270 and one of 0.1.812, each with an old pass of a test that copies a
      folder: change a file of the folder, update, ask. The answer must not be the old pass.
- [ ] A failure told before the update is not told again after it.
- [ ] An export of beta.250 is refused: nothing imported, and `squeal ci select` plans everything.
- [ ] The way back to beta.270: its own old results are there again, and no new one is taken.
- [ ] Release notes: each test runs once more; move the pin in CI first, then update the computers.
- [ ] The project's pull request for the pin is ready as files: the pins, the guard that checks them,
      the CI guide. Not opened: it needs the commit of the tag.

On the day, in this order:

1. [ ] Publish beta N. Note the commit: `git rev-parse 'squeal--v0.2.0-beta.N^{commit}'`.
2. [ ] Put commit and version into the pull request and open it.
3. [ ] One CI run with recording outside the merge queue. The checks of a pull request do not record,
       and a fault of the recorder took such a pull request out of the queue once (beta.249).
4. [ ] A human merges it. Wait until the merge queue's run is green.
5. [ ] `git ls-remote origin 'refs/squeal/<sha of the merge>'` prints a line. If it is missing after
       15 minutes, read the export job before you go on.
6. [ ] One computer first: update, start Squeal in a fresh worktree from that main, `squeal status`.
       Most tests must be current from CI. If all are unknown, stop: do not update the others.
7. [ ] Update the other computers. Tell open sessions: merge main to get CI's results.

If the beta has to go back: the computers first, then revert the pull request.
