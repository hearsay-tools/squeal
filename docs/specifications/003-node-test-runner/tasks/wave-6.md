# Wave 6: a Vite config without Vitest, and a runner that cannot start (#381)

Approved by the human on 2026-12-22 ("Fix GitHub issue #381"). Evidence: `../research/issue-381.md`. Two changes, one beta each (`docs/process.md` 6d), in this order. Rust only (`rust/crates/`): the human decided on 2026-12-22 (task 8e974372, spec 032 D13) not to fix TypeScript, which Rust is about to replace, so `src/` keeps the defect. Base: `cand/0.2.0-beta.7-r11` (`8d26db0af5`), rebased onto the beta.7 tag. Coordinator 60735288 publishes; each change is handed over as one tested commit.

## 003-51 detection (coordinator, inline)

A root `vite.config.*` counts as Vitest only when its text names `vitest`, or when it cannot be read. `vitest.config.*`, `vitest.workspace.*`, `vitest.projects.*` and `vitest` in the root manifest count as before, and with no other runner configured the daemon still builds Vitest. Installed packages do not count, so the answer does not change with an install. Setup follows the same rule, so its count of test files is right too.

Owns: `rust/crates/squeal-policy/src/status.rs` and its tests. The generated contracts stay as TypeScript answers. One input changed in `test/contracts/policy`: the `vite.config.mjs` case now names `vitest`, so both cores agree on it.

## 003-52 a failed runner (worker; slice)

Outcome: a runner that cannot start or list costs only its own files, and no checkpoint, warmup or status calls the worktree clean while one is failed.

Read: 003 D7; 011 C6, C13, C14; 005 D1, D3; the research above.

Contract:

1. In a composite, a member whose `environment`, `testFiles`, `affected` or `invalidate` rejects does not reject the others' answers. Its note stays, with its reason. When every member rejects, the call rejects as today.
2. Files the failed member listed before are not forgotten: they read `unknown` with the reason. It is retried as today, and its recovery relists it.
3. While a configured or detected runner has no listing because it failed, a checkpoint is not complete: no "every test file is current", no `fullSuite.atCurrentRevision: true`; `run --all --wait` and `warmup` exit 3 and name the runner. Known failures in the healthy runners keep exit 1, and that text does not claim every file has a result. Text, `--json` and exit code agree. This holds for a single failed runner too.
4. A named wait on a healthy runner's file answers for that file. On a file no healthy runner lists, it names the failed runner instead of "not a test file any runner here lists".
5. A repository whose runners start and list no files reads as today.

Seen on Rust at `156903a8b5` (coordinator, 2026-12-22): with a Vitest that cannot load, the daemon stays in "still listing", `warmup` had not ended after 40 s and the healthy node:test file has no verdict. No false clean pass.

First step: reproduce with the fixture of `../research/probes/issue-381/` on the built Rust binary, and record which of the five points already hold. TypeScript's `composite-runner.ts` and `composite-gate.ts` (`markListingGap`) are for reading only. Leads: `squeal-engine/src/assembly/` (`config.rs`, `scan.rs`, `status.rs`), `squeal-engine/src/listing/` and `squeal-cli/src/warmup/mod.rs`. Worker @6524.3 (032-525) works in `squeal-daemon` service, hooks and registration: say so before you edit there.

Leave alone: `src/`, 003-51's files, versions, bundles, `docs/board*`, any key format. A new persisted field must read as absent in an older store and be ignored by an older daemon.

Done when: tests that failed before cover each point, with a fixture of one healthy node:test project beside a Vitest that cannot load, one of a failed runner alone, and a recovery without a restart. `cargo fmt --check`, `cargo clippy` and the touched crates' tests pass. Benchmark: none before the beta (6d).
