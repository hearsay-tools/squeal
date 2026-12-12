# Wave 2d brief (spec 032: Slice 1b, the assembly of `status --json`)

One row, 032-08. Waves 2b and 2c proved every section of the status snapshot, and the facts and probes those sections read, against golden contracts generated from TypeScript. This row assembles them into `squeal status --json` (pathless, no `--wait`, no `--full`), byte-identical to TypeScript in the `Rust parity` workflow. Standing worker model (`docs/board.md`): `--runner claude --model opus --effort high`. The worker reads:
- `docs/vision.md` and `docs/styleguide.md`;
- spec D2 to D10;
- the "Inputs for 032-08" tables of `reviews/wave-2b.md` and `reviews/wave-2c.md`, and the notes of `reviews/wave-2b-r2.md` and `reviews/wave-2c-r2.md`;
- the "left to 032-08" section of each of `test/contracts/{policy,presence,status-states,status-sections,policy-facts,host-probes}/README.md`;
- `rust/crates/squeal-code/NOTES.md` and `rust/crates/squeal-presence/NOTES.md`;

and then uses `/worker`.

Rust: `~/.cargo/bin/cargo` (not on `PATH`), toolchain 1.100.1, run from `rust/` with `nice` and `-j 2`. `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` (whole workspace) must be clean. TypeScript tests run as `timeout 600 pnpm exec vitest run <paths> --maxWorkers=2`, never a full suite. Parity runs as `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 900 pnpm exec vitest run test/contracts/cli/`. The Wave 2b and 2c shared rules hold: values keep their JavaScript type end to end, decoders fail on a wrong type, reads are read-only (spec D10), and `src/` gets `export` keywords only.

## Row 032-08: pathless `squeal status --json` at parity

- **Outcome:** the Rust binary answers `squeal status --json` with TypeScript's stdout bytes and exit code in every worktree state the parity cases build, and `cli/status-json` leaves `test/contracts/binary-gaps.ts`.
- **Read:**
  - the command, `status` in `src/cli/main.ts` (:593): `readStatus` with `CLI_READ_RETRY_MS`, `waitConsumer(env)` as the shell session, `importsDetail(false, false)`, then `statusSnapshotJson` (`src/cli/status-json.ts`) and the exit code (0 available, 1 not);
  - `readStatus` and its unavailable results;
  - `snapshot()` in `src/core/status/snapshot.ts` (:192): the order of its sections, which is the JSON key order, and the `notes` it builds inline;
  - `sharedOf` in `src/core/status/node-mismatch.ts`;
  - the Rust crates as Waves 2b and 2c left them: the `*_of` / section builders of `squeal-states` and `squeal-sections`, `squeal_states::PolicyFacts`, `squeal_presence::{daemon_view, status_identity, host::HostProbes, host::host_load}`, and the readers in `squeal-store`;
  - `rust/crates/squeal-cli/src/main.rs` (how `code` dispatches; `status --json` is refused today).
- **Shape:** slice.
- **Where:** a new crate `squeal-status` (the snapshot, called with one store read through `squeal_store::read`, and the JSON form), and the `status --json` dispatch in `squeal-cli`.
- **Wiring:** each input the section crates take as plain data comes from its real source. The sources:
  - **policy facts:** one `PolicyFacts::read(root)` per root for a snapshot. Its error is TypeScript's throwing path; decide and record how it prints, never as default facts.
  - **presence:** the daemon view, with the lock probe inside the read; it runs again on a busy retry, as noted in presence's NOTES.
  - **identity and header:** `status_identity` with the header's revision commit.
  - **host probes:** `HostProbes::new(common_dir)` from the worktree row (`None` without one), and a host load read at most once, lazily, in TypeScript's order.
  - **slot section:** keep `None` (TypeScript threw; no section) apart from `Some([])`.
  - **the rest:** the claimant, the collation (`Collation::from_env`), the clock (`SQUEAL_TEST_NOW_MS` as the parity harness sets it), the shell session, and the fingerprint rules. The last follow the Wave 1 decision still open for the daemon wave; use TypeScript's current pattern for the running Node and say so.
- **Unavailable results:**
  - outside a worktree, a worktree that isn't registered, a missing store, a newer or corrupt store: each with TypeScript's JSON and exit code 1;
  - an error TypeScript throws (an unreadable git file, a run whose `test_files` is not JSON): what TypeScript prints and exits with, or a listed gap with its reason.
- **Clean-ups this row owns:**
  - make `squeal-code`'s `read_summary` public and delete `squeal-sections`' copy;
  - add `imports.header` to `ENCODED` in `test/contracts/store/row-dump.ts` and drop the run-time addition in `test/contracts/status-sections/imports-fixture.ts`;
  - update the stale "row 032-08's to wire" doc comment at the top of `squeal-states/src/input.rs`;
  - review wave-2c-r2 N3: a dangling symlink as the common dir or the `squeal` directory gives TypeScript `null` and Rust `[]`. Use `symlink_metadata` in `squeal-presence/src/host/slot.rs`'s directory walk and add the live cases to `test/contracts/host-probes/`.
- **Parity cases:** extend `test/contracts/cli/cases.ts` with `status --json` cases over the existing fixtures:
  - the seeded slow-tier worktree (exists today);
  - an empty registered worktree;
  - a worktree that isn't registered;
  - outside a worktree;
  - no store;
  - a newer store;
  - a live daemon (lock held by the test);
  - a dead daemon with marks;
  - failures with frames;
  - a recovered-store note;
  - code and lint enabled;
  - a config with problems;
  - an unknown config key;
  - two `LC_ALL` locales, through the subprocess oracle `ts-main.ts`.

  Each passes, or is listed `KNOWN` in `binary-gaps.ts` with its spec line. Listed `KNOWN` are only: an older code or lint store (D8); the pinned-Node probe of `sharedOf` (D10); and the `git status` notice if it reaches `status`. Unlist `cli/status-json` in the commit that makes it pass.
- **Smoke run:** run the release binary's `status --json` on this repository's real store, while a daemon runs, and compare it with `node plugins/claude-code/dist/cli/squeal.mjs status --json` taken at the same moment. The fields that differ only in time are listed. Record the timings of both and the binary size in `squeal-status`'s NOTES, and copy nothing of the store into the repository.
- **Owns:**
  - `rust/crates/squeal-status/**` (new);
  - `rust/crates/squeal-cli/**`;
  - `squeal-code/src/coverage.rs` and `squeal-code/src/lib.rs` (the export only);
  - `squeal-sections/src/code.rs`, `squeal-sections/Cargo.toml`;
  - `squeal-states/src/input.rs` (the doc comment only);
  - `squeal-presence/src/host/slot.rs`, `squeal-presence/tests/host.rs`;
  - `test/contracts/cli/**`, `test/contracts/binary-gaps.ts`, `test/contracts/store/row-dump.ts`, `test/contracts/status-sections/imports-fixture.ts`, `test/contracts/host-probes/**`;
  - `rust/Cargo.lock`.

  A needed change elsewhere is reported, not made.
- **Done when:**
  - the cargo checks are clean;
  - every `status --json` parity case passes or is listed `KNOWN` with its line;
  - `cli/status-json` is unlisted;
  - the TypeScript wrapper run (`SQUEAL_BIN=test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript`) passes every case;
  - the contract drift tests under `test/contracts/` pass on Node 26 and 22.19;
  - a one-byte change to a section's output in Rust fails a parity case (shown, then restored);
  - the smoke run is in the notes.
