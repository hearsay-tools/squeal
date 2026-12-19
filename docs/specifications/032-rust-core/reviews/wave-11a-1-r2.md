# Wave 11a-1 R2 review: FAIL

**1 proven blocker, 1 separate CI note, 0 nits.** Candidate `5eb3719836882321652b8de9c97c04fe4b8e8c5f`, repair range `a1ba1cc6c4..5eb3719836`. B1, B3 and S1 are resolved. B2's labelled imperatives now work, but the rewritten direct branch and the first case in its new test disagree with TypeScript on an editable gate.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w11a-1-r2; git ls-remote origin refs/heads/cand/032w11a-1-r2`: all three matched the candidate. `git diff --stat a1ba1cc6c4..HEAD`: 26 files, +1584/-110. `git diff --check a1ba1cc6c4..HEAD` and `git status --short`: empty, including after the probes.
- `pnpm install --frozen-lockfile` completed with pnpm 12.15.0. `pnpm run lint`: 5520 files, 3 warnings, 2 infos, exit 0. `pnpm run typecheck`, `pnpm run build` and `(cd rust && ~/.cargo/bin/cargo fmt --check)` exited 0.
- `gh run list --commit 5eb3719836882321652b8de9c97c04fe4b8e8c5f`, `gh run view <id> --json jobs`, `gh api repos/{owner}/{repo}/actions/jobs/155719991354/logs`: Private material `50467224371` passed. Rust `50467224392`: `cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` passed on Ubuntu x64, Ubuntu ARM and macOS 26. Workspace tests passed on both Ubuntu jobs. The macOS test step failed after Clippy (see CI note). Rust parity `50467224412`: Node 22.19.0 `SQUEAL_BIN=... pnpm exec vitest run test/contracts/cli/` passed, overall run pending. No full TS job listed. No local full suite or step 6c benchmark for this CLI repair.
- `squeal status --wait 60000 rust/crates/squeal-{cli,ci,code-pass} test/cli/{setup/,}codex-runtime.test.ts test/contracts/cli/cli.parity.test.ts`: startup timeout, then 3 TS files current, no Rust verdict. Naming just the TS files, then `test/cli/setup/gates{,-allow-list}.test.ts` with both runtime files: revision 7, all selected files current, no known failures. The review file selected no tests at revision 8. Worktree: 1 unknown of 2900. The ordinary parity test skips without `SQUEAL_BIN`. A full Node 26 CLI parity run was not independently verified.
- Differential probes used the coordinator's fresh debug binary at this SHA and `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs` built here. Node 26.13.0 unless noted, `SQUEAL_TEST_NOW_MS=5000`, disposable repositories and isolated HOME, CODEX_HOME, Claude and XDG directories. No live Codex, download, trust or user-store writes.

## Blocker

### B2, 032-336. Proven: a single direct test span becomes editable

Stage an `AGENTS.md` containing only ``Verification: `npm test`.`` in a fresh `git init` repository. Run `setup --plan --json`, then `init --gate AGENTS.md:1=reword`. Restore the input before each CLI.

| CLI | Plan | Apply |
| --- | --- | --- |
| TypeScript, Node 22.19.0 and 26.13.0 | 0 gates, 1 mention | Exit 1, `no gate line AGENTS.md:1`, unchanged |
| Rust R2 | 1 gate, 0 mentions | Exit 0, rewrites the command and adds the fallback |

`src/cli/setup/gates.ts:208-212,273-274` tests the sentence prefix **ending before** the command's opening backtick. The `Verification:` lookahead at line 39 can see an earlier code span, not the command itself. `rust/crates/squeal-cli/src/setup/gates.rs:119-126` instead checks the full remaining line at 124. The single-span difference was also possible in R1. It is in this repair because R2 rewrites that branch and newly requires this exact plan and edit at `rust/crates/squeal-cli/tests/setup/choices.rs:248,262-270`. D15 protects machine output, exit and side effects, not just the intended reading of the label.

Check the direct lookahead on `prefix[m.end()..]`. Keep the imperative fallback. Change the positive direct fixture to ``Verification: `npm run lint`, `npm test`.`` (both CLIs return one gate and exit 0). Add the single-span case as a mention and assert exit 1 and unchanged bytes on explicit reword. No TypeScript or comparator change needed.

## Separate CI note

**Proven failure, plausible cause (032-336).** `gh run view 50467224392 --log-failed`: macOS 26, `cargo test --locked --features squeal-daemon/daemon-allocator`, exit 101. The CLI target reported `106 passed; 1 failed`. `setup::codex::launcher_config_names_the_plugin_beside_the_binary_and_writes_nothing` failed at `rust/crates/squeal-cli/tests/setup/codex.rs:113`. The command exports `PLUGIN_ROOT` under `/var/folders/…`, while line 82 expects the canonical path. `src/init/codex/launcher.rs:17` in that crate walks `current_exe()` without resolving aliases. Check `/var` versus `/private/var` on macOS and resolve the executable before walking if confirmed. Preserve the environment spelling of `PLUGIN_DATA`. This assertion and launcher predate the repair delta, so this is not a second R2 blocker. The candidate CI is still red.

## Should-fix and nits

None beyond the CI note.

## What fits

- **B1.** `rust/crates/squeal-code-pass/tests/code_pass/store.rs:148` now asserts `Some(7)`. The Ubuntu x64 job logged `code_pass::store::read_back_with_slice_one ... ok`. No all-target compilation failure remains.
- **B2, original cases.** Plan JSON and edited bytes matched on ``Verification: run `npm test`.``, ``**Verification:** Run `npm test`.`` and ``Verification: Run `npx vitest run` before committing.`` The negation and example lines stayed mentions. On both Node versions, both npm imperatives applied with exit 0 and the excluded lines refused reword with exit 1. The new Rust test passes in CI but is not a TS comparison.
- **B3.** `setup/flow.rs:36` reaches `init/codex/runtime.rs::prepare` before warmup. With an empty seed, `setup --yes --harness codex --block none --no-trust --no-warmup` on a stubbed 503 exited 1 with no current record. Serving `packRuntime('plugins/codex-runtime')` and its descriptor via a PATH stub for curl, the next apply made one listing request and two exact-tag requests, exited 0 and printed `Codex runtime 0.1.812 ready (current)`. All 66 retained files matched the built tree byte for byte. A complete seed made no request and no pin. `codex-runtime ensure`, read-only `status --json`, pinned status text, help and usage probes matched TS on the same fixtures.
- **B3 bounds and contention.** The 120 s deadline covers lock wait, HTTPS downloads and admission to selection, not completion of synchronous cleanup. `update.lock.sqlite` and `current.json.sqlite` use separate `BEGIN EXCLUSIVE` transactions. A held update lock suppressed a due background request. A held selection lock returned `selection-busy` and kept 0.1.812, then retry selected 0.1.813. Bad digest, changed file, invalid gzip, mode and path fixtures all failed without replacing 0.1.812. `release.rs` checks compressed SHA-256 before `artifact.rs` inflates up to 192 MiB and verifies inventory hashes before staging. CI logged `codec::output_limit_spans_members_and_allows_exact_boundary ... ok` and all seven `setup::codex::runtime` tests passed. `git diff a1ba1cc6c4..HEAD -- rust/Cargo.lock` adds only an edge to existing `base64`; `rg 'openssl-sys|native-tls' rust/Cargo.lock` found neither. No new unsafe block. The documented curl and Node PATH requirements remain.
- **S1.** `why/mod.rs:49-73` fills the reserved log fields after `with_store` returns. JSON and exit matched for `why <query> --include-logs --json` on `adds`, `subtracts`, `missing` and `suite` for both `basic` and `history` fixtures. With 160,000 tagged lines, after observing the open log descriptor I committed an unrelated meta update. Zero-timeout `PRAGMA wal_checkpoint(TRUNCATE)` returned `(0,0,0)` while the descriptor was still open in **both** cases. Both counted 160,000, displayed 200, and `history` kept `fromProducer: true`.

## Next-wave inputs

Recheck the direct, multi-span, imperative and exclusion matrix on the replacement SHA, including the actual edit. Preserve the D8 five-second read retry budget and post-snapshot log access. Keep runtime preparation before the 11a-3 warmup hook and keep download exclusion separate from the short selection transaction.
