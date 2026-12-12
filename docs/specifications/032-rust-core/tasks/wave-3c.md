# Wave 3c briefs (spec 032: text `status` and `ps --json` at parity)

Waves 3 and 3b landed the pieces:
- the text helpers, renderers and daemon texts (`squeal-text`);
- one local zone and `toISOString` (`squeal-zone`);
- the `ps` source and model (`squeal-ps`);
- one `Number(text)` (`squeal_keys::js_number`).

Wave 3c wires them into the binary: pathless text `squeal status` in row 032-22, and `squeal ps --json` in row 032-23. The two rows run in parallel on disjoint files. This is the last wave of spec D12's Wave 3. Wave 4 (the runner-host wire) is briefed by the next coordinator session (the human, 2026-12-12, relayed by task `152e8132`).

Rust: `~/.cargo/bin/cargo` (not on `PATH`), toolchain 1.100.1, run from `rust/` with `nice` and `-j 2`; `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` must be clean. Each runtime dependency gets a one-line justification in the crate's `Cargo.toml` and the final message; prefer none. Every row may change `rust/Cargo.lock`; the coordinator merges it.

## Shared rules

The rules of `tasks/wave-3.md` and `tasks/wave-3b.md` hold:
- golden contracts and determinism;
- `src/` exports only;
- JavaScript types end to end;
- strict decoders in `src/` and `tests/`, failing with the field path;
- one rounding for numeric conversions;
- local time only through `squeal-zone` (the accepted exception in its NOTES, "Limits", stays as it is);
- NOTES that map every branch;
- no read of the real host in a golden.

Both rows change the binary, so both run the CLI parity suite:

```sh
SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/cli/
```

Run it once more with `SQUEAL_BIN=test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript`, to show every new case passes against TypeScript itself. A case Rust cannot pass yet goes into `test/contracts/binary-gaps.ts` with its spec reason. That should be the exception, and the final message lists each one.

The `ci` cases from 0.1.805 stay KNOWN gaps (board rows 032-24 to 032-26); neither row touches them.

## Row 032-22: text `status` at parity

- **Outcome:** `squeal status`, `squeal status --full` and `squeal status --notes` (pathless, no `--wait`, no `--check`) print TypeScript's bytes and exit code from the Rust binary.
- **Read:**
  - `src/cli/main.ts` `status()` and what it calls on the pathless text path: `readStatus` with `importsDetail(full, false)`; `statusLead` (`src/cli/status-stale.ts`); `statusCommand` (`src/cli/status-command.ts`); the harness lines (`src/cli/{codex,pi,opencode,antigravity}/status.ts`); `timedStatus` (`status-timing.ts`); `formatStatus` (`src/core/status/format-status.ts`);
  - `rust/crates/squeal-status` (the `--json` assembly) and `squeal-text`'s NOTES, "Left to Wave 3c";
  - `test/contracts/cli/status-cases.ts` and `status-recipes.ts`.
- **Shape:** slice.
- **Where:**
  - the text assembly in `squeal-status` (a new module beside `json.rs`);
  - the wiring in `squeal-cli`;
  - the no-daemon notice where `squeal-status` and `squeal code` can both call it, because the gap `cli/code-dead-daemon-hashes` is the same notice on `code` (close it).
- **What to wire:**
  - The snapshot decodes once into `squeal-text`'s views (`WorkSnapshot` and the detail views), with `squeal_zone::Local`, the clock (`SQUEAL_TEST_NOW_MS` as `--json` reads it), the command text, `--full`/`--notes`, `base` from `baseOf(root, cwd)`, `locked`, the collation (`squeal_code::Collation`) and the runtime's own version (`ignored_config_lines`).
  - `--full` reads imports as `importsDetail("all")`: extend the Rust snapshot read, and keep `--json`'s bytes unchanged.
  - `timedStatus`: a slow text call appends to `logs/cli-<id>.log`. Port it, and say what the probe writes.
  - The no-daemon notice: `statusLead` runs `git status --porcelain=v1 -z --untracked-files=all --ignore-submodules=all` with `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR` and `GIT_OBJECT_DIRECTORY` removed, `GIT_OPTIONAL_LOCKS=0`, and a 1 s timeout; it then hashes files and reads `HEAD`. Port it with the same environment and bound. Any path list it gives to git goes on stdin, never argv (row 032-24's lesson).
  - The harness lines and `statusCommand`: they read `CODEX_SESSION_ID`, `PI_SESSION_ID`, `OPENCODE_SESSION_ID`, `ANTIGRAVITY_CONVERSATION_ID` and `OPENCODE`, re-read the store's consumers, and Pi reads a manifest and `process.execPath`. Where the printed command names the bundle path, the Rust binary's path differs by design until cutover. List those cases as KNOWN gaps with the reason "the command path is decided at cutover (spec D12 Wave 11)", and make every other harness line match.
- **Also:**
  - Move `squeal-sections`' own `iso.rs` onto `squeal_zone::iso`.
  - Move `squeal-states`' lease-wait parser onto `squeal_text`'s `lease_wait_of`.
  - Both goldens must pass unchanged.
- **Proof:**
  - Parity cases in a new `test/contracts/cli/status-text-cases.ts`, reusing the `status --json` recipes with argv `["status"]`, `["status","--full"]` and `["status","--notes"]`.
  - Add a no-daemon case with a dirty git worktree, a harness-shell case per harness, and a case with `TZ=Europe/Warsaw` where a held slot or standing group crosses the 2026 autumn change.
  - Add one `status --json` case with that daylight-saving grouping (Wave 3 review's request).
  - A live-store smoke run on this repository goes in the row's NOTES: byte-identical text with clock fields masked, plus time and peak memory for both.
- **Owns:**
  - `rust/crates/squeal-status/**`, `rust/crates/squeal-cli/**` (the `status` and `code` dispatch, not `ps`);
  - `rust/crates/squeal-sections/src/iso.rs` and its callers, `rust/crates/squeal-states/src/` (the lease-wait move only);
  - `test/contracts/cli/status-text-cases.ts` (new), `status-recipes.ts`, `status-cases.ts` (the daylight-saving case), and the `cli/code-dead-daemon-hashes` and new entries in `test/contracts/binary-gaps.ts`;
  - `rust/Cargo.lock`.

  Exports added to the TypeScript files named above, if needed.

## Row 032-23: `ps --json` at parity

- **Outcome:** `squeal ps --json`, `squeal ps --repo --json` and `squeal ps --locks [--repo] --json` print what TypeScript prints for the same host, from the Rust binary.
- **Read:**
  - `src/cli/ps.ts` (`psCommand`, the argument parser, `--locks`);
  - `src/core/ps/snapshot.ts`, `snapshot-shape.ts`, `snapshot-unknown.ts`, `shape.ts`, `flags.ts`, `flags-files.ts`, `flags-processes.ts`, `containers.ts`, and `lockHolders` and `refusedLockHolders`;
  - `rust/crates/squeal-ps` with its NOTES and `BRANCHES.md` ("Reads left for Wave 3c").

  `render.ts`, `render-units.ts` and `held-lines.ts` are the text form, out of scope: read them only if the JSON shares a helper.
- **Shape:** slice.
- **The comparison:** a live `ps` reads the moving host (CPU samples, processes coming and going), so a CLI byte comparison of two runs cannot be exact. The proof is a function-level golden. The other two parts below back it up.
  - **Golden:** `test/contracts/ps-snapshot/`. The generator calls TypeScript's `psCommand` (or the function under it that returns the JSON text) with every input injected, over fixture `/proc` trees, fixture stores and recorded command outputs (`ss`, `docker`, `ps` on macOS). It records the exact stdout bytes. The Rust test calls the same entry with the same injections.
  - **Binary test:** a cargo test runs the built binary's `ps --json` on the real host, checks that it parses as JSON of the right shape, and checks that it finds its own test process.
  - **Smoke run:** a manual one on this host, recorded in NOTES. Run TypeScript and Rust `ps --json` back to back, mask the volatile fields (CPU, memory, ages, the sampling instant) and diff the rest.
  - This needs no TypeScript change beyond exports and no version raise. If you find the golden cannot reach a branch without a test-only switch in `src/`, stop and ask: that would be a bundle change.
- **Production pieces to wire** (`BRANCHES.md`):
  - the real `/proc` and macOS source, and `kill(pid, 0)`;
  - the `docker` runner with its time bound;
  - `readProcStat` and the pid namespace, which live in `squeal-presence` (`squeal-ps` cannot depend on it; put the wiring in `squeal-cli`, or move what is needed, and say which);
  - ICU collation (`squeal_code::Collation`);
  - `HOME`, the XDG variables and `os.homedir()`;
  - `lstatOrNull`.
- **Owns:**
  - `rust/crates/squeal-ps/**`;
  - the `ps` dispatch in `rust/crates/squeal-cli/` (a new module and its one `match` arm; 032-22 owns the rest of `squeal-cli`, and the coordinator merges `main.rs`/`lib.rs` lines);
  - `rust/crates/squeal-presence/**` only if you move the probes, and then their goldens pass unchanged;
  - `test/contracts/ps-snapshot/**` (new);
  - `rust/Cargo.lock`.

  Exports added to `src/core/ps/*.ts` and `src/cli/ps.ts`, if needed.

## Both rows

- If you need a file outside your list, stop and ask through a supervised question.
- Final message:
  - what was ported, and the case counts;
  - every decision the brief did not settle;
  - each KNOWN gap added or removed, with its reason;
  - the smoke run's numbers;
  - the dependency list;
  - `cargo test`, drift-test and CLI parity results, against both binaries;
  - what you proved fails without your change.
- Affected TypeScript checks through `squeal status --wait 60000 <changed-path>...`; no full suite. Bound every direct vitest run with `timeout 600`.
