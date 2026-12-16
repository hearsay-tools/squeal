# Wave 10c-1: Daemon Code, Lint, Local Coverage & Warm Peer-Result Wiring

**Spec:** [032-rust-core](../spec.md) (D12 Wave 10, D14, D15)
**Research:** [wave-10-bench-design.md](../research/wave-10-bench-design.md) (Section 1)
**Board rows:** `032-315` (split into `032-315a` + `032-315b`), `032-316`, `032-317`, `032-318`
**Human instruction (2026-12-16, task `152e8132`):** Explicitly verify live daemon end-to-end (`edit -> daemon pass -> scratch code.sqlite/lint.sqlite -> status/code/hook output`) for all four analysis surfaces:
1. `oxlint`
2. `ESLint` (Node `lint-worker.mjs` bridge)
3. `complexity` (`tree-sitter`)
4. `CRAP` (including CRAP recomputation after test coverage commits)

## Hard Guardrails (Every Row)

- **ZERO edits** to TypeScript `src/` or `plugins/*/dist/`.
- **ZERO live user store or `~/.squeal` writes** before Wave 12 cutover. All daemon databases live exclusively inside `<common>/squeal-dev` scratch directories, revalidated on every open (`existing only`, `O_NOFOLLOW`).
- **Keep `squeal-cli` decoupled** from `squeal-daemon`, `squeal-engine`, `squeal-code-pass`, and `squeal-lint` (Wave 7q D2). Adding `squeal-code-pass` and `squeal-lint` to `squeal-daemon/Cargo.toml` updates `rust/Cargo.lock` ONLY for workspace path edges (ZERO new third-party crates).
- **Pure-Rust TLS & safety:** keep `unsafe_code = "deny"`, zero `openssl-sys`/`native-tls`/`aws-lc-rs`/`tokio`/`reqwest`/`hyper`.
- **SQLite writer discipline:** short `writer::snapshot` reads; prepare immutable owned batches outside SQLite; submit `Job::new(worktree, Reconcile|Edit, apply)` containing SQL ONLY: ZERO nested `BEGIN`, ZERO parsing, ZERO `oxlint`/`ESLint`/Node/git/external waits inside SQLite transactions.
- **ZERO new top-level `tests/*.rs` binaries:** put all new tests in existing consolidated binaries (`squeal-code-pass/tests/code_pass.rs`, `squeal-lint/tests/lint.rs`, `squeal-engine/tests/assembly.rs`, `squeal-daemon/tests/{store_and_engine,daemon_service,hook_process}.rs`).
- **Two-Node verification:** run all Rust/Node-bridged tests on BOTH Node 26.13.0 and Node 22.19.0 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`). Use `-j 2` on this shared host. Never run a full local Vitest suite or `bench/` locally.

---

## Sub-batch 10c-1a (Disjoint Parallel Workers)

### Row `032-315a`: Borrowed-transaction storage adapter in `squeal-code-pass`

- **Owned files:** `rust/crates/squeal-code-pass/src/**`, `rust/crates/squeal-code-pass/tests/code_pass/**`
- **Goal:** Extract a borrowed `&rusqlite::Transaction<'_>` (and read-only `&rusqlite::Transaction<'_>` / `&rusqlite::Connection`) storage adapter so `squeal-daemon` can drive `squeal-code-pass` through its own scratch `Code` writer (`writer::snapshot` + `Job::new`) without `squeal-code-pass` opening its own SQLite connection or starting nested `BEGIN` transactions.
- **Requirements:**
  1. Keep standalone `Store::create_scratch` and all existing standalone `tests/code_pass.rs` tests working unchanged.
  2. Share SQL implementation through borrowed transaction views (`StoreTx<'_>` or equivalent public API on `squeal_code_pass::store`) so standalone `Store` delegates to the exact same SQL helpers.
  3. Split `Pass` / `crap::Step` execution cleanly into:
     - **Read phase** (short read-only `&Transaction<'_>` snapshot): load current `code.sqlite` metadata/counts/states/coverage manifests/parts/cursors.
     - **Compute phase** (pure Rust / filesystem outside SQLite): parse with `tree-sitter` (non-following reads), diff counts, compute CRAP judgments, prepare immutable owned write batches.
     - **Apply phase** (short write `&Transaction<'_>` inside daemon `Job`): execute SQL ONLY (no nested `BEGIN`, no parser, no filesystem/git waits), preserving count staging, atomic state/transition/cursor swaps, coverage removals, and CRAP check-removal transitions.
  4. Support same-revision CRAP rejudgment when new coverage records arrive without a new worktree revision.
  5. Prove parity + rollback + replay safety (failed/rolled-back write transaction leaves zero partial state, and replaying the same owned batch commits identically to standalone `Store`) in `tests/code_pass/store.rs` and `tests/code_pass/pass.rs`.

### Row `032-315b`: Borrowed-transaction storage adapter in `squeal-lint`

- **Owned files:** `rust/crates/squeal-lint/src/**`, `rust/crates/squeal-lint/tests/lint/**`
- **Goal:** Extract a borrowed `&rusqlite::Transaction<'_>` storage adapter across `squeal-lint/src/{store,pass,provider/oxlint/cache.rs}` so `squeal-daemon` can drive `squeal-lint` through its own scratch `Lint` writer (`writer::snapshot` + `Job::new`) without `LintStore::open_scratch`, `SharedLintStore = Arc<Mutex<LintStore>>`, or nested `BEGIN`/`SAVEPOINT` transactions.
- **Requirements:**
  1. Keep standalone `LintStore::open_scratch` and all existing standalone `tests/lint.rs` tests working unchanged.
  2. Share SQL implementation through borrowed transaction views (`LintTx<'_>` or equivalent public API on `squeal_lint::store`) so standalone `LintStore` delegates to the exact same SQL helpers.
  3. Decouple `provider/oxlint/cache.rs` metadata persistence from `LintStore` ownership: expose read/write cache metadata via borrowed transaction or owned batch updates (preserving best-effort cache semantics without holding a DB transaction across `oxlint` execution).
  4. Split `LintPass::run_until` / `LintPass` orchestration cleanly into read snapshot -> external provider execution (`oxlint` or ESLint `lint-worker.mjs`, outside SQLite!) -> immutable owned write batch applied on `&rusqlite::Transaction<'_>` (preserving lint parts, atomic state/transition/view updates, `wake_at`, interruption, and close).
  5. Prove parity + rollback + replay safety (including `oxlint` cache metadata and ESLint results) in `tests/lint/store.rs` and `tests/lint/pass.rs`.

### Row `032-318`: Warm local peer-result reuse on fresh worktree start

- **Owned files:**
  - `rust/crates/squeal-engine/src/assembly/{complete,plan,writer}.rs`
  - `rust/crates/squeal-engine/src/assembly/remote/dormant/mod.rs` (if renaming/generalizing the lookup callback seam)
  - `rust/crates/squeal-daemon/src/results/{dormant,inventory}.rs`
  - `rust/crates/squeal-daemon/src/registration/remote/startup.rs`
  - `rust/crates/squeal-daemon/src/journal/batch.rs`
  - `rust/crates/squeal-daemon/tests/registration/**` (existing `daemon_service` binary)
- **Goal:** Extend the witnessed peer result lookup (`results::dormant::lookup` + `adopt`) from dormant-remote-only to ordinary fresh local worktree inventory publication, so a warm sibling worktree joining a clone inherits matching witnessed JS results with **zero** peer reruns on unchanged files, while re-running any file whose key changed.
- **Requirements:**
  1. Before submitting a local `Write::Inventory` publication, look up complete, independently witnessed peer results in `store.sqlite` for files whose current key matches a witnessed `results` + `history` row (`results::dormant::lookup`), ONLY for files that do not already have matching own evidence in this worktree.
  2. On inventory commit (`journal/batch.rs`), `adopt` writes `origin_kind = 'inherited'` with exact `origin_worktree`, `origin_commit`, `observed_at`, `witness`, and `failure-keys`/`failure-producers` metadata, NEVER overwriting newer own evidence in the adopting worktree.
  3. On inventory `ack()` (`assembly/writer.rs`), seed the engine's settled/outcome state for exact complete inherited JS keys so the scheduler treats inherited files as current without enqueuing redundant peer runs.
  4. Preserve all existing dormant-remote adoption semantics and failure/recovery/stale-invalidation invariants.
  5. Add integration tests in `squeal-daemon/tests/registration/` proving:
     - Warm sibling worktree joining a clone after root 1 settles inherits 100% of unchanged JS test files (`origin_kind = 'inherited'`), runs **0** peer test executions before edits, and marks all inherited files `current`.
     - Editing one file in the sibling worktree before or after join causes a key miss on that file ONLY, runs that file locally, and preserves inherited results on all unchanged siblings.
     - A worktree's own newer evidence is never overwritten by an older peer witness.

---

## Sub-batch 10c-1b (After Sub-batch 10c-1a Integrates)

### Row `032-316`: Wire `squeal-code-pass` and `squeal-lint` into `squeal-daemon` + Live 3-Surface E2E (`oxlint`, `ESLint`, `complexity`)

- **Owned files:**
  - `rust/crates/squeal-daemon/Cargo.toml`, `rust/Cargo.lock`
  - `rust/crates/squeal-engine/src/assembly/config.rs` (route enabled lint / lint groups to analysis instead of refusing, preserving policy indices and triggers; fail explicitly on unsupported triggers)
  - `rust/crates/squeal-daemon/src/{service,registration,surfaces,lifecycle}/**`
  - `rust/crates/squeal-daemon/tests/{store_and_engine,daemon_service,hook_process}/**`
- **Requirements:**
  1. Add workspace path dependencies `squeal-code-pass` and `squeal-lint` to `squeal-daemon/Cargo.toml` (update `rust/Cargo.lock`, verify `cargo tree -p squeal-cli` has ZERO `squeal-daemon`/`squeal-engine`/`squeal-code-pass`/`squeal-lint`).
  2. Thread `Code` and `Lint` `Writer` handles from `Service` through `Owners` into each worktree registration (`registration/mod.rs`).
  3. Implement bounded coalescing per-registration `code` and `lint` workers fed from acknowledged ledger/revision snapshots (NOT a second filesystem watcher!):
     - Fence by `(registration, policy_epoch, revision, input_keys)` before publishing.
     - Retain newer deltas arriving during writes; seed all files on start, then changes including deletes, ignores, and HEAD changes.
     - Use Git object format, non-following reads, `retry_at` / `wake_at`, interruption, and clean close.
     - Supply explicit environment/temp to `oxlint` and `ESLint` (and exact bundle `dist/cli/lint-worker.mjs` for ESLint).
     - Publish progress, errors, and committed state to `surfaces` and hook/status reads.
  4. **Three-queue retirement fencing:** before replacing or dropping a registration root, stop and join its code & lint workers AND fence **all three** writer queues (`Main`, `Code`, `Lint`), not `Main` alone.
  5. **Live daemon end-to-end proofs** (in existing `store_and_engine`, `daemon_service`, and `hook_process` binaries, verified on BOTH Node 26.13.0 and Node 22.19.0):
     - **(1) `oxlint` e2e:** `edit introducing lint error -> live daemon lint pass -> scratch lint.sqlite commit -> status/hook output shows failure -> edit fixing error -> lint.sqlite recovery -> status/hook output clean`.
     - **(2) `ESLint` e2e:** `edit introducing ESLint error -> live daemon lint pass via Node dist/cli/lint-worker.mjs bridge -> scratch lint.sqlite commit -> status/hook output shows failure -> edit fixing error -> recovery`.
     - **(3) `complexity` e2e:** `edit introducing high-complexity function -> live daemon code pass -> scratch code.sqlite commit -> status/code/hook output shows complexity failure -> edit simplifying function -> recovery`.
     - Lifecycle/fencing proofs: startup seed, edit delta, deletion, stale completion discard, and three-queue root replacement/drop fence.

### Row `032-317`: Local Vitest Coverage Mapping + Live CRAP Recomputation E2E

- **Owned files:**
  - `rust/crates/squeal-engine/src/assembly/host/**`
  - `rust/crates/squeal-daemon/src/{registration,journal}/**` (and `code` worker rejudge hook added by `032-316`)
  - `rust/crates/squeal-daemon/tests/{store_and_engine,daemon_service,hook_process}/**`
- **Requirements:**
  1. Supply the exact bundle's `dist/coverage/provider.mjs` in `Registration.coverage_provider` when Vitest coverage is enabled.
  2. Retain local `Event::Coverage` payloads by flight and producer (instead of discarding via `|_| {}` in `registration/drive.rs:136`). Validate run/file identity and temporary paths; decode sources/tables and legacy forms per `src/core/runner-host/coverage-wire.ts`.
  3. Drive a bounded pinned-Node adapter running `dist/cli/coverage-map.mjs` as a **Node Worker** (not CLI; matching `src/core/code/coverage/{mapper,map-worker,parts}.ts` and `dist/ci/map-client.cjs`: `job`, `need`/`sources`, `record`/`error`, exclusions, and temp cleanup).
  4. Bind mapped v4 `SharedRecord` ONLY to a validated producer key (never a later current key). Reuse the journal's `Code` writer parts/manifest job **after** `Main` commit (never replay `Main`). Count the helper and expose sidecar failures/drops separately.
  5. Trigger same-revision CRAP rejudgment in the `code` worker whenever new coverage parts/manifests commit (even without a new worktree revision), supplying `crap::Step::run` with actual listing completeness, current keys, pending/unsupported loaders, and policy.
  6. **Live daemon CRAP e2e proof** (verified on BOTH Node 26.13.0 and Node 22.19.0):
     - **(4) `CRAP` e2e:** `edit creating untested complex function -> Vitest run commits coverage to scratch code.sqlite -> CRAP rejudges and fails in scratch code.sqlite -> status/code/hook output reports CRAP failure -> edit adding test coverage -> Vitest run commits updated coverage -> same/next-revision CRAP recomputes to PASS -> status/code/hook output clears`.
     - Negative controls: cancellation discards stale coverage, failed sidecar logs/exposes drop without replaying `Main`.

---

## R1 Repairs (`reviews/wave-10c-1.md`, FAIL `2deb11f611`)

Four proven blockers (zero should-fix, zero nits), split into two disjoint parallel repair workers:

### R1 Worker 1 (`B1` + `B4`): Lint non-following regular-file reads and shared `Capacity` admission
- **Owned files:**
  - `rust/crates/squeal-scheduler/src/capacity/**`
  - `rust/crates/squeal-lint/src/pass/**`, `rust/crates/squeal-lint/tests/lint/**`
  - `rust/crates/squeal-daemon/src/registration/analysis/{lane.rs,lint.rs,lint/**}`
  - `rust/crates/squeal-daemon/tests/registration/analysis.rs`
- **B1 fix:** Replace `fs::read(root.join(path))` in `squeal-lint/src/pass/{parts,held,keys}.rs` with a root-relative non-following (`O_NOFOLLOW`) regular-file reader (rejecting symlinks, FIFOs, devices, and directories before reading any bytes). Define the unavailable state cleanly and prove recovery when a symlink is replaced by a regular file, plus exact `reviews/wave-10c-1.md` B1 regression (`subject.js -> ../shared.js`).
- **B4 fix:** Add scoped RAII backlog permit and edit-running accounting on `squeal_scheduler::capacity::Capacity` (no registration-slot leak; released on every exit/unwind). Wire per-part admission into `LintPass` and `registration/analysis/lint.rs` per `src/core/lint/pass/parts.ts:265-277` and spec 017 D7: first/idle parts take a scoped backlog permit (refusing with persisted retry wake when capacity is full), edit parts account as running, and permits release on every exit. Prove exact `reviews/wave-10c-1.md` B4 regression (`single_slot`, root A holding `local == 1`, linked root B backlog lint waits until A releases).

### R1 Worker 2 (`B2` + `B3`): Clone-wide shared coverage notification for warm siblings and `recorded_stop::delta` fixture recount fix
- **Owned files:**
  - `rust/crates/squeal-daemon/src/journal/{coverage,mod}.rs`
  - `rust/crates/squeal-daemon/src/registration/{mod.rs,drive.rs,analysis/mod.rs,analysis/code.rs}`
  - `rust/crates/squeal-daemon/tests/registration/coverage.rs`
  - `rust/crates/squeal-daemon/tests/recorded_stop/{delta.rs,mod.rs}`
- **B2 fix:** Publish a bounded clone-wide post-Code coverage generation/notification on `Owners`'s `Pool` whenever a `code.sqlite` coverage batch commits, wake all active registrations (even when dormant or mid-read so an in-flight read never misses the wake), and trigger same-revision CRAP rejudgment in `analysis/mod.rs`/`code.rs`. Prove exact `reviews/wave-10c-1.md` B2 regression on both Nodes: linked A & B with held mapper -> B inherits Main while `coverage=0` -> release mapper -> 1 Main run, zero replay, BOTH A and B rejudge to FAIL at revision 0 (including racing in-flight read).
- **B3 fix:** Update `tests/recorded_stop/delta.rs` (and `mod.rs` if needed) so synthetic `recount:<wt>` seed rows do not collide with the live `Code` pass's `recount:<wt>` insert (replace/wait after retirement while preserving every delivery assertion), proving `hooks_and_settlement` `--ignored recorded_stop::` passes 100% on both Node 26.13.0 and 22.19.0.

---

## R2 Repair (`reviews/wave-10c-1-r2.md`, FAIL `1e39646370`, authorized `askSeq: 6494`)

### R2-B1 (`032-316`): Fail closed on unreadable/linked/parent-escaping `oxlint` config and `extends` closure inputs
- **Owned files:**
  - `rust/crates/squeal-lint/src/pass/**`
  - `rust/crates/squeal-lint/src/provider/oxlint/**`
  - `rust/crates/squeal-lint/tests/lint/**`
  - `rust/crates/squeal-daemon/tests/registration/analysis.rs` (optional live daemon check)
- **Fix:** Keep non-following regular-file reads (`pass/source.rs`). Distinguish a genuinely absent optional config (`ENOENT`) from an unavailable/unprovable config or `extends` closure input (`..` parent escape, symlink, non-regular file, or read error) across `provider/oxlint/{configs,mod,provider,run}.rs` and `pass/{held,keys,rekey,parts}.rs`. If any required config or `extends` closure input cannot be safely proved before lookup/execution (or becomes unavailable after provider work), fail closed (report unavailable: neither consume a cached verdict nor store a verdict). Check ESLint config/input provenance for the same class defect too if applicable.
- **Proofs:** Add two-root `oxlint 1.90.0` regression tests reproducing `reviews/wave-10c-1-r2.md`: (1) `{"extends":["../rules.json"]}` where parent `rules.json` flips `"no-debugger"` `off -> error` (must NOT reuse A's cached `Pass`!), (2) `.oxlintrc.json -> rules.json` symlink inside root where `rules.json` flips `off -> error` (must NOT reuse A's cached `Pass`!), (3) regular in-root `{"extends":["rules.json"]}` control (must detect change and FAIL), (4) post-run config substitution check, and (5) recovery when all config inputs become regular in-root files. Verify on both Node 26.13.0 and Node 22.19.0.

---

## R3 Repair (`reviews/wave-10c-1-r3.md`, FAIL `58ea964c5f`, authorized `askSeq: 6844`)

### R3-B1 (`032-316`): Retain and re-verify ancestor-folder absent config observations across both lookup and publication
- **Owned files:**
  - `rust/crates/squeal-lint/src/provider/oxlint/**`
  - `rust/crates/squeal-lint/src/pass/**`
  - `rust/crates/squeal-lint/tests/lint/**`
- **Fix:** Have one owner (`ConfigSet`) retain BOTH positive AND negative (absent) ancestor-folder config observations for every keyed path's directory chain between the file and the root (not just root-level absent names). Re-verify that exact chain with non-following reads across eligibility (`--debug files` / before accepting a shared cache hit) AND after lint execution (`--format` / before storing a result). Also audit ESLint's folder-chain / config-absence recheck for the same class defect. On any change or unverifiable path, discard the answer, invalidate the snapshot, and re-key from fresh inputs. Keep the existing key format and keep all filesystem checks outside SQL.
- **Proofs:** Add both exact `reviews/wave-10c-1-r3.md` two-root `oxlint 1.90.0` regressions (publication timing via `--format` wrapper AND lookup timing via `--debug` wrapper, each with both symlink `sub/.oxlintrc.json -> ../rules.json` and regular copy `sub/.oxlintrc.json`, plus regular-file recovery): zero shared row from contaminated A, zero stale hit in changed B, and clean recovery on both Node 26.13.0 and Node 22.19.0.

---

## R4 Repair (`reviews/wave-10c-1-r4.md`, FAIL `4a04fd82bf`, authorized `askSeq: 7198`)

### R4-B1 (`032-316`): Pin nested ancestor config folders BEFORE ESLint worker open/refresh
- **Owned files:**
  - `rust/crates/squeal-lint/src/pass/session.rs`
  - `rust/crates/squeal-lint/src/pass/mod.rs` (if passing candidate paths into session open/refresh)
  - `rust/crates/squeal-lint/src/provider/mod.rs`
  - `rust/crates/squeal-lint/src/provider/eslint/**`
  - `rust/crates/squeal-lint/tests/lint/pass/configs/**`
- **Fix:** Pin ALL candidate ancestor folders (from `rev.files` / included lint paths, plus root) BEFORE `EslintProvider::open()` and `EslintProvider::refresh()` invoke the Node worker (instead of `prepare(&[])` pinning only root while `lint-worker.mjs` calls `typedTsconfigs()` / `configOf` on nested dirs during `refresh(None)`!). Carry those exact observations through `inputs`, hit acceptance, and publication; if the chain changed or cannot be proved at any point (during `open`, `refresh`, `inputs`, hit acceptance, or publication), invalidate/close the ESLint worker instance and re-key from fresh inputs. Keep existing key bytes unchanged and all filesystem checks outside SQL.
- **Proofs:** Add both exact `reviews/wave-10c-1-r4.md` TypeScript `eslint.config.mjs` (`import 'typescript'`, `tsconfig.json` `allowJs` `["sub/deep/a.js"]`) regression cases (seeded A + B AND cold B, plus regular-file recovery at revision 1, and unwrapped `ignores` callback case): zero stale hit or stale published `Pass`, clean recovery on both Node 26.13.0 and Node 22.19.0.

---

## R5 Repair (`reviews/wave-10c-1-r5.md`, FAIL `2bddf350ce`, authorized `askSeq: 7591`)

### R5-B1 (`032-316`): Eliminate repeated full-tree folder rescans in ESLint `Configs::verify`
- **Owned files:**
  - `rust/crates/squeal-lint/src/provider/eslint/configs.rs`
  - `rust/crates/squeal-lint/src/provider/eslint/mod.rs`
  - `rust/crates/squeal-lint/tests/lint/pass/configs/**`
- **Fix:** Keep full pre-load `pin()` over `self.scope`, folder-set growth restart in `prepare()`, and full `verify_all()` once across any load that can populate the ESLint worker's cache (`open()`, `LintRefresh::Instance`, `LintRefresh::Thread`, or a worker respawn/reload inside `start()`). Separate that full-load proof from ordinary calls:
  1. `Configs::verify(root, format, paths)` (called by `inputs`, `rekey` `prove_configs`, `parts` `prove_configs`, `lint`, and retained-instance `LintRefresh::None`) verifies ONLY `source::folders(paths.iter().copied())` (the ancestor chains of the requested `paths` up to root `""`), STILL failing closed (`Err(source::unavailable(...))`) if any requested ancestor folder is absent from `self.pinned` or changed on disk. Do NOT loop over all of `self.pinned` on every part or ordinary call, do NOT repin on first use, and do NOT skip failed observations.
  2. On a retained-instance `LintRefresh::None` (where `start()` keeps the existing thread/instance without respawning or running `fresh()`), `load()` checks only root (`&[]`) before and after `start()`; whenever a fresh `ESLint` instance or thread actually loaded (`open()`, `LintRefresh::Instance`, `LintRefresh::Thread`, or a crash/`moved` respawn inside `start()`, including inside `ask()`), run `verify_all()` once after `start()` to cover `typedTsconfigs()` across the full repo.
  3. Keep the 16-file part bound, key bytes, `PROVIDER_VERSION`, SQL boundaries, and non-following `pass/source.rs` reads unchanged.
- **Proofs:**
  - Retain ALL four R4-B1 TypeScript ESLint schedules on both Node 26.13.0 and Node 22.19.0 (seeded, cold, early `ignores` callback, untyped control, plus recovery at revision 1).
  - Add a bounded-verification regression test with many unrelated sibling folders and multiple 16-file parts (plus a warm one-file edit) proving the per-part/per-edit folder probe count stays bounded by the requested paths' ancestor chains and does NOT scale with total unrelated sibling folders, while still failing closed if an ancestor folder in the requested path or during fresh load changes.
  - Run `squeal-lint` (all unit + integration tests), `squeal-daemon` `store_and_engine --ignored analysis::`, and `hook_process --ignored native::analysis::` on both Node 26.13.0 and Node 22.19.0, plus `cargo fmt --check` and `cargo clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`.
