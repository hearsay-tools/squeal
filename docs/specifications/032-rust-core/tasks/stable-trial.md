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

`pnpm run build` changes no bundle after the merges. Main brings no product change: only bench,
tests and pages.

| Conflict | Settled |
|---|---|
| `.github/workflows/rust.yml` | Both lists of paths: `install.sh`, `test/cli/install-sh-rust.test.ts` and `scripts/ci-comparison.sh`. |
| `test/cli/install-sh-rust.test.ts` | The line's kill tests, split in parts of 300 s each. The release line's 900 s stay for the first switch. |
| `test/bench/beta-check-boat.test.ts` | The line's test of the load and main's four counts of trees: both. |
| Pages 032-1332, 1376 and 1390 | As on main. |
| Pages 032-706, 1162 and 1395 | As on the line, where the text is newer. |

## Findings

Read in the code, except where a run is named.

1. **The job `installer` has no comparison packages.** `rust.yml`, job "Installer with the Rust
   program" (032-1260), came with the betas. The release line gave `scripts/ci-comparison.sh start`
   to every other job that runs tests against the TypeScript version, not to this one, which it did
   not know. On a tree with the stamp 0.2.0 the packages in `plugins/` forward to Rust, so there is
   no TypeScript version to compare with. See "Checks" for the run that tries both.
2. **A session can miss why it has no results.** Row 1232 made a session start say "No results in
   this session: `<name>` differs". It marks the sentence as told before it is printed
   (`squeal-cli/src/hook/provider.rs`, `prepare`; `squeal-daemon/src/waiter_lock/hung.rs`,
   `tell_differs`). The release line registers a session in the background after an install
   (`src/harness/native-install.ts`, `SQUEAL_BACKGROUND_REGISTRATION`), with its output closed. So
   the mark is set and nobody heard the sentence. Every later start of that session is silent.
   `tell_full`, for a full list of sessions, has the same order. Repair: a background registration
   does not set these marks. The next start of the session then says it.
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
6. **Two branches of row 1206 are in neither line.** Both merge without a conflict.
   `cez/60735288-stable-docs` has the amendments of spec 011. `cez/60735288-stable-small` has the
   key-format test that compares with the last stable release. Without it
   `test/keys/validity/trees.ts` takes the newest tag `squeal--v*`, which is a beta. Leave out its
   job `installer` in `rust-parity.yml`: it expects exactly 68 tests, and `rust.yml` has the job now.

These fit together: `--recover` in both languages knows the way back `rollback/0.1.812`; the release
line's changes to `record_switch` go through the journal of row 1229; Codex runtimes that only
forward are left out of the switch; the bundle's manifest has the same form, so the kept bundles
still pass their check; and no function of `install.sh` has the name of another.

## Checks

| Run | Tree | Result |
|---|---|---|
| 53279174507 | `abca645d67` | fmt, clippy, lint, typecheck and bundles passed. `update::`: 126 of 126. Install, harness and bench tests: 2,869 passed, 34 skipped, 2 failed. |
| 53279533012 | the same with the stamp 0.2.0 | lint, typecheck, build, clippy and 53 release tests passed. The installer jobs stopped at the stamp, see finding 5. |
| 53280834059 | the same, base of the stamp fixed | pending |

The two failures come from the set-up of the run. `stable-rust-install.test.ts`, "a switch killed at
any write", had no tag `squeal--v0.1.812` in a shallow checkout; it passes in the stamped run, with
all tags. `pytest-bundle.test.ts` had no `uv`. Not run yet: the full `rust.yml`, `rust-parity.yml`
and `ci.yml`.

## What a stable release still needs

| What | Where |
|---|---|
| Findings 1 and 2 | above |
| The stamp 0.2.0 | `node scripts/prepare-version.ts origin/main 0.2.0`, commit, then the same with `--check`. It writes `package.json`, `install.sh`, seven manifests and the bundles. |
| The Codex adapter | `plugins/codex/.codex-plugin/plugin.json` stays at 1.0.4, and its seed at 0.1.368. The merges do not change `plugins/codex`, so there is nothing to raise. |
| Recorder 10 to 11, once | `src/runners/observe/runtime.ts:20` (0.1.812 has 7). The raise alone does not empty the record: it needs a job that runs once before the daemon is ready, and new versions of the node:test and pytest adapters in the same beta. See [032-1417](032-1417.md#emptying-the-record-once), with one open question about an older daemon beside it. It belongs in a beta before the candidate. |
| The sentence on globs | `plugins/{claude-code,antigravity,codex-runtime,pi}/skills/squeal/references/policy.md:30`, `inputs`: "A glob also takes files that Git ignores, if it names their folder before its first `**` (`dist/**`, not `**/*.js`). Above 10,000 such files no result of these tests is saved." |
| The flags of `squeal update` | `--yes`, `--check`, `--rollback`, `--prerelease`, `--version` and `--source` are missing: `reference/commands.json` has `"flags": []`, and `references/catalog.md` of the plugins follows. |
| README, "Install" and "Setup, update, and uninstall" | `README.md` does not name the supported systems (Linux and macOS, x64 and arm64), the Rust program, or the way back to 0.1.812. The READMEs of the plugins do not either. |
| Spec 011, C1 to C3, step 5, `inputs`, K4, K5 and K10 | on `cez/60735288-stable-docs`, ready to merge |
| Spec 011, C15, "Focused checks" | not written. The text describes a run of the named checks alone. In Rust `--check` runs the whole file and reads the named checks from its stored result: exit 1 when one of them failed, otherwise 3 (`squeal-cli/src/status_wait/NOTES.md`, "D15 differences and bounds"). |
| The key-format test | on `cez/60735288-stable-small`, see finding 6 |
| The name `0.2.0-beta.104` | `install.sh:290`, `:437` and `:3291`, `src/harness/antigravity/build.ts:76`. Rules for one old beta, without effect at 0.2.0. Can stay. |
