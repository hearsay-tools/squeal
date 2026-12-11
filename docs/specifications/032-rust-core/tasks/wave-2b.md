# Wave 2b briefs (spec 032: Slice 1b, the parts of `status --json`)

Four rows on disjoint files, run in parallel; row 032-08 assembles them afterwards and is briefed after their review. Standing worker model (`docs/board.md`): `--runner claude --model opus --effort high`. Every worker reads `docs/vision.md`, `docs/styleguide.md`, spec D2 to D10, `reviews/wave-2.md` ("Inputs for Wave 2b") and `reviews/wave-2-r2.md`, `rust/crates/squeal-code/NOTES.md` (how row 032-07 read the stores and matched TypeScript), then uses `/worker`.

Rust: `~/.cargo/bin/cargo` (not on `PATH`), toolchain 1.100.1, run from `rust/` with `nice` and `-j 2`; `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` must be clean. Each runtime dependency gets a one-line justification in the crate's `Cargo.toml` and the final message; prefer none. A new crate needs no edit to `rust/Cargo.toml` (members `crates/*`). Every row changes `rust/Cargo.lock`; the coordinator merges it. TypeScript tests: `timeout 600 pnpm exec vitest run <paths> --maxWorkers=2`, never a full suite; `pnpm install --frozen-lockfile` once if the tree has no `node_modules`.

## Shared rules

- **Why a golden contract per row.** `status --json` is about 30 sections built by about 12,000 to 15,000 lines of TypeScript (`src/core/status/snapshot.ts` `snapshot()` :192). Each row ports a group of sections and proves them against a golden file generated from the real TypeScript functions, before 032-08 assembles the whole. The pattern is `test/contracts/keys/`: `generate.ts` (run with `pnpm exec tsx`), a committed `.jsonl` with one input and one output per line, a Vitest drift test that regenerates in memory and compares, and a `README.md`. The Rust test reads the `.jsonl` at `concat!(env!("CARGO_MANIFEST_DIR"), "/../../../test/contracts/...")` and fails on any unknown kind.
- **Inputs from other rows are plain data.** Where a section takes a value another row computes (the daemon view of 032-12, the header of 032-13, the policy of 032-11, the host load), the golden line records that value as input, and the Rust function takes it as an argument of a type the crate defines. Row 032-08 wires the real values. Do not wait for another row.
- **Determinism.** Golden files hold no absolute paths, real pids, real clock values or load averages: stores are built in temp dirs from today's fixtures (`test/status/slow-tier-seed.ts`, `test/status/helpers.ts`, `test/code/delivery/helpers.ts`, `test/store/helpers.ts`) with a pinned clock, and paths are written relative to the fixture root. Where TypeScript reads something nondeterministic without an injection point, record why in the README and leave it to 032-08's parity cases.
- **Store access** as in Wave 2: `squeal_store::read` (one short read transaction, bounded busy retry), the snapshot's connection for joins, `code.sqlite` and `lint.sqlite` never migrated (an older one is unavailable, spec D8). No write, no socket, no process spawn. The lock probe of row 032-12 is the one exception D10 names.
- **Strings and sorting.** JavaScript strings through `squeal_json::JsString` where text can hold lone surrogates; `localeCompare` through `squeal-code`'s collator and its locale rule (`squeal-code/NOTES.md`); `.sort()` with no comparator is UTF-16 code-unit order (`squeal_keys::js`).
- **`src/`.** No behaviour change. If a generator needs a function that is not exported, add only the `export` keyword, list it in the final message, and run `pnpm run build` to show `plugins/*/dist` unchanged (`git status`). If a bundle changes, stop and report.
- **Done when, for every row:** cargo checks clean; the row's drift test passes and `cargo test` reproduces every golden line; a one-character change to one golden output fails the Rust test (shown, then restored); a scratch change to one TypeScript input the generator covers fails the drift test (shown, then restored); the README lists each section, the TypeScript function it comes from, and anything left to 032-08.

## Row 032-11: the full config validator in `squeal-policy`

- **Outcome:** Rust reads `squeal.config.json` exactly as TypeScript's `readPolicy` does: every key's default and validation, every problem text (`configProblems`), and the keys a runtime leaves out (`ignoredConfig`).
- **Read:** `src/core/daemon/policy.ts`, `src/core/daemon/config-file.ts`, `src/core/types/policy.ts`, `src/core/status/config-problems.ts`, `src/core/status/ignored-config.ts`, the `vitestExcluded` helper in `snapshot.ts` and `vitestDetected` (`src/core/daemon/runner.ts`), `rust/crates/squeal-policy/` as row 032-07 left it.
- **Shape:** slice.
- **Sections:** `configProblems`, `ignoredConfig` (with the live daemon's version as input), `vitestExcluded`. Extend `squeal-policy` in place behind `read_policy`; keep `ConfigFile`'s states and the per-key fallback. JSON parse errors must reproduce TypeScript's problem text, including Node's message and position (`reviews/wave-2.md`, inputs for 032-11): generate those cases from real `JSON.parse` failures on Node 22.19 and Node 26, and say whether the two differ.
- **Golden:** `test/contracts/policy/`: at least one case per key (valid, wrong type, out of range), an unknown key, nested unknown keys, a non-object file, invalid JSON at several positions, a missing file, an unreadable file.
- **Also:** `reviews/wave-2-r2.md` R2-N1: add `tsconfig.json` to both `paths` lists of `.github/workflows/rust-parity.yml`.
- **Owns:** `rust/crates/squeal-policy/**`, `test/contracts/policy/**` (new), `.github/workflows/rust-parity.yml`, `rust/Cargo.lock`. `squeal-code` depends on `squeal-policy`: keep its four keys' API, or update the call sites in `squeal-code` and say so.

## Row 032-12: presence and identity in a new crate `squeal-presence`

- **Outcome:** Rust decides the daemon's state for `status` as TypeScript's `readPresence` and `statusView` do, and reads the worktree's git identity.
- **Read:** `src/core/presence/` (`decide.ts`, `views.ts`, `facts.ts`, `findings.ts`, `marks.ts`, `stored.ts`, `heartbeat.ts`, `lock-events.ts`, `state.ts`), `daemonOf` in `snapshot.ts`, `src/core/daemon/terminate.ts` (`lifeOf` :164), `src/core/status/git-head.ts`, `src/core/status/identity.ts`, `squeal-store/src/repos/` (row 032-07's `worktree` reader and liveness).
- **Shape:** slice.
- **Sections:** `daemon` (the view), the identity fields of `statusIdentity` (head, commit, branch and what else it spreads), and the presence facts the other sections take as input.
- **Rules:** `.git/HEAD`, loose refs in the git dir then the common dir, then `packed-refs`; never the index, never a spawned git. The lock database `<commonDir>/squeal/locks/<id>.sqlite`, its `.starting`, `.spawned` and `.stopped` marks and `.starting`'s mtime. The `lockFree` probe (`marks.ts:183`: `BEGIN EXCLUSIVE` then `ROLLBACK` on the lock database) runs exactly when TypeScript runs it; it touches no store (D10). Process liveness from `/proc/<pid>/stat` start time on Linux and `kill(pid, 0)` elsewhere, behind a trait so tests and the golden can supply it. Keep the inclusive heartbeat boundary.
- **Golden:** `test/contracts/presence/`: alive, late heartbeat, starting, spawned, stopped, replaced process (pid reused with another start time), dead process with and without marks, lock free and lock held, removed worktree, never registered; HEAD on a branch with a loose ref, with a packed ref only, detached, unborn. Where TypeScript reads `/proc` or `kill` without an injection point, add the narrowest seam the generator needs as an export only if it changes no bundle; otherwise drive the real process states from the generator (a child it starts and stops) and record only the outcome.
- **Owns:** `rust/crates/squeal-presence/**` (new), `test/contracts/presence/**` (new), `rust/Cargo.lock`. Reuse `squeal-store`'s readers; a needed change there is reported, not made.

## Row 032-13: the states sections in a new crate `squeal-states`

- **Outcome:** Rust builds the header and every section derived from the worktree's states, keys, runs and retries, equal to TypeScript's JSON.
- **Read:** `src/core/state/header.ts`, `header-part.ts`, `file-class.ts` (`phasesOf`), `src/core/store/status-reads.ts`, `src/core/status/checks.ts` (`knownFailureCounts`), `src/core/delivery/attribution.ts` (`withTestFileFrames`), `src/core/retry/recorded.ts`, `pending.ts`, `src/core/scheduler/checkpoint-progress.ts`, and in `src/core/status/`: `open-runs.ts`, `holds.ts`, `phase-files.ts`, `focused.ts`, `slot-holders.ts`, `outstanding.ts`, `standing-facts.ts`; in `snapshot.ts` `breakdown`, `inheritedSources`, `openFiles`, `openCheckpoint`.
- **Shape:** slice.
- **Sections:** the header fields `headerWith` spreads, `knownFailures` with frames and recorded load, `knownFailureCounts`, `inherited`, `breakdown`, `holds`, `runsOpen`, the checkpoint fields, the retry fields (`pendingRetriesOf`, load as input), `pendingTestFiles`, `focused`, `slowSlot`, `outstanding`. Daemon view and host load are inputs.
- **Golden:** `test/contracts/status-states/`: the slow-tier seed and variations: failures with frames, inherited states from another worktree, on-request files, held files, a focused run, a slow slot holder, pending retries, a checkpoint in progress, an empty worktree.
- **Owns:** `rust/crates/squeal-states/**` (new), `test/contracts/status-states/**` (new), `rust/Cargo.lock`.

## Row 032-14: the other store sections in a new crate `squeal-sections`

- **Outcome:** Rust builds the remaining store sections of the snapshot, equal to TypeScript's JSON.
- **Read:** in `src/core/status/`: `imports.ts` with `import-environment.ts`, `import-lines.ts`, `import-missing.ts`; `remote-status.ts` (`remoteOf`, `listingFailedOf`, `readStatusDaemonNotes`); `container-status.ts`; `runtime-files.ts`; `unknown-files.ts`; `code-status.ts`; `lint-status.ts` and the lint surface it calls; `squeal-mismatch.ts`; in `snapshot.ts` `recoveryNote`, `importsOf`, and the `notes` it builds; `rust/crates/squeal-code/` for the code store readers.
- **Shape:** slice.
- **Sections:** `notes`, `daemonNotes`, the imports fields (`"newest"` detail, as pathless `status --json` asks), the remote line and `listingFailed`, `containers`, `runtimeFiles`, `unknownTestFiles`, the `code` block (reuse `squeal-code`; code store missing, newer, older-unavailable), the `lint` block (`lint.enabled` false and true; lint store missing, newer, older-unavailable). Header, daemon view and policy are inputs.
- **Golden:** `test/contracts/status-sections/`: each section present and absent, a recovered store note, a remote with a failed listing, two containers, unknown test files, code and lint each in every store state.
- **Owns:** `rust/crates/squeal-sections/**` (new), `test/contracts/status-sections/**` (new), `rust/Cargo.lock`. Reuse `squeal-code`; a needed change there is reported.

## After the four: row 032-08

Assembly in `squeal-status` and `squeal-cli`: `snapshot()`'s key order, `statusSnapshotJson`, the unavailable shapes and exit codes, `sharedOf` and the pinned-Node probe (a `KNOWN` gap), the parity cases (`cli/status-json` unlisted in the commit that makes it pass), and a live-store smoke run. Briefed after the four rows' review, from their READMEs' "left to 032-08" lists.
