FAIL 79ab859465d7bad7e92285c6161344738bc98997

# 032-899, second review

One proven blocker. Base `fd5c449e0c6a08b81dbcae2f36ec51e3fd415540`, four commits. The ten correct answers lost in round one are back. All nine commands that previously hid an unknown file now run. A missing filter directory still lets the hook stop a command that would run six unknown files.

## B1. Unknown directory: a single current file stands in for seven

`src/runners/vitest/environment.ts:52` and `:74` omit `filtersFrom` when the directory is outside the worktree. `rust/crates/squeal-hooks/src/before/files.rs:97` substitutes the worktree root. Lines 106-142 try stripping common subdirectories and reject only additional matches found that way. A parent directory is not among those guesses. Neither the file list nor the absence of an additional guessed match proves an exact selection.

Reproduced on the rebuilt candidate with Vitest 5.0.3. Use a Git repository named `bboutside2`. Set `testCommand.denyWhenCurrent: true`, `baseline.onStart: "lookup-only"`, coverage and complexity off. In `vitest.config.mjs` use:

```js
export default {
  test: { dir: "..", include: ["bboutside2/app/**/*.test.mjs"], maxWorkers: 1, cache: false }
};
```

Each file contains `import {it,expect} from "vitest"; it("plain",()=>expect(1).toBe(1))`.

| Files | State before the command |
| --- | --- |
| `app/x/side.test.mjs` | current, pass |
| `app/t/a.test.mjs`, `app/x/t/a.test.mjs`, `app/t/b.test.mjs` | unknown |
| `app/spec/c.test.mjs`, `app/x/spec/c.test.mjs`, `app/mid/app/t/a.test.mjs` | unknown |

1. Start the daemon and wait for listing. Run `squeal run tests app/x/side.test.mjs --wait 60000`. `squeal status --json` with all seven paths reported the states above.
2. From the repository root, register a fresh Claude Code SessionStart. Send Bash `vitest run side` to PreToolUse. It returned `deny` with `the 1 test file it runs (app/x/side.test.mjs): 2 checks passed, no known failures`. The second attempt in that session was allowed.
3. Plain `vitest run side --no-cache --reporter=json` exited 0 and ran **all seven**. Every path from `..` contains `side` in `bboutside2`. The hook omitted all six unknown files. With all seven current the same mismatch occurred in `bboutside` with its corresponding include.

The fallback can also name too many files. With the candidate's checked-in host (no field), the six original files, `test.dir: "app"` and `include: ["**/*.test.mjs"]`, `vitest run ap` was denied for all six. Plain Vitest ran only `app/mid/app/t/a.test.mjs`. The rebuilt host correctly named one for that in-tree directory. Beta.134 already had this overmatch. B1 does not depend on using an old bundle.

**Bounded fix:** When there are filters and the matching project has no `filtersFrom`, leave the command runnable. Keep the known empty string distinct from an absent field. Keep the unfiltered and known-directory paths. Cover both directions of the mismatch above and the ten preserved answers.

## Required runs

All builds and test runs used the owned Linux boat sandbox. I compared the actual hook decision and complete list of names to plain Vitest's JSON `testResults` paths, using `--no-cache --reporter=json --outputFile=<report>` for the oracle. Each comparison used a fresh session. The three runs below are separate from the B1 probes.

1. **284 commands, 150 denials, zero unequal denials.** Vitest 5.0.3 with default root, own root, test.root, test.dir, nested root, a project by folder, two projects with `dir` set to `app` and `lib/cases`. Also Vitest 4.1.12 with test.dir. Included the exact ten commands in `row-899.md`, seeded variations, multiple filters, `--root`, `--dir`, `--project`, `../`, absolute, trailing slash, case, a subfolder cwd and `cd app && vitest run t/a.test.mjs`. Plain runs: 250 exit 0, 34 exit 1 (no matches or rejected options/project selections), none of the latter denied. The two-project fixture allowed all 32 commands. `--project web`, `--project=lib` and both projects selected three, one and eight files respectively in the directed cases. Sixteen of the 284 commands used two current and four unknown files. The ordinary root still got three exact answers. The three overridden roots allowed all full, `./` and absolute forms.
2. **Config edits and old reports.** Registered before each write, then immediately sent `vitest run app/t/a.test.mjs` without an intervening status or plain run. Switching test.dir from `.` to `app` and back twice gave allow, two, three, two files. After settlement the answers were three, two, three, two, all exact. In a separate installed repository I ran beta.134 → candidate → beta.134 → candidate → stable 0.1.812 → candidate on one SQLite store. The first beta run's 12 result rows remained alongside 12 new rows at the first upgrade, verified by run ID. This proves coexistence, not reuse. The directory comes from live discovery. Each candidate visit answered `app/t/a.test.mjs`, `ap`, `t/a.test.mjs` with three, one, three files. Both older versions gave two, six, three. Each rollback ran an edit to `app/t/b.test.mjs` and returned to six current files. No store reset was needed. An extra mixed-version probe (candidate daemon with beta.134 host) had no inventory and supplied no selection evidence.
3. **Two linked worktrees**, same clone, one store, two worktree rows. Checked the daemon's socket peer PID. With test.dir `app` versus `.`, plain `vitest run app/t/a.test.mjs` ran three versus two files, `vitest run ap` one versus six. Alternating the trees, only the second started tree answered. Reversing startup order gave the other tree's three-file answer twice. No denial used the other tree's selection.

## Verification

SHA-256 of `/proc/<daemon pid>/exe` matched each launched executable. Stable runs under Node. Candidate `--version` printed `0.2.0-beta.81`; the source commit and hashes identify the build.

| Build | Running executable | Runner host `cli/squeal.mjs` |
| --- | --- | --- |
| Candidate, rebuilt | `3c92bcf8b7300ca683fe531f788733df580b29b8d4997b755090b21cadac1634` | `3ac813a08ce67d92909d5db3049bef665c42250408bb64e394e165e7a084050f` |
| beta.134 `f217db6b11` | `f4d7a77a6f94ae32594437ff07dc44a03699fe81c1bd23b0b997ff063420bd55` | `ed805081abf466a398a94e8eb2c33276dcd3b276e93227a6a4ec17588e64c21b` |
| Stable 0.1.812 | `0adde40d1b7dfa57c8bc83cbc319758c3ec6ebba21363bb2fa752ea6b267ad1b` | `a5922d525ecf968eb4dae2c34046779412aaec7badf22dfe9eab51bc83dadbb5` |

- `cargo build --locked -p squeal-cli -j 4` succeeded with a fresh target. The first attempt shared beta.134 artifacts and failed on `squeal_store::result_set`.
- `pnpm install --frozen-lockfile` and `pnpm run build` succeeded. Build changed 11 generated plugin files. I saved the rebuilt host separately, verified `filtersFrom` in it and restored generated files in the sandbox. The checked-in host SHA-256 was `cffa16576a7ad4df26c15f38ed786edef3f6d596472bc2656ff01ec20795211c`.
- `pnpm run lint`: three warnings, two infos. `pnpm run typecheck`: no diagnostics. `pnpm exec vitest run test/runners/vitest/filters-from.test.ts`: 16 passed each on Node 26.13.0 and 22.19.0. `cargo test --locked -p squeal-hooks --test hooks before -j 4`: 18 passed. `SQUEAL_NODE=<node26> cargo test --locked -p squeal-daemon --test hooks_and_settlement commands -j 4 -- --include-ignored`: six passed. Other generated plugin changes were still present during these focused checks. Final sandbox source status was clean.
- `gh run list --commit <candidate> --json name,status,conclusion`: `[]`. No exact-head CI evidence. No full repository suite, benchmark, other operating system, harness beyond Claude Code or separate base build was run. No performance claim.
- `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/row-899-b.md` exited 3 after 60 s. Remote dormant, tests not listed. No affected-test verdict for this document.
