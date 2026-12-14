# Wave 7q-b briefs: High-leverage cleanup Q1 to Q5 and S1 to S2

Base: `origin/main` (`11931805a4`, after Slice 7q-a landed).
All workers run on Codex `gpt-6.3-astra` high (`--runner codex --model gpt-6.3-astra --effort high`).
Use `~/.cargo/bin/cargo` with `-j 2` on this shared host. Never run `pnpm run build` in a worker tree and never edit `docs/board/`.
Follow `docs/styleguide.md`, `docs/specifications/032-rust-core/spec.md` (D14, D15), `docs/specifications/032-rust-core/quality/2026-12-5.md`, and the Slice 7q-b inputs in `docs/specifications/032-rust-core/reviews/wave-7q-a.md` and `wave-7q-a-r2.md`.

Execution order inside Slice 7q-b (zero overlapping edits):
- Sub-batch 1 (parallel): Row `032-270` (Q2 + S1) and Row `032-271` (Q4).
- Sub-batch 2 (parallel, after integrating Sub-batch 1): Row `032-272` (Q3 + S2) and Row `032-273` (Q5).
- Sub-batch 3 (after integrating Sub-batch 2): Row `032-274` (Q1).

---

## Row 032-270: Q2 + S1 - Delete dead Wave 7 v1 APIs, `Route::Legacy`, `socket/lifecycle.rs`, and record explicit `in_progress` on `RegistrationLine`

- **Role:** Use `/worker`.
- **Shape:** slice (subtraction + fact-recording fix).
- **Outcome:** Delete dead Wave 7 v1 APIs, `Route::Legacy`, and `socket/lifecycle.rs`'s in-process `UnixStream::pair()` round-trip (Q2), and record an explicit `in_progress: bool` on `RegistrationLine` instead of filtering rendered prose strings (S1).
- **Read:** `docs/specifications/032-rust-core/quality/2026-12-5.md` (Q2 and S1), `docs/specifications/032-rust-core/reviews/wave-7q-a.md` ("Inputs for Slice 7q-b"), `docs/styleguide.md` ("Record a fact where it is known").
- **Exact scope:**
  1. **Q2 (dead Wave 7 v1 APIs & `Route::Legacy`):**
     - Remove unused `Route::Legacy`, `Client`, `Admission::legacy`, and `Provider::connect` from `rust/crates/squeal-daemon/src/invocation/{mod.rs,exchange.rs}` (retain the live native `ResumeSlow` and `invocation::native` paths!).
     - Delete `rust/crates/squeal-daemon/src/socket/lifecycle.rs` (remove `pub mod lifecycle;` from `socket/mod.rs`) and replace `lifecycle/client.rs`'s call to `socket::lifecycle_request` with direct validation + closure call (still checking owner, root, absence, and `Expected` directly with existing lifecycle tests green).
     - Remove the dead/superseded `pub` items listed in Q2: `delivery/registration.rs:70-85,123-131,252-270`, `delivery/mod.rs:90-99` (wait: check if `delivery/mod.rs` is touched; only remove that dead `pub` item if safe, or leave `delivery/mod.rs` untouched if it conflicts — actually `delivery/mod.rs` is disjoint from Q4, so you own removing lines 90-99 cleanly!), `hook_registration/mod.rs:151-172`, `hook_presence/mod.rs:110-121`, `hook_registration/environment.rs:131-142`, `stop_text/envelope.rs:83-113,139-146`, `settlement/bundle.rs:42,63-66,163`, `settlement/turn/fast.rs:52-59`, `receipts/mod.rs:256-267`, `surfaces/code/mod.rs:198-208`, `surfaces/lint/mod.rs:119-121`, `lifecycle/mod.rs:144-155`, `lifecycle/client.rs:246-268`, `registration/handle.rs:81,92,186-195,225-230`, `registration/evidence.rs:147-149,187-191`, and dead `squeal-hooks/src/header/registration.rs:240-315` (update `squeal-hooks/tests/header.rs:133-134` to test the live path or its single shared owner).
     - Leave `hook_view/mod.rs:119-122` for Row 032-272 (Q3). Do not break any live caller; verify every item is truly unused before deleting.
  2. **S1 (explicit `in_progress` on `RegistrationLine`):**
     - Add an explicit `pub in_progress: bool` field to `RegistrationLine` in `rust/crates/squeal-daemon/src/surfaces/mod.rs` (populated where the fact is known in `surfaces/{code,lint}` and `lifecycle/sides.rs`), and replace the prose prefix checks `starts_with("Complexity: counting")` and `starts_with("Lint: linting")` in `delivery/registration.rs` with `!line.in_progress` (or matching boolean logic). Keep rendered output bytes 100% identical and add/keep a unit test proving `in_progress` governs filtering without inspecting prose text.
- **Ownership:**
  - Own: `rust/crates/squeal-daemon/src/{invocation/{mod.rs,exchange.rs},socket/{mod.rs,lifecycle.rs},lifecycle/**,delivery/{mod.rs,registration.rs},hook_registration/**,hook_presence/mod.rs,stop_text/envelope.rs,settlement/{bundle.rs,turn/fast.rs},receipts/mod.rs,surfaces/{mod.rs,code/**,lint/**},registration/{handle.rs,evidence.rs}}`, `rust/crates/squeal-hooks/src/header/registration.rs`, `rust/crates/squeal-hooks/tests/header.rs`, and matching tests in `rust/crates/squeal-daemon/tests/{invocation*,lifecycle*,delivery*,hook_registration*,hook_presence*,stop_text*,settlement*,receipts*,surfaces*,registration*,socket*}`.
  - Do NOT edit: `rust/crates/squeal-daemon/src/service/**` (owned by sibling 032-271), `rust/crates/squeal-daemon/tests/service/**` (owned by sibling 032-271), `rust/crates/squeal-daemon/src/hook_view/**`, `rust/crates/squeal-engine/**`, `docs/board/**`.
- **Done when:**
  - `rust/crates/squeal-daemon/src/socket/lifecycle.rs` is deleted.
  - `invocation/exchange.rs`, `delivery/registration.rs`, `registration/handle.rs`, and `squeal-hooks/src/header/registration.rs` are all under 300 lines.
  - `delivery/registration.rs` uses `RegistrationLine.in_progress` and has zero `starts_with("Complexity: counting")` / `starts_with("Lint: linting")` prose filters.
  - `~/.cargo/bin/cargo fmt --check`, `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-hooks -p squeal-daemon --all-targets -- -D warnings`, and `--features squeal-daemon/daemon-allocator` all pass.
  - Affected `squeal-hooks` and `squeal-daemon` tests pass (including lifecycle, delivery, invocation, registration, surfaces, receipts, settlement, stop_text, socket).
  - Commit cleanly on your branch and report exact commands, counts, line counts of the 4 capped files, and LOC delta.

---

## Row 032-271: Q4 - Unify `service/hooks` admission helpers, fold `Absent` into `unbound::Table`, and split `step.rs`

- **Role:** Use `/worker`.
- **Shape:** slice (structural deduplication + file split).
- **Outcome:** Fold `drive/fast/absent.rs` into `service/unbound.rs`, unify the repeated `service/hooks` admission/refusal/git/policy helpers (fixing `Moved`/`TooLarge` refusal drift), split 453-line `service/hooks/drive/step.rs` under 260 lines, and inline 15-line `drive/idle/clock.rs`.
- **Read:** `docs/specifications/032-rust-core/quality/2026-12-5.md` (Q4), `docs/specifications/032-rust-core/reviews/wave-7q-a.md` ("Inputs for Slice 7q-b"), `rust/crates/squeal-daemon/src/service/unbound.rs`, `rust/crates/squeal-daemon/src/service/hooks/drive/step.rs`.
- **Exact scope:**
  1. Fold `rust/crates/squeal-daemon/src/service/hooks/drive/fast/absent.rs` (`MAX_WAITS = 32`) into `rust/crates/squeal-daemon/src/service/unbound.rs` (or a single generic `WaitTable<T>` in `service/unbound.rs`) and delete `drive/fast/absent.rs`.
  2. Extract single shared helpers inside `service/` for:
     - 5x `Settings` validation (`service/inputs.rs`, `service/preflight.rs`, `service/hooks/history.rs`, `service/hooks/private.rs`, `service/private/step.rs`);
     - 5x `hook_view::Owner::bind` (`drive/{before.rs,boundary.rs,fast.rs,slow.rs,idle.rs}`);
     - 5x `observe_with` wrappers (`drive/{slow/observation.rs,idle.rs,before/peek.rs,boundary/ordinary.rs,fast/observe.rs}`);
     - `impl From<settlement::Error> for Refusal` as the sole converter across `service/` (fixing `Moved`/`TooLarge` drift in `prelude.rs`, `observations.rs`, etc. to match `drive/effects.rs:13-22`; note D1 already deleted `transfer.rs` and `private/slow.rs` — verify all remaining `settlement::Error` conversions across `service/`!);
     - 3-4x `Git::clean_head` timeout wrappers (`observations.rs`, `drive/fast/history.rs`, `drive/fast/first/recorded.rs`, and any remaining in `drive/slow/`);
     - remaining `slow_policy` sequences (`prelude.rs`, `drive/slow/admission.rs`, `drive/slow/history.rs`, etc.).
  3. Move `Clock` out of `service/hooks/drive/step.rs` into a small sibling `drive/clock.rs`, inline 15-line `drive/idle/clock.rs` (deleting `drive/idle/clock.rs`), and collapse the redundant `Step` resume constructors and trivial getters so `service/hooks/drive/step.rs` is under 260 lines.
  4. Preserve all timing and authority invariants noted in `reviews/wave-7q-a.md`: validate settings and compare actual generation, turn, wait, policy, and handoff before binding; release ownership before Git or sleep; keep the one-hour outer clock, two-second admission cap, three-second handoff with two-second look-back, and original group budget; keep `ResumeSlow` intact.
  5. Add/ensure a focused test proving `settlement::Error::Moved` and `settlement::Error::TooLarge` map consistently to `Refusal` across `prelude` and `observations` as well as `drive/effects`.
- **Ownership:**
  - Own: `rust/crates/squeal-daemon/src/service/**` and `rust/crates/squeal-daemon/tests/service/**`.
  - Do NOT edit: `rust/crates/squeal-daemon/src/{invocation/**,socket/**,lifecycle/**,delivery/**,hook_registration/**,hook_presence/**,stop_text/**,settlement/**,receipts/**,surfaces/**,registration/**,hook_view/**}`, `rust/crates/squeal-hooks/**`, `rust/crates/squeal-engine/**`, `docs/board/**`.
- **Done when:**
  - `rust/crates/squeal-daemon/src/service/hooks/drive/step.rs` is under 260 lines.
  - `drive/idle/clock.rs` and `drive/fast/absent.rs` are deleted.
  - `impl From<settlement::Error> for Refusal` is the sole converter across `service/`.
  - `~/.cargo/bin/cargo fmt --check`, `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-daemon --all-targets -- -D warnings`, and `--features daemon-allocator` all pass.
  - Affected `service::` lib tests and `--test service` tests pass (including first-stop ABA and `Moved`/`TooLarge` refusal cases).
  - Commit cleanly on your branch and report exact commands, counts, `step.rs` line count, and LOC delta.

---

## Row 032-272: Q3 + S2 (Sub-batch 2, dispatched after Sub-batch 1 integrates)

- **Role:** Use `/worker`.
- **Shape:** slice (hot-path fix + crate boundary cleanup).
- **Outcome:** Fix the 5x `External::status()` hot-path bug per SQLite read tx, remove `hook_view/proofs.rs`, `delivery/scope.rs::paired()`, and triple `Evidence` adapters, merge `hook_view/` into `hook_read/` (Q3), and clean `squeal-engine`'s hook boundary (S2).
- **Read:** `docs/specifications/032-rust-core/quality/2026-12-5.md` (Q3 and S2), `docs/specifications/032-rust-core/reviews/wave-7q-a.md` ("Inputs for Slice 7q-b").
- **Exact scope:**
  1. **Q3:** Pass `&Status` already computed in `projection.rs` through `delivery/mod.rs`, `context/delivery.rs`, and `context/warning.rs` instead of calling `External::status()` up to 5 times in one SQLite read tx. Remove `context/warning.rs`'s `DaemonView::to_json` -> `Daemon::decode` round-trip. Have `test_news::read`, `context::External`, and `commands` borrow `&registration::evidence::Evidence` directly. Delete `hook_view/proofs.rs`, `delivery/scope.rs::paired()`, the dead `hook_view/mod.rs:119-122` item from Q2, and single-caller `test_news::Proof` / `context::Fresh` / `commands::View` adapter structs. Merge `hook_view/` into `hook_read/` and update all `hook_view::` callers across `squeal-daemon` (remove `pub mod hook_view;` from `lib.rs`). Add a transaction query counter test in `tests/delivery` proving one `External::status()` call per edited `Mode::Fresh` hook read (including `alongside` side-only projection).
  2. **S2:** Rename `HookFileView` and `StatusView::hook_files()` in `rust/crates/squeal-engine/src/assembly/status.rs` to a hook-agnostic detail view (e.g. `FileDetailView` / `StatusView::file_details()`), and move the `group.stop_requires` Stop-hook filter out of `rust/crates/squeal-engine/src/assembly/groups.rs` into its daemon caller so `squeal-engine` carries no hook policy.
- **Done when:**
  - Transaction query counter proves 1 `External::status()` call per edited `Mode::Fresh` hook read; `hook_view/` is merged into `hook_read/`; `squeal-engine` has zero `hook_files` / `HookFileView` / `stop_requires` references; Clippy and all delivery/hook_read/commands/engine tests pass with unchanged output bytes.

---

## Row 032-273: Q5 (Sub-batch 2, dispatched after Sub-batch 1 integrates)

- **Role:** Use `/worker`.
- **Shape:** slice (primitive unification + security/bug fixes).
- **Outcome:** Unify the 5 duplicated daemon/policy primitive families and fix the uppercase-hex socket bug and 5 TOCTOU `symlink_metadata` policy checks.
- **Read:** `docs/specifications/032-rust-core/quality/2026-12-5.md` (Q5).
- **Exact scope:**
  1. Unify 3 SQLite `ValueRef` row-hashers (`surfaces/budget.rs`, `test_news/budget.rs`, `results/history.rs`) into one `SqlBudget` helper.
  2. Unify all remaining `/dev/urandom` readers in `squeal-daemon/src/` into one `random_bytes`/`random_hex` helper so `grep -rn "/dev/urandom" rust/crates/squeal-daemon/src/` returns exactly 1 site.
  3. Unify lowercase-hex/generation/OID validators, fixing uppercase `A-F` acceptance in `socket/client.rs:24-25` and adding a regression test in `tests/socket` proving `socket::ping` rejects an uppercase hex incarnation.
  4. Consolidate the 1 MiB `squeal.config.json` guard into `squeal_policy::load_bounded_policy` using `O_NOFOLLOW | O_NONBLOCK` (`squeal-engine/src/assembly/config.rs`), replacing all TOCTOU `symlink_metadata` copies (`src/bin/squeal_dev/hook/provider/wait.rs`, `drive/before/peek.rs`, `peer_idle.rs`, `context/external.rs`, and duplicate `POLICY_FILE` in `squeal-text/src/detail/config.rs`; note sibling 032-272 owns `hook_view/` -> `hook_read/`, so leave `hook_view/mod.rs` to integration if running in parallel with 032-272). Add tests proving `load_bounded_policy` rejects a symlink and a >1 MiB file.
  5. Unify the 3 `Ticket::poll()` 1 ms loops (`lifecycle/mod.rs`, `settlement/mod.rs`, `hook_presence/history.rs`) into `writer::Ticket::wait_until`.
- **Done when:**
  - `socket::ping` rejects uppercase hex incarnation; `load_bounded_policy` rejects symlinks and >1 MiB files without `symlink_metadata` TOCTOU; `grep -rn "/dev/urandom" rust/crates/squeal-daemon/src/` returns 1 site; Clippy and affected daemon/policy/engine/text tests pass.

---

## Row 032-274: Q1 (Sub-batch 3, dispatched after Sub-batch 2 integrates)

- **Role:** Use `/worker`.
- **Shape:** slice (test binary consolidation + shared test helpers).
- **Outcome:** Collapse integration test binaries across `squeal-hooks`, `squeal-cli`, and `squeal-daemon` from 61 to `<= 8`, extract shared test support helpers, and update `.github/workflows/rust-parity.yml` target flags.
- **Read:** `docs/specifications/032-rust-core/quality/2026-12-5.md` (Q1), `docs/specifications/032-rust-core/reviews/wave-7q-a.md` ("Inputs for Slice 7q-b"), `.github/workflows/rust-parity.yml`.
- **Exact scope:**
  1. Consolidate integration test binaries:
     - `squeal-hooks/tests/*.rs` -> 1 binary (`tests/hooks.rs`);
     - `squeal-cli/tests/*.rs` -> 1 binary (`tests/cli.rs`);
     - `squeal-daemon/tests/*.rs` -> at most 6 binaries: `store_and_engine.rs`, `hooks_and_settlement.rs`, `daemon_service.rs`, `hook_process.rs`, `socket_owner/main.rs` (MUST stay isolated for CLOEXEC flock safety!), and `hook_protocol.rs` (or 5 total if merged cleanly).
  2. Extract duplicated helpers (`git()`, `ran_in_child()`/`isolated()`, `until()`/`wait()`, `Settings` builders, `squeal-dev` wrapper, `journal/fixture.rs`, `registration/fixture.rs`) into one shared test-support module/crate (`tests/common/` or dev-only `squeal-test-support`), eliminating all `include!("../journal/fixture.rs")` and duplicate `fn git(` copies.
  3. Update `.github/workflows/rust-parity.yml` (`--test ...` flags in `Clone daemon on both Node pairings` and `Native hook processes on both Node pairings`) to match the consolidated binary names, preserving every single Node-backed ignored test (and still excluding `launch`'s user-bus ignored scope probe).
  4. Preserve exact test counts (ordinary + ignored, including `dev_hook`, `hook_process`, and the S1 `cancellation_stops_the_first_byte_wait_and_reaps_the_direct_child` test). Record exact before/after test counts and binary counts!
- **Done when:**
  - Total integration test binaries across `squeal-hooks`, `squeal-cli`, and `squeal-daemon` is `<= 8` (`socket_owner/main.rs` isolated).
  - Zero `include!("../journal/fixture.rs")` or duplicate `fn git(` copies remain.
  - `cargo test --locked --features squeal-daemon/daemon-allocator -- --list` confirms identical test count before and after consolidation.
  - `cargo fmt --check`, both Clippy modes, and representative tests pass.
