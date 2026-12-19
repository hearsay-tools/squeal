# Wave 11a-1 review: FAIL

**3 proven blockers, 1 nonblocking should-fix, 0 nits.** Candidate `a1ba1cc6c4154559170187d894aaf06a0a99807c` against `5e47e9589e02fa4fcdf6fffde0255bc7e05a30cb`, rows 032-334 to 032-336. The workspace test target no longer compiles. Setup loses a gate and a Codex repair action.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w11a-1; git ls-remote origin refs/heads/cand/032w11a-1`: all three returned the candidate SHA. `git diff --stat 5e47e9589e..HEAD`: 96 files, +14476/-238. `git diff --check 5e47e9589e..HEAD` and `git status --short`: empty, including after the probes.
- `pnpm install --frozen-lockfile` completed with pnpm 12.15.0. `pnpm run lint`: 5526 files, 3 warnings, 2 infos. `pnpm run typecheck`, `pnpm run build` and `(cd rust && cargo fmt --check)` exited 0.
- `squeal status --wait 60000 rust/crates/squeal-{cli,ci,code,status,ps} test/cli/setup/codex-runtime.test.ts test/contracts/cli/cli.parity.test.ts`: revision 10, both selected TS files current, no known failures. No Rust verdict. At revision 11, the review file selected no tests and both TS files remained current. Worktree: 1 unknown of 2900. `squeal hold -- pnpm exec vitest run test/cli/setup/codex-runtime.test.ts`: 1 file, 6 passed. No local full suite. No step 6c benchmark for this CLI slice.
- `gh run list --commit a1ba1cc6c4154559170187d894aaf06a0a99807c`, `gh run view 50464296449 --log-failed`, `gh run view 50464296440 --json jobs`: Private material `50464296398` passed. Rust `50464296449` failed on all three platforms (B1). Rust parity `50464296440` passed, including Node 22.19.0 CLI parity. **Unverified:** full Rust tests beyond the compile failure and a fresh full CLI parity run on Node 26. No full TS job listed.
- Compared the coordinator's debug `squeal` (`git diff 11ecd0bf87..HEAD -- rust` empty) against `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs` built here. Node 26.13.0 unless noted, `SQUEAL_TEST_NOW_MS=5000`, disposable repositories and isolated HOME, harness homes, XDG and PATH. No live harness or store used for probes.

## Blockers

### B1. Proven: a downstream test still expects a non-nullable revision (032-334)

`rust/crates/squeal-code/src/report.rs:31` changes `ReportFunction.changed_at` to `Option<i64>`. `rust/crates/squeal-code-pass/tests/code_pass/store.rs:148` still uses `assert_eq!(f.changed_at, 7)`. The CLI builds, but `cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` fails with `E0308: expected Option<i64>, found integer`, exit 101 on Ubuntu x64, Ubuntu ARM and macOS 26. This is a compilation failure, not a lint preference.

Keep the assertion on the recorded revision with `Some(7)`. Run the `squeal-code-pass` test target and workspace all-target Clippy, not just `-p squeal-cli`.

### B2. Proven: `Verification: run` loses an actionable gate (032-336)

In a fresh Git repo, stage `AGENTS.md` containing one line: ``Verification: run `npm test`.`` Run `setup --plan --json` and `init --gate AGENTS.md:1=reword` with each CLI in a separate copy.

| CLI | Plan | Apply |
| --- | --- | --- |
| TS, both Node 22.19.0 and 26.13.0 | `gates[0].id = "AGENTS.md:1"`, no mentions | Exit 0, rewrites to `squeal run --all --wait 110000` with the original fallback |
| Rust | `gates: []`, one mention | Exit 1, `no gate line AGENTS.md:1`, file unchanged |

Also reproduced on Node 26 with ``**Verification:** Run `npm test`.`` and ``Verification: Run `npx vitest run` before committing.`` `rust/crates/squeal-cli/src/setup/gates.rs:119-125` consumes the `verification:` branch, then rejects the whole instruction if the next character is not a backtick. `src/cli/setup/gates.ts:38-40` can still match the labelled imperative. Try the direct code-span form only when it applies, otherwise evaluate the normal imperative from the original prefix. Test both JSON classification and the explicit edit. Keep the negation and example exclusions.

### B3. Proven: setup cannot repair a missing Codex runtime (032-336)

In a temporary home put a `codex` stub on PATH and a cached fixed plugin in `.codex/plugins/cache/hearsay/squeal/1.0.0` with `.codex-plugin/plugin.json`, `hooks/hooks.json`, an empty `seed/` and no current runtime. `setup --plan --json` agrees on `codexRuntime.state = "not-ready"`. Run `setup --yes --harness codex --block none --no-trust --no-warmup`. Rust exits 1 with `this native build does not download one`. Following its suggested `codex-runtime update --plugin-root <root>` exits 2, `unknown command "codex-runtime"`.

`rust/crates/squeal-cli/src/setup/flow.rs:36-38` calls `init/codex/runtime.rs:92-110`, which only selects locally. `src/cli/setup/codex-runtime.ts:85-108` tries one bounded update when local selection fails, then selects again. `test/cli/setup/codex-runtime.test.ts:111-124` verifies a failed transport and a successful repair with the new current version and exit 0. No live download needed. `init/codex/NOTES.md` records this, but D15 protects actions and remedies. The row permits a warmup stub, not a repair stub.

Wire the missing-runtime branch to the bounded, verified update and reselect path. Ensure the advertised repair command works. Cover complete seed (no request), successful repair and failed transport in isolated fixtures. If postponing this work, obtain an explicit scope exception with an owner and deadline before treating the gap as accepted.

## Should-fix

**S1. Plausible long-reader risk, not a blocker (032-334, D8).** `rust/crates/squeal-cli/src/why/mod.rs:49-64,175-177` resolves logs inside `with_store`. `why/log.rs:60-89,115-126` caps displayed lines at 200 but reads the entire file to count them. In the `basic` fixture under WAL, I wrote 160,000 tagged lines to `runs/run/vitest.log`, ran `why adds --include-logs --json`, and committed an unrelated meta update once the log opened. A zero-timeout `PRAGMA wal_checkpoint(TRUNCATE)` returned `(1,3,2)` during the scan and `(0,0,0)` after. The command finished in 55 ms and counted all lines. No production stall or data loss shown. Consider capturing producer identity and log paths in the snapshot, then reading log content after releasing it. Keep the producer and line-count tests.

## Nits

None.

## What fits

- `tests/store_commands/fixture.py` with `basic` and `history`: 15 JSON/exit comparisons per fixture matched, including `why` with logs, ambiguity, missing and replaced results, `lint --changed`, `code src` with `--changed` or `--told`, and `failures` with worktree, grouping and limit filters. Setting `store.sqlite` to version 2 gave exit 1 and `store-newer` on all four reads. Export refused it too.
- On a temporary passing file with two results, TS and Rust `export --out` produced identical decompressed bytes. Native dry import into an empty repository created no store. Real import added two results, then dry and repeated import reported zero new and two held. The main database bytes stayed unchanged on the second dry run. SQLite WAL sidecars changed on close. No live-daemon transfer exercised.
- Single-word reference command help and `reach`/`remote` matched TS. Reviewed `ps` text against the snapshot renderer, command path precedence against the four harness tests, and the two `ci-export-withheld` fixture adapters against `CI_CASES`. No comparator edits. No new lockfile packages, unsafe code or forbidden TLS dependencies in the diff.
- Plan JSON matched for empty, Vitest, pytest, node:test and missing-Jest projects. With the real Jest 30 fixture installed via `test/helpers/jest-env.ts`, single, mixed and five-inline-project plans also matched. Non-TTY refusal, Claude default init, Antigravity init and explicit Claude `setup --yes --no-warmup` matched exits and changed paths.

## Next-wave inputs

Recheck B1 to B3 on the replacement SHA. Preserve the D8 five-second read budget, keep daemon calls outside SQLite transactions and never fall back to local import after daemon acceptance. For 11a-3 wire `flow::warmup` after Codex preparation and before the diff, respecting `--no-warmup` and prior failure. `code --base` stays with 032-342. Keep the existing command-path gaps narrow.
