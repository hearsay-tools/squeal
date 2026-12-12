# Wave 3b briefs (spec 032: the status section renderers and the `ps` model)

Wave 3 landed the text helpers (`squeal-text`), one local zone (`squeal-zone`) and the `ps` host source (`squeal-ps`). Wave 3b builds on them in three rows on disjoint files, run in parallel:

- 032-19 and 032-21 port the renderers `formatStatus` calls, split by area.
- 032-20 ports the `ps` model that sits between the source and the snapshot.

Wave 3c then assembles text `status` (row 032-22) and the `ps` snapshot with `ps --json` (row 032-23). Both are briefed after this wave's review.

Rust: `~/.cargo/bin/cargo` (not on `PATH`), toolchain 1.100.1, run from `rust/` with `nice` and `-j 2`; `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` must be clean. Each runtime dependency gets a one-line justification in the crate's `Cargo.toml` and the final message; prefer none. Every row may change `rust/Cargo.lock`; the coordinator merges it.

## Shared rules

The rules of `tasks/wave-3.md` hold: one golden contract per row, determinism, `src/` exports only, values keep their JavaScript type, a golden decoder fails on a wrong type, bytes not meaning, and NOTES that map every branch. Three lessons from Wave 3's reviews:

- **Every decoder in tests is strict too.** Fixture readers in `tests/` follow the decoder rule: `null` is `None` only where the golden can hold `null`, and a missing field or another type fails with the field path (`reviews/wave-3.md` B2).
- **Port JavaScript's numeric conversions exactly**, with one rounding (`reviews/wave-3.md` B1), or call the one shared converter once row 032-20 gives it a home.
- **Local time comes from `squeal-zone`.** Renderers take an injected `&dyn Zone` (production `squeal_zone::Local`, tests a recorded zone), never a second zone implementation. The accepted exception for a copied or missing `/etc/localtime` is in `squeal-zone/NOTES.md`, "Limits"; do not widen it.

Inputs: the renderers decode their inputs once into typed views, as `squeal-text/src/views.rs` does (row 032-17's choice). Each row puts its new views in its own module; `views.rs` and `decode.rs` change only if a shared view or decoder must, and the row says so in its final message.

Where a TypeScript module mixes reading (files, stores, git) with formatting, the row ports the formatting. It takes the read values as inputs, from the snapshot fields `squeal-status` already reads where they exist, and lists each read it left for row 032-22 in its NOTES.

## Row 032-19: the work lines of text `status`

- **Outcome:** `squeal-text` renders, equal to TypeScript on the golden, the lines about work in progress and what to do next.
- **Read:** `src/core/status/format-status.ts` (the call order and arguments), then:
  - `status/outstanding-text.ts`;
  - `status/next-step.ts` and `status/next-step-text.ts`;
  - `status/tier-text.ts`;
  - `status/holds.ts`, `status/feed-late.ts`, `status/slot-holders.ts` (`slowSlotLines`; the slot reads are already in `squeal-sections`);
  - `status/focused.ts`, `status/test-frame.ts`, `status/phase-files.ts`;
  - `delivery/header.ts` (`noResultsText` and what it calls).

  Also the `squeal-text` crate and its NOTES.
- **Shape:** slice.
- **Where:** new modules under `rust/crates/squeal-text/src/work/` (one file per TypeScript module where practical), with a `pub mod work;` line in `lib.rs`.
- **Watch:** `tier-text.ts` uses `toLocaleString("en-US")`: port its grouping and rounding exactly and cover its edges. `holds.ts` and `slot-holders.ts` print local clock times through the zone.
- **Golden:** `test/contracts/status-work/`, from the real TypeScript functions over built inputs, covering each export the status path calls and its branches (NOTES map them). Include clock-relative ages at minute and hour edges and a held slot across a daylight-saving change.
- **Owns:**
  - `rust/crates/squeal-text/src/work/**` (new);
  - `squeal-text/tests/work*.rs` (new);
  - one `pub mod` line in `squeal-text/src/lib.rs`;
  - `squeal-text/NOTES.md`, a new "Work lines" section;
  - `test/contracts/status-work/**` (new);
  - `rust/Cargo.lock`.

  Exports added to the TypeScript files above, if needed.

## Row 032-21: the detail and configuration lines of text `status`

- **Outcome:** `squeal-text` renders, equal to TypeScript on the golden, the detail block (`--notes`) and the lines about identity, checks, configuration, mismatches and code.
- **Read:** `src/core/status/format-status.ts`, then:
  - `status/status-detail.ts` (`detailLines`, `hiddenParts`, `ageText`);
  - `status/identity.ts` (`statusRevisionText`), `status/commit-lines.ts`, `status/import-lines.ts`;
  - `status/checks.ts`, `status/remote-status.ts`;
  - `status/code-status.ts` (`codeStatusLines`, `coverageStatusLines`), `status/lint-status.ts`;
  - `status/container-status.ts`, `status/ignored-config.ts`, `status/config-problems.ts`;
  - `status/node-mismatch.ts`, `status/squeal-mismatch.ts`;
  - `state/header.ts` (`fullSuiteText` and what it calls).

  Also the `squeal-text` crate and its NOTES.
- **Shape:** slice.
- **Where:** new modules under `rust/crates/squeal-text/src/detail/`, with a `pub mod detail;` line in `lib.rs`.
- **Also (review wave-3 N2):** `words.rs` `cap` and `list_paths` take `usize` where TypeScript takes any number. Take `f64` and port JavaScript's `slice` coercion (negative, fractional, `NaN`, infinities), with golden cases in `test/contracts/status-text/`. Or, if no caller can pass such a number, keep `usize` and prove that in NOTES for every caller this wave adds.
- **Golden:** `test/contracts/status-detail/`, from the real TypeScript functions over built inputs, covering each export the status path calls and its branches.
- **Owns:**
  - `rust/crates/squeal-text/src/detail/**` (new);
  - `squeal-text/src/words.rs`;
  - `squeal-text/tests/detail*.rs` (new), plus the `squeal-text/tests/` golden reader for the N2 cases;
  - one `pub mod` line in `squeal-text/src/lib.rs`;
  - `squeal-text/NOTES.md`, a new "Detail lines" section and the N2 note;
  - `test/contracts/status-detail/**` (new), `test/contracts/status-text/**` (N2 cases only);
  - `rust/Cargo.lock`.

  Exports added to the TypeScript files above, if needed.

## Row 032-20: the `ps` model

- **Outcome:** `squeal-ps` builds, from a `PsSource`, the model the `ps` snapshot is made of, equal to TypeScript over the same fixture trees and stores; and one JavaScript number converter for the workspace.
- **Read:** `src/core/ps/` in this order:
  - `measure.ts`, `processes.ts`, `host.ts`, `reads.ts`, `locks.ts`, `containers.ts`;
  - `discover.ts`, `store-processes.ts`, `model.ts`, `work.ts`, `held-commands.ts`, `checkouts.ts`;
  - `test/ps/` (fixtures and the tests of these files), and `rust/crates/squeal-ps/NOTES.md`.

  The snapshot, flags and render files (`snapshot*.ts`, `shape.ts`, `flags*.ts`, `render*.ts`, `held-lines.ts`) are row 032-23's: read them only to see what the model must give them.
- **Shape:** slice.
- **Injected:** everything `psCommand` injects: the source, the temp directory and uid, the wait (the 2 s sample becomes an injected sleep, so tests do not sleep), the clock and the environment (`HOME`, `XDG_RUNTIME_DIR`, `XDG_CACHE_HOME`). `docker ps` and any other command run through the source's command runner or an injected one. Store reads are read-only, through `squeal-store`.
- **Also (review wave-3 N1):** give `Number(text)` one home, in `squeal-json` or `squeal-keys` (say which and why), with the one-rounding radix path of row 032-18's B1 fix. Make `squeal-ps`, `squeal-presence` (`js.rs`), `squeal-sections` (`js_number.rs`) and `squeal-text` (`js.rs`, if it holds a copy) call it. Their goldens must pass unchanged.
- **Also:** `squeal-presence/src/host/load.rs` reads `/proc/loadavg` by fixed path; read it through `squeal_ps::ProcRoot::host()`.
- **Golden:** `test/contracts/ps-model/`. The generator builds `/proc` trees with `test/ps/fixture.ts` and store recipes with today's store fixtures, then records each model function's result over them with the same injections. Cases include:
  - several worktrees and clones, live and stale daemons;
  - held commands, and checkouts that vanished;
  - unreadable stores, containers present and absent;
  - two samples with CPU moving between them.
- **Owns:**
  - `rust/crates/squeal-ps/**`;
  - `rust/crates/squeal-presence/src/js.rs` and `src/host/load.rs`, `rust/crates/squeal-sections/src/js_number.rs`, `rust/crates/squeal-text/src/js.rs` (the converter move only), and the `Cargo.toml` of each crate the move touches;
  - the shared converter's new file in `squeal-json` or `squeal-keys`;
  - `test/contracts/ps-model/**` (new);
  - `rust/Cargo.lock`.

  Exports added to `src/core/ps/*.ts`, if needed.

## All three rows

- Rows 032-19 and 032-21 both add one line to `squeal-text/src/lib.rs` and a section to its NOTES; the coordinator merges those. Row 032-20 changes `squeal-text/src/js.rs` only for the converter move, and must not touch the rest of `squeal-text`.
- If you need a file outside your list, stop and ask through a supervised question.
- Final message:
  - what was ported, and the golden case count;
  - every decision the brief did not settle;
  - each read left for Wave 3c;
  - the dependency list;
  - `cargo test` and drift-test results;
  - what you proved fails without your change.
- Affected TypeScript checks through `squeal status --wait 60000 <changed-path>...`; no full suite. Bound every direct vitest run with `timeout 600`.
