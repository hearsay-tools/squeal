# 032 Rust core

Stage: approved (the human, 2026-12-11: approve and dispatch; Slice 1 narrowed; freeze contract-gated; running TypeScript work lands, then a feature freeze). Decision record: `docs/decisions/0006-rust-core-rewrite.md`. Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`, all read at `9793c268d6`.

## Problem

Squeal's daemon costs too much memory per worktree, its daemons wait on each other's SQLite locks, every hook pays a Node start, and Python projects need Node 22.19 only to run Squeal (ADR 0006, Context). The fix is a Rust core with one project daemon per clone. It is months of work, and the TypeScript version must keep shipping meanwhile without the two drifting apart.

## Goals

1. A Cargo workspace under `rust/` on `main` builds and tests in its own CI job, and leaves the TypeScript build, `plugins/*/dist`, Squeal's own watcher and complexity pass, and the TypeScript CI run untouched.
2. Every frozen surface (D3) has an executable contract: a file generated from TypeScript, checked by Vitest for drift and by `cargo test` for equality. A change on either side that breaks equality fails CI.
3. Any black-box test that spawns the CLI can be pointed at the Rust binary through `SQUEAL_BIN`, with a per-binary gap list in spec 016's `KNOWN` / `UNEXPECTED PASS` pattern.
4. Slice 1: the Rust binary answers `squeal --version`, pathless `squeal code [--json]` and pathless `squeal status --json` with stdout and exit code byte-identical to TypeScript on fixture stores, and reads the live stores of running TypeScript daemons safely.
5. Later waves (D12) reach a hard cutover where the Rust project daemon serves every worktree of a clone on the existing stores, preserving JavaScript results. Native pytest and process checks re-key once (D14).

## Non-goals

- Shipping any Rust binary to users before the cutover wave. Until then `rust/` is development only.
- Any Rust write to live `store.sqlite`, `code.sqlite` or `lint.sqlite` before cutover. Exercise writers only on isolated development stores.
- Rewriting Vitest, Jest, node:test or ESLint integration. They stay in the Node runner host (ADR 0006, decision 2).
- Changing TypeScript behaviour to suit Rust, beyond the test hooks of D6 and D7.

## Design

### D1. Layout

```
rust/
  Cargo.toml            workspace: resolver 3, edition 2024, rust-version, [workspace.lints]
  Cargo.lock            committed; CI builds --locked
  rust-toolchain.toml   exact channel 1.100.1; components clippy, rustfmt
  rustfmt.toml          max_width = 100 (biome's lineWidth)
  crates/
    squeal-json/        JSON output identical to JSON.stringify (D9)
    squeal-keys/        byte sequences and hashes of every key; no I/O (D4)
    squeal-store/       read-only access to the three stores (D8)
    squeal-cli/         the `squeal` binary
test/contracts/
  keys/                 vectors.jsonl, generate.ts, keys.test.ts (D4)
  store/                schema.sql, rows.jsonl, generate.ts, store.test.ts (D5)
  cli/                  parity cases and cli.parity.test.ts (D7)
  binary-gaps.ts        per-binary gap list (D6)
```

Later crates (`squeal-wire`, `squeal-daemon`, `squeal-watch`, `squeal-hosts`) are added by the waves that need them. Lints: `unsafe_code = "deny"` in the workspace, allowed only in a module that needs it (allocator, `setsid`); clippy with `-D warnings`. The binary's version string is read from the repository's `package.json` at build time by `squeal-cli`'s `build.rs`, so `squeal --version` agrees with TypeScript without a second version field. Runtime dependencies, one line each, are named in the row that adds them (`docs/styleguide.md`); research proposes `rusqlite` (bundled), `sha1`, `sha2`, `serde`, `serde_json` (`preserve_order`) and, with the daemon, `tikv-jemallocator` (`research/toolchain-and-platform.md` 6).

### D2. Isolation from the TypeScript side

Wave 0 changes exactly these (`research/toolchain-and-platform.md` 5):

- `.gitignore`: `/rust/target/`. Ignored paths leave Squeal's watcher, the complexity pass and biome.
- `.github/workflows/ci.yml`: `"!rust/**"` in both `paths` lists, so a change only under `rust/` starts no TypeScript run.
- `.github/workflows/rust.yml`, workflow name `Rust`: the same triggers and concurrency as `ci.yml`, paths `rust/**`, `test/contracts/**` and itself. Matrix `ubuntu-24.04`, `ubuntu-24.04-arm`, `macos-26`. Steps: toolchain from `rust-toolchain.toml`; cache of the cargo registry and `rust/target` keyed on OS, arch, toolchain file and `Cargo.lock`; `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked`. The parity tests of D7 run in a second workflow, `.github/workflows/rust-parity.yml` (`Rust parity`, amended 2026-12-11, `reviews/wave-2.md` N1): one `ubuntu-24.04` job sets up Node 22.19 with pnpm, builds the binary and runs `test/contracts/cli/` with `SQUEAL_BIN` pointing at it. Its paths are `rust/**`, `src/**`, `test/**`, `package.json`, `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `vitest.config.ts` and itself, so a TypeScript change to a command's output or to a fixture also runs it.
- No `package.json` script (it is a key source; a script there re-pins the key format). Generators run as `pnpm exec tsx test/contracts/<contract>/generate.ts`.
- No change to `tsconfig*.json`, `vitest.config.ts`, `biome.json`, `squeal.config.json` or `scripts/check-*.ts`. Contract files are `.jsonl`, `.sql` or `.txt`, which biome does not check.

### D3. The frozen surfaces and how a change to one lands

Frozen from Wave 0's landing until cutover:

1. **Store schemas**: every table, column, index and trigger of `store.sqlite`, `code.sqlite`, `lint.sqlite`, the `user_version` (1), the pragmas, and the lazy tables (`research/frozen-store-and-keys.md` 1).
2. **Stored encodings**: deflated import walks and closure paths, walk hashes, walk views (`VIEW_ENCODING`), coverage records (`COVERAGE_RECORD_VERSION`), environment descriptors, failure-text ids, complexity counts (`COUNTER_VERSION`), the meta families that feed keys.
3. **Keys**: `KEY_FORMAT_VERSION` (21) and every input of the environment hash, check key, dependency segment, runtime identity, file and listing hash, lint key and fingerprint, code body hash, worktree id and clone id (`research/frozen-store-and-keys.md` 2).
4. **Runner-host wire protocol**: the marker framing, the 22 methods, 2 notices and 7 events and their payloads (`research/wire-and-cli-contracts.md` 1).

"Frozen" means contract-gated, not forbidden. TypeScript maintenance work may still need an additive change (row 025-58 adds a table and raises `VIEW_ENCODING` today). Such a change lands with its contract files regenerated in the same commit, which CI enforces, and with a `rust-parity` row on this spec's board naming the Rust follow-up. A breaking change (a removed or renamed column, a `user_version` raise, a `KEY_FORMAT_VERSION` raise, a changed protocol message) needs the human's approval first. The CLI JSON shapes of `status`, `code`, `ps` and `impact` are not frozen: the parity tests of D7 compare against TypeScript's own output, so a TypeScript change shows up as a failing case that becomes a `KNOWN` gap with a row.

There is no separate baseline release: the contract files are generated from `main` when Wave 0 lands. If row 025-58 (a new `store.sqlite` table, `VIEW_ENCODING` raised) lands after that, it regenerates the store contracts in its own commit, the first use of this rule; its coordinator is told when Wave 0 lands.

### D4. Key vectors

`test/contracts/keys/vectors.jsonl`: a header line `{"contract":"squeal-keys","keyFormat":21,"encodings":{...}}`, then one `{"kind","name","input","output"}` per vector, bytes in hex. `test/contracts/keys/generate.ts` produces it by calling the TypeScript functions listed in `research/frozen-store-and-keys.md` 3, over the validity corpus's `key` cases plus edge inputs: astral and private-use characters in paths, U+FEFF and U+0085 in text, a listing path, a null hash, a sha256 repository, an empty environment. Unexported helpers it needs (`bodyHash`, `storeFailureText`) get a named export; nothing else in `src/` changes.

`test/contracts/keys/keys.test.ts` regenerates in memory and fails on any difference with the file. `rust/crates/squeal-keys` reads the same file in `cargo test` and must reproduce every output. The three traps found by experiment are explicit functions in `squeal-keys`, each with its own test: UTF-16 code-unit ordering for every sort, the JavaScript `\s` class (U+FEFF yes, U+0085 no), and Node's stat time `sec * 1000 + nsec / 1e6` in f64.

`test/keys/key-format.test.ts` stays as it is; it guards releases, the vectors guard the port.

### D5. Store contracts

- `test/contracts/store/schema.sql`: TypeScript creates fresh stores, forces every lazy table, index and trigger, and writes `sqlite_schema` sorted by type and name plus the pragmas. Vitest fails on drift. `squeal-store`'s tests assert that every table and column its readers name exists there.
- `test/contracts/store/rows.jsonl`: TypeScript writes a scratch store through the real repositories with a pinned clock (a worktree, revisions, checks, results with failure text, states, transitions, a deflated import walk, a coverage record, meta families) and dumps every row as typed JSON, integers and reals apart, blobs in hex, plus the decoded form of each encoded column. Rust loads the `.sql` with those rows into an in-memory database, decodes, and must print the same JSON.
- Tolerance cases, each a Rust test on a mutated copy: an extra column (`checks.runner`, left by 0.1.303 in real stores), a missing lazy table (read as empty), an unknown meta key, a `user_version` other than 1 (refused).

The reverse direction (Rust writes, TypeScript reads) is a cutover-wave contract.

### D6. The `SQUEAL_BIN` hook

`test/helpers/squeal-bin.ts` returns the argv prefix that starts the CLI: `[process.execPath, <script>]` by default, `[$SQUEAL_BIN]` when set. The four spawn sites use it: `test/daemon/helpers.ts` `spawnCli`, `test/e2e/harness.ts` `#runCli`, `test/e2e/at-commit-kit.ts` `squeal()`, `test/integration/wait-daemon.ts`. `bench/lib.mjs` already accepts a launcher with no `node` prefix and needs nothing.

`test/contracts/binary-gaps.ts` maps a test id to a spec 016 `Gap` per binary and reuses `verdictOf` and `accepted` from `test/kit/verdicts.ts`: a listed gap that passes is an `UNEXPECTED PASS` and fails, so the list cannot go stale.

The existing black-box tests barely exercise `status` or `code` as a subprocess (8 calls; 173 files call `main()` in process), so `SQUEAL_BIN` alone proves little for Slice 1. It is the hook later waves use as the Rust binary grows; Slice 1's proof is D7.

### D7. Parity tests

`test/contracts/cli/` holds one case per command and fixture: a store recipe built with today's fixtures (`test/status/helpers.ts`, `test/code/helpers.ts`), the argv, and a pinned clock. `test/contracts/cli/cli.parity.test.ts` runs each case through TypeScript's `main()` in process and through `$SQUEAL_BIN`, and compares stdout bytes and exit code. It is skipped when `SQUEAL_BIN` is unset, so the ordinary suite and Squeal's own daemon never run a stale binary, and required in the `Rust parity` workflow (D2). A case may carry locale variables; its TypeScript side then runs `main()` in a subprocess with them, because ICU reads the locale once per process.

Both sides read the clock from a test-only variable, `SQUEAL_TEST_NOW_MS`, when set. In TypeScript that is one line where `src/cli/main.ts` builds `io.now`; the name follows the existing `SQUEAL_TEST_*` variables. It changes the plugin bundles, so Wave 0 raises the version and goes through review like any product landing.

A live-store smoke check (this repository's own stores, clock-derived fields masked, retried once) is a manual step in a row's notes, never a CI gate.

### D8. Reading the stores

`squeal-store` opens each store read-only through `rusqlite` with SQLite bundled at 3.51.3 or later (the WAL-reset fix). Rules (`research/frozen-store-and-keys.md` 1 and 5):

- columns selected by name, extra columns ignored, a missing lazy table read as empty, a `user_version` other than 1 refused with a message that names the store;
- one short read transaction per command, never held across a wait (a long reader stops WAL reset);
- busy retry up to 5 s, as `CLI_READ_RETRY_MS`;
- no write, no checkpoint, no migration. Where TypeScript `status` would migrate an old `code.sqlite` or `lint.sqlite` in place, Rust prints that section as unavailable; the parity case for it is a `KNOWN` gap until cutover.

Measured: 150 read-only reads beside live daemons, 0 errors, p95 1.74 ms (`research/frozen-store-and-keys.md` 5).

### D9. JSON output

`squeal-json` writes JSON the way `JSON.stringify(value, null, 2)` does: insertion order, the same string escaping (serde_json already matches), and numbers by ECMAScript `Number::toString` (`3` not `3.0`, `0` not `-0.0`, `100000000000000000000` not `1e+20`, `0.0000015` not `1.5e-6`). Integers stay integer types end to end. A table-driven test compares it with Node's output on the probe's cases (`research/wire-and-cli-contracts.md` 3).

### D10. Slice 1

- **1a.** `squeal --version`; pathless `squeal code`, `code --json`, `code --changed`, `code --told`. Needs: worktree root, common dir, worktree id (sha256 of the real path, first 16 hex), the `squeal.config.json` subset that `code` reads, read-only `code.sqlite` and `store.sqlite`.
- **1b.** Pathless `squeal status --json`, without `--wait`, `--at` or paths. Needs in addition: `.git/HEAD` and refs, the presence rules (`presence/decide.ts`, `views.ts`) including the daemon lock probe, `/proc/<pid>/stat` and `kill(pid, 0)`, and the code and lint status sections.

Neither opens a socket, spawns git or hashes a file. Three TypeScript paths inside these forms do more (amended 2026-12-11, Wave 2 brief): text `code` with no live daemon and recorded file hashes runs `git status`, and `status` with `shared.ref` set and a Node mismatch runs the pinned Node; both are parity cases listed `KNOWN` until Waves 3 and 5. `status`'s lock probe (`lockFree`: `BEGIN EXCLUSIVE` then `ROLLBACK` on the daemon lock database) touches no store, so Rust does the same. TypeScript sorts `code`'s lists with ICU `localeCompare`; Rust uses an ICU collator proven against it. Moved out of Slice 1, with reasons from `research/wire-and-cli-contracts.md` 3: text `status` (needs the formatter and a `git status` comparison), `code <path>` and `status <path>` and `--wait` (socket clients), `ps --json` (a `/proc` scan, `ss`, `docker ps`; needs a `/proc` root option for tests), `impact` (needs the import graph and glob matching).

### D11. Toolchain

Exact channel 1.100.1, the version on GitHub's Ubuntu and macOS arm64 images, with `clippy` and `rustfmt` named because the Ubuntu images list no clippy. This host has 1.99.1 without clippy; `rustup toolchain install` inside `rust/` fetches the pinned one. `cargo` is not on the default `PATH` here: briefs use `~/.cargo/bin/cargo`. Builds on this host stay small (`-j 2` for probes); a measurement that needs a quiet host runs on boat.dev.

### D12. Roadmap to cutover

Each wave is briefed when the one before it is reviewed. Rows that change the daemon, store, scheduler, hooks or delivery compare `bench/` cells (`docs/process.md` 6c).

| Wave | Content | Key decisions it carries |
|---|---|---|
| 0 | Scaffold and CI (D1, D2), key vectors (D4), store contracts (D5), `SQUEAL_BIN` and the test clock (D6, D7) | this spec |
| 1 | `squeal-json`, `squeal-store`, layout and ids, `--version`; `squeal-keys` reproduces `keys/vectors.jsonl` | D4, D8, D9 |
| 2 | Slice 1a: `code` at parity, the `Rust parity` workflow (landed 2026-12-11); Wave 2b: Slice 1b, `status --json` at parity in five rows (four section groups proven by golden contracts, then the assembly) (amended 2026-12-11: about 12,000 to 15,000 lines of TypeScript) | D7, D10 |
| 3 | Text `status`; `ps --json` behind a `/proc` root | |
| 4 | Runner-host wire types (`squeal-wire`) with golden frames from TypeScript; a Rust client that starts today's Node host | the host must be the exact bundle version it names |
| 5 | Watcher (inotify, FSEvents), revisions, keying and scheduling in a `WorktreeEngine` with explicit environment and temp directory | D14: verified host identity or native identity |
| 6 | Project daemon per clone: one socket, engines per worktree, one prioritized writer per store with idle `shrink_memory`, jemalloc with background threads and idle purge, detach through `systemd-run --user --scope` with `setsid` fallback | `research/toolchain-and-platform.md` 3, 4 |
| 7 | Hooks in the binary for Claude Code, Codex and Antigravity; Pi and OpenCode shims on the clone socket | |
| 8 | pytest and the process and container hosts in Rust | |
| 9 | `impact`, the import graph (`oxc_parser`, `oxc_resolver`), complexity (tree-sitter), lint, `checks` and `ci` | |
| 9.5 | Remote execution (`src/core/runner-host/remote/` SSH transport and tunnels, Proxmox/boat.dev/SSH providers, machine leases/claims/pool router, git/tar/blob-cache tree sync, remote install/disk checks/dormant-wake/coverage pull, and `squeal remote` CLI commands) in 3 to 4 small landable slices (amended 2026-12-14, task `152e8132`) | |
| 10 | Correctness: the kit K1 to K10 and the black-box suites through `SQUEAL_BIN` with no unexpected gap; `bench/` against the tuned TypeScript baseline | |
| 11 | Shipping: four static targets (`linux-x64` and `linux-arm64` musl, `darwin-arm64`, `darwin-x64` built on arm64) as release assets with a sha256 descriptor inside a version-checked bundle directory; launcher and `install.sh`; the confirmed cutover in `squeal update` | ADR 0006 decision 6 |
| 12 | Cutover release and dogfooding (`lessons.md`) | |

**Stable 0.2 (2026-12-30, 032-1170).** The human: "We never updated the codebase to make rust the default option and we never updated the hub to serve it as a regular update." This supersedes Wave 11's confirmation step. A stable update, plugin refresh or plain install selects Rust without a second command. A hook never waits for the download. It says when tests are not watched and how to retry. Wait for the groups already running, not for all worktrees to go idle. Keep one daemon and the existing stores. One revalidation is acceptable. The installation journal records the previous version and checksum or the verified 0.1.812 packages outside the plugin cache. Explicit rollback keeps that version through refresh until an explicit update. Reject an unknown, ambiguous or changed target. See [the release checks and entry boundaries](tasks/032-1170.md).

### D13. Maintenance mode for TypeScript

TypeScript rows already in flight on 2026-12-11 (running, in review, landing, or dispatched to a worker; listed in `status.md`) land as planned. After that, and from Wave 0's landing at the latest, `src/` takes bug, provenance and crash fixes only. A TypeScript behaviour fix adds a regression case that both implementations must pass (a contract file or a parity case) and a `rust-parity` row on this board. New features are specified for Rust. The rule is in `docs/process.md`, "TypeScript maintenance mode" (the human approved it, 2026-12-11).

**Replacement work (2026-12-22, task `8e974372`).** Do not fix TypeScript now. Record a defect already present in TypeScript for a later Rust fix rather than holding beta.7 to fix it. Keep the failed evidence. Distinguish a shared defect from a new or worse Rust outcome under D15. See the [beta.7 working rules](tasks/beta-7.md#working-rules).

**Entry and install code (2026-12-30, 032-1170).** The human approved this exception to D13 for the D12 decision above. TypeScript can build and start the installed entries, including the names cached launchers import. It cannot ship a second engine or open a store in those entries. Keep the old implementation only for comparison builds. Do not change the pinned Codex adapter or seed.

### D14. Daemon boundaries (2026-12-12)

- For JS projects take `nodeVersion`, `platform` and `arch` from the exact-version `HostStarted.host`, not the caller's PATH or the daemon. Use the existing environment encoding. For native pytest and process hosts use a stable non-Node identity in the version slot and Node platform and architecture names (`linux`/`darwin`, `x64`/`arm64`). This is one intentional cache miss at cutover, an exception to ADR 0006's no-rerun goal, not a global key-format change.
- Use Node 26's `VtPattern::Node24_21` when computing a new failure fingerprint, independent of the producing runtime. Keep stored fingerprints. A colon-form ANSI failure recorded under the old rule can announce a change once. Preserve UTF-16 through error projection. Retain both patterns in contract tests.
- Wave 4: `squeal-wire` uses D9 ordered JSON in compact marker lines. The current `HostMethod` union has 22 members, not 20 as counted in the survey. Keep protocol 1 and verify the protocol and exact bundle version at start. Bound child shutdown, separate stdout frames from diagnostics and use only the supplied worktree cwd, environment, executable and temp directory. Send git path lists on stdin or within explicit count and byte bounds. Never reuse the CLI's unbounded signal wait for the daemon.
- Before reuse in engines, own policy per root per read, share states and keys within one snapshot attempt only, and release SQLite reads before external waits. Keep host probes independent of reporting crates. Read slot directories from the worktree environment. Give stored outage decoding and worktree exit bounds one owner each (`quality/2026-12.md`).

- Wave 5 exception (2026-12-13, [#379](https://github.com/hearsay-tools/squeal/issues/379)): a run can still report a stale pass when an ignored patch behind a symlink is replaced after selection and the replacement changes and reverts through a visible hard link. The reproduced test reads the temporary value with runtime observation off. Defer only this replacement case, not edits through a hard link to the original patch. Triage will decide timing relative to cutover.

### D15. Which differences matter (2026-12-13)

Start with exact parity. Preserve machine output (including D9 bytes), exit status, ordering where observable, keys, stored data, protocol, lifecycle and side effects. Preserve correctness, provenance and uncertainty: losing a warning, a path, an action or a distinction between stale and current is not wording. Explicit byte contracts, including Slice 1, still apply. Keep all existing holds, named exceptions and gap deadlines.

Outside those contracts, Rust need not copy an incidental TypeScript quirk or the punctuation of human prose. Document the particular difference, both observations and why no consumer, meaning or remedy changes in the row and its review. Test what remains invariant. For example, a differently wrapped explanatory paragraph can qualify; a different suggested command cannot. Do not mask output, loosen a comparator or add a blanket gap to make a case pass. If a contract or consumer is in doubt, keep exact parity until resolved.

**Opt-in beta release decisions (2026-12-22, decision 73344).** For a beta, block on a wrong test result, tests or alerts not working in normal use, damage to files or machines, or a broken rollback. Keep the other findings for later. This overrides earlier beta gates, not stable requirements. Preserve failed, incomplete and unmeasured checks as such. Test-only changes, retries and diagnostics do not need a new decision. Do not retry a failing product result into a pass.

For Linux beta.7, ship [candidate 9 only after the Cezar check](tasks/beta-7.md#decision-73344-frozen-linux-beta7). This supersedes the earlier Linux timing, review and delivery holds for that release only. The operator accepted the known idle and overload misses, not a failure of that check. Recommend at most three worktrees. No further corrections in beta.7. Candidate 10 becomes beta.8 after publication.

**Named wait deadline (beta.8 work, 032-512, 2026-12-22, decision 68546).** The Rust CLI adds `deadline` to the [Status JSON](../../../plugins/claude-code/skills/squeal/references/commands.md#status-json) reasons for `squeal status --wait <ms> <path>...` only. If the first fully validated decision that would give a pass or failure finishes at or after the deadline, return `outcome: timeout`, `result: none`, `reason: deadline`, `code: 3` and exit 3. This includes a failed `--check`. Keep `wait` and `selection` identical. Keep genuine no-verdict reasons, the revision, file states, known failures, completeness, focus and unmatched paths. A current file is not a verdict for the request.

Use the same instant for eligibility and `waitedMs`, after checking the local store and classifying the selection. Compare before rounding. Printing later does not invalidate a timely verdict. On `deadline`, repeat the same wait, including any `--check`, before relying on the result. No change to snapshots, waits without paths or TypeScript. See [011 C6](../011-core/spec.md#c6-status) and [C15](../011-core/spec.md#c15-named-demand).

**Approved restart difference (032-362, 2026-12-21, decision 16784).** Under `lookup-only`, 0.1.812 detected edits after an ordinary stop but left their misses idle. Rust queues affected misses when the startup revision proves changes against the saved worktree ledger, with or without a previous test result. Keep this difference per [011 C4](../011-core/spec.md#c4-scheduler-and-result-validity). A first observation without that evidence is still a baseline. No change to stop or delivery rules. See [the restart controls](research/beta-5-r6-stop.md).

**Unfinished edits (032-416, 2026-12-21, decision 26902).** Stable stores pending work with the edit. Rust can [stop after recording an edit but before scheduling it](research/beta-5-r6-unplanned.md). Recover only proven unfinished Rust edits on the next eligible start, preserving their original boundaries and priority. Include newly discovered tests affected by those changes. Reuse trusted results and respect existing pending work. If stable ran in between and no usable evidence settles an affected test at its current inputs, run it even if that repeats work. Never synthesize demand from stable-only revisions, an unrelated miss or a recreated worktree. See [the mixed-version cases](reviews/beta-5-r6-planned-early.md) and 011 C4.

**Matching inputs for idle delivery (032-415, 2026-12-21, decision 26902).** A [temporary withdrawal](research/beta-5-r6-idle-cut.md) must not erase a notification owed for an exact key, including at a turn end, during a new wait or after a restart. Keep the prior key only for that notification. It cannot establish freshness, authorize work or wake a consumer. Require confirmation of the same key before delivery. A confirmed different key, genuinely unkeyable file or removal ends the old obligation for that file. Keep normal checks for the session, turn, deadline and vote. No new eligibility, longer wait, or change to D3 or 011 C9.

**Linux-first beta.7 (2026-12-22, decision 65484).** Defer macOS for this opt-in prerelease. Keep [the Darwin failures](tasks/beta-7.md#506-macos-after-linux-verification) recorded, not passed. Ship the two verified Linux bundles and their descriptors only. Both Linux Rust jobs and all core, review and Linux release checks remain required. Do not infer platform specificity from a Linux pass. No change to the four-target shipping plan for stable.

**Delayed idle wake in beta.7 only (032-398, 2026-12-21, decision 40230).** If the daemon exits while an attended Claude Code session is idle with a test pending, the native waiter can exit silently. After restart the session may receive the failure at its next prompt or tool call instead of waking immediately as in 0.1.812. [451 reproduced this difference](research/beta-7-waiter.md). Only the opt-in beta.7 may defer this wake. The test must still run and its verdict reach the right session exactly once. Restore automatic waking [immediately after beta.7](tasks/beta-7.md#first-fix-after-publication). No exception for a lost result, a different consumer or a later release.

**Worktree restart in beta.7 only (032-398, 2026-12-22, decision 48304).** The same delay is permitted when just the worktree engine restarts while the shared daemon continues serving a sibling. Both restart cases require the actual current failure to reach the original session exactly once on its first subsequent prompt or tool batch. There is no exception for an uninterrupted session, missing work or duplicate delivery. Disclose both cases and fix both first after publication.

**TypeScript stress baseline in beta.7 only (032-435, 2026-12-21, decision 45436).** The [known 300-second timeout](tasks/beta-7.md#decision-on-the-typescript-stress-baseline) of the TypeScript control under six-worktree CPU stress need not block the opt-in beta.7. Report it as a failure, not a pass. That decision did not cover Rust.

**Late Rust stress results in beta.7 only (032-435, 2026-12-22, decision 58756).** The [same broad-edit timeout](tasks/beta-7.md#493-six-worktree-throughput) in Rust need not block the opt-in beta.7 when it roughly matches current TypeScript behavior. Require later current passes without intervention, correct notifications, clean stops and intact stores. Keep the failed scorecard and disclose it. Fix the delay after 398. Neither stress decision excuses lost work, a wrong verdict, a different failure, normal use, CI, review, stable or a later release.

**Closed stress proof in beta.7 only (032-435, 2026-12-22, decision 62579).** The [live check](tasks/beta-7.md#candidate-7-stress-and-live-check) may also miss its 120-second window for those same pending broad edits. Require all 3,000 current passes at the expected revisions in the closed stores, without a new test request. Keep the notification, shutdown and integrity requirements above. Report both missed deadlines as failures. A closed result does not establish when the work finished. No exception for another error or workload.

**Active stress shutdown in Linux beta.7 only (032-509, 2026-12-22, decision 66144).** For the same six overloaded edits, [an explicit benchmark stop during execution](tasks/beta-7.md#decision-on-active-work-at-shutdown) may leave the closed check incomplete. Require the missed path in the pending selection, progress on its worktree without another request and work still in flight at shutdown. Keep the earlier notification, correct verdict, clean stop and integrity requirements. Report all failures and unknown completion. No exception for stalled or lost work. Follow up in 493 after 398.

**Managed lint in beta.7 only (032-434, 2026-12-22, decision 54157).** Disclose that on Node 22.19.0 the shared provider can fail to load ESLint 9.39.1 and return no lint verdict, also on stable. Keep [that result](research/beta-7-managed-r5.md) failed. Require a separate managed pass with 9.39.5, not a change to the user's dependencies, loader or v6 identity.

**SSH after traffic loss in beta.7 only (032-494, 2026-12-22, decision 59498).** [Stable and Rust retained both old runners](research/beta-7-ssh-comparison.md) after release. The opt-in beta may defer this idle retention and the native client's lack of connection sharing (026 D8.1) only with no worse runner retention or observed active overlap, automatic Rust recovery, correct results and clean local shutdown and lease release. Disclose both. Fix in Rust after 398 (495–496). A released lease is not proof of guest shutdown. No exception for continued tests or conflicting writes.

**Benchmark observation (032-435, 2026-12-22, decision 54390).** During Rust startup settlement only, [486](tasks/beta-7.md#486-one-pinned-settle-observation) permits one further read of Stats after a recorded canonical Busy from the already pinned ready server. Keep both deadlines, identity checks and all measured work. A refusal is never evidence of readiness. No other retry or exception for a failed measurement.

**Approved stop advice difference (032-373, 2026-12-21, decision 18549).** After a change on disk, the 0.1.812 stale-results notice can recommend the next hook even under `stop --until-start`. Rust gives the remedy allowed by 011 C9: only `squeal start` lifts that hold. An ordinary stop needs an edit observed by a hook or an explicit start, not just another hook. Keep start-in-progress precedence and existing machine output. This concerns the advice only, not whether a hook starts a process. See [the reproduction](research/beta-5-r6-stop-launch.md).

**Approved history-only process (2026-12-21, decision 20370).** Unlike 0.1.812, a stopped hook may start a clone for history only (011 C9). With no sibling keeping it alive, use one 60 s idle period after last use, including time spent waiting to retire history. Drain and fence safely. Never start validation for the stopped root or report it active. Preserve the stopped notice, owed failures and session cleanup for shell hooks, Pi and OpenCode, including after process replacement. A vote follows host acceptance, not binding or preparation. A lost offer remains owed. Preserve genuine start precedence, ordinary stop until a changed print and held stop until `squeal start`. This does not change D3 or waive delivery parity. See [measurements](research/beta-5-r6-stop-cost.md) and [JS paths](research/beta-5-r6-stopped-js.md).

**Stop notice at registration (032-393, 2026-12-21, decision 22294).** Match 0.1.812's first heartbeat at registration for the hook header's 10 s startup grace only. Record one Rust-private timestamp per worktree in the serving daemon's engine registration transaction. A committed registration at or after the start the session was told about ends that grace, even if startup then fails or a stop arrives before the first engine update. A rolled-back registration, a sibling or a history-only process cannot end it. Preserve a genuine start in progress. This is not a heartbeat publisher or proof of validation. Do not change public timestamps, stop eligibility, acknowledgement, schema or D3. See [the missing notice](research/beta-5-r6-stop-warning.md) and [the registration comparison](research/beta-5-r6-start-evidence.md).

### D16. Cold hook startup and execution-host capacity (2026-12-21)

- **First registration (032-356).** A SessionStart may hand off a bounded request to the same starting clone daemon so eligible validation can start after the hook exits. Do not rely on another prompt. Keep existing hook deadlines, eligibility, settings and stop checks. Accept distinct worktrees joining the same startup. Expire stale requests. No new helper process, registration data in launch arguments, worktree environment on disk or process-global environment change. Starting validation is not opening a consumer, acknowledging a delivery or proof of watch readiness. Preserve lookup-only baselines and the Before contract. Test the D15 restart exception separately: a startup handoff is not a saved snapshot. Test an actual first edit after late startup, not just registration. Stop and report if a safe handoff is not possible.
- **Capacity (032-355).** Restore 011 C10 and 021 D18 as amended, per user on the execution host, including fair sharing across clones, the configurable 75% background default, progress floor and foreground exceptions. A remote run skips local admission. A local fallback reacquires the appropriate local permits before execution. Preserve mixed-version coordination. Test both directions of saturation and fallback. No user settings change or exemption from the benchmark.
- **Known Vitest minimum (032-376, decision 19219).** Keep [026-33](../026-tiered-and-cloud-execution/tasks/wave-13.md). If a leased multi-file tier needs two workers but the execution host or project can never grant more than one, take one permit and submit the batch intact. Vitest can still run two processes. If two permits can fit but only one is free, wait for two. Neither a background budget nor a fair share is a permanent cap. This does not change foreground exceptions, explicit group limits or the lazy first return without a local width table.
- **Personal capacity settings (032-403, decision 25924).** Honor valid regular personal settings files that 0.1.812 accepts, including files over 1 MiB and values nested more than 1,000 levels deep. Do not lose a host limit, repository limit or background share because another field is large or deep. Honor equivalent numeric spellings. If Rust cannot safely process the file, or it is a pipe or device, explain the problem and refuse affected work rather than guessing a limit. Keep stable's handling of missing files, ordinary read errors and malformed data. This concerns the user's `config.json`, not project policy or Git config. See [the reader comparison](research/beta-5-r6-capacity-inputs.md).

### D17. Runner contract and declared facts (2026-12-25)

Approved by the human, 2026-12-25 (task `c15c0ec0`, decision 528). The full text is [research/runner-contract.md](research/runner-contract.md); this section holds what binds.

- **Runner and place are separate.** What is known about a runner or a place before anything runs, and never changes, is a declared fact in one of two tables. What the engine does with a host stays a method of that host. A case with its own reason stays a named function.
- **`Kind` stays closed, with four runners.** No plugin system, registry or trait objects. The wire's `HostRunner` does not change (D3). Each table names every runner, without a default arm. Facts are never stored, sent or part of a key.
- **The six contract rules** hold for every runner and place, with a test for each (rows 032-721, 032-722). How hosts cancel, prove an install and recover stays different on purpose.
- **Migration in six slices**, S1 to S6. Each keeps behaviour, is reviewed and can be reverted alone. S1 starts after the hook checkpoint beta. A slice that changes a verdict, key, provenance or message stops.
- **Speed.** Timing gates no beta. Before a stable Rust release, every runner (Vitest, node:test, Jest, pytest, and Vitest with pytest) is as fast as the TypeScript stable, with 10% slack (the human, 2026-12-25): the median of `bench/runners/run.sh --measure 3` is at most 1.1 times stable's, for the first full pass and for a branch switch. The coordinator reads the limit as holding for the hook times of that report too. Beta.99 meets it for a branch switch on Vitest and node:test. Its first full pass is slower on node:test and pytest, and has no valid time yet on Vitest, Jest and the mixed project, because `run --all` ended without a verdict there (rows 032-723, 032-734, 032-735).
- **Coverage of node:test and Jest** (row 032-726) must work as in stable before a stable Rust release. It is not started now.

### D18. Finish line for the stable Rust version (2026-12-26)

Accepted by the human on 2026-12-26 ("This list looks good"). The stable Rust version is ready to be released, when the human asks for it, once all six hold:

1. The changes that were already built on 2026-12-26 are in a beta, or dropped with a reason.
2. Every runner takes at most 1.1 times the time of the current stable, shown in one full run of the benchmark and in the runner measurement of D17. Edits in a container are the exception (the human, 2026-12-27): below 1.5 times stable is acceptable for now, and the rest is handled after everything else on this list is ready.
3. One independent review has read everything that is not on main.
4. macOS works: the packages install, take over from stable and roll back, and the tests pass there.
5. Coverage of node:test and Jest works as in the current stable (D17, row 032-726; the human, asked separately on 2026-12-26: "Before stable").
6. The human has used it for a week without a new serious fault.

Until then only serious faults of normal use are repaired: a wrong test result, a message that never comes, damage to files or machines, a rollback that fails. Every other find is a board row for after this release.

## Testing

- Wave 0: the contract files regenerate identically (`test/contracts/**/*.test.ts`), and a deliberate edit of one key input fails the Vitest drift test; the `Rust` job runs green on all three runners on the scaffold; a push touching only `rust/` starts no TypeScript run; with `SQUEAL_BIN` pointing at the TypeScript bundle, the parity harness passes against itself.
- Wave 1: the same deliberate edit also fails `cargo test` once `squeal-keys` reads the vectors.
- Slice 1: every case under `test/contracts/cli/` is byte-identical; the tolerance cases of D5 pass; a live-store smoke run on this repository is recorded in the row notes.
- Affected checks through `squeal status --wait`; full-suite coverage from CI (`docs/process.md`, test runs on a shared host).

## Open questions

1. Settled 2026-12-12 (the human): D14. Preserve JS keys, re-key native pytest and process checks once.
2. Settled 2026-12-11 (the human): Slice 1 is D10; `ps --json` in Wave 3; `impact` in Wave 9.
3. Settled 2026-12-11 (the human): the freeze is contract-gated as D3 says.
4. Settled 2026-12-15 (the human, task `152e8132`): ship static `musl` Linux binaries (`x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`) in Wave 11, with two explicit Wave 11 guards: (1) set `JEMALLOC_SYS_WITH_LG_PAGE=16` for `aarch64-unknown-linux-musl` and run a real binary smoke test on `ubuntu-24.04-arm` in CI; (2) keep pure-Rust TLS (`rustls`, zero `openssl-sys`/`native-tls`) across Wave 9.5+.
5. **SQLite floor for TypeScript** (owner: human, any time). Node 22.19 ships SQLite 3.50.4, inside the WAL-reset bug range fixed in 3.51.3. Rust bundles a fixed SQLite. Raising the TypeScript floor is outside this spec; a Triage row if wanted.

## References

ADR 0001, 0002, 0006. Spec 016 D1 (kit and gaps), spec 021 D15 and `tasks/021-34/design.md`, spec 025 `research/idle-ram-baseline.md`. Research files above.
