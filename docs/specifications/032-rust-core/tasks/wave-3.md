# Wave 3 briefs (spec 032: text `status` and `ps --json`, first rows)

Spec D12's Wave 3 is the text form of pathless `squeal status` and `squeal ps --json` behind a `/proc` root. A read-only sizing on 2026-12-12 put each one at about 5,000 lines of TypeScript, too large for one row:

- **Text `status`** reads the same snapshot as `--json` (`src/cli/main.ts` `status()`, `readStatus`). On top of it come `formatStatus` (`src/core/status/format-status.ts`) and about 4,650 lines of renderers, plus the no-daemon notice `statusLead` (`src/cli/status-stale.ts`, which runs `git status`), the harness lines (`src/cli/{codex,pi,opencode,antigravity}/status.ts`) and `statusCommand`. The renderers read the clock and the local time zone (`getHours`) and no terminal state.
- **`ps --json`** is `src/cli/ps.ts` over `src/core/ps/` (25 files, about 5,450 lines). It reads one `PsSource` (`source.ts`): `/proc` on Linux (`proc.ts`, root injectable, `ss -xle` injectable) and `ps`, `vm_stat` and `sysctl` on macOS (`darwin.ts`).

So the wave runs as Slice 1b did, in sub-waves:

| Sub-wave | Rows | Content |
|---|---|---|
| 3 | 032-17, 032-18, in parallel | the shared text helpers and local time; the `ps` host source |
| 3b | 032-19 (may split), 032-20 | the status section renderers on 032-17's helpers; the `ps` snapshot and `ps --json` at parity |
| 3c | 032-21 | text `status` assembly: `formatStatus`, the no-daemon notice (also closes the gap `cli/code-dead-daemon-hashes`), the harness lines, the CLI, parity cases |

Rows 3b and 3c are briefed after Wave 3's review.

Rust: `~/.cargo/bin/cargo` (not on `PATH`), toolchain 1.100.1, run from `rust/` with `nice` and `-j 2`; `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` must be clean. Each runtime dependency gets a one-line justification in the crate's `Cargo.toml` and the final message; prefer none. Every row may change `rust/Cargo.lock`; the coordinator merges it (the workspace takes `crates/*`).

## Shared rules

The Wave 2b and 2c rules hold (`tasks/wave-2b.md` and `tasks/wave-2c.md`, "Shared rules"):

- one golden contract per row (a `generate.ts` run with `pnpm exec tsx`, a `.jsonl` golden, a drift test, a README), read from Rust through `CARGO_MANIFEST_DIR`;
- outputs that do not depend on the host, the clock or the run;
- `src/` changes are exports only;
- values keep their JavaScript type end to end (text is `JsString`, numbers are `f64` where TypeScript accepts any number);
- a golden decoder fails on a value of the wrong type.

Two lessons from Wave 2d's review:

- **Bytes, not meaning.** A text TypeScript prints is matched byte for byte, including the wording of Node's errors, number formatting (`String(n)`, `toFixed`, `toLocaleString("en-US")`) and lone surrogates. Where a JavaScript formatting rule is ported (number to string, rounding), the golden covers its edges: negative zero, halves, large and tiny numbers, `NaN` and infinities where the type allows them.
- **Each row's NOTES map every branch** of the TypeScript it ports to a golden case or say why none can reach it.

## Row 032-17: the status text helpers and local time

- **Outcome:** a new crate `squeal-text` holds the text helpers every status renderer uses, equal to TypeScript's on the golden, with local time that agrees with Node's.
- **Read:**
  - `src/core/text.ts` (`plural`, `timeText`, `utcTimeText`, `excludedFilesText`, `excludedProjectsText`, ...);
  - `src/core/state/check-name.ts` (`formatCheck`);
  - `src/core/state/slow-text.ts` (`clockText`, `slowAffectedText`, `slowTierText`);
  - `src/core/state/group-text.ts` (`groupTierLines`);
  - `src/core/retry/text.ts` (`recordedText`, `RECORDED_UNKNOWN_TEXT`, the "N min ago" ages).
  - Also `rust/crates/squeal-states/src/standing_groups.rs` `time_text` (UTC only today) and `src/core/status/format-status.ts`, to see how the renderers are called.
- **Shape:** slice.
- **Scope:** every export of the five files above that `formatStatus` or a `src/core/status/*` renderer calls. List them in the NOTES with their callers. Where `retry/text.ts` calls a non-text function (`retry/gate.ts`, `load.ts`, `records.ts`, `state/flaky.ts`), port it here only if it is pure and small; otherwise take its result as an input and say so.
- **Inputs:** the renderers take the snapshot's values as `squeal_json` values or small typed views decoded from them. Choose one and say why: row 032-19's renderers will follow it. Decoding follows the shared rules.
- **Local time:** TypeScript formats hours with `Date#getHours`, so the output depends on `TZ` and `/etc/localtime`. Rust must agree:
  - the renderers take an injected zone (a trait or a function from an instant to its offset);
  - the production zone uses the C library's `localtime_r`, which reads the same `TZ` and `/etc/localtime`;
  - the golden records each case's offset with its output, so `cargo test` needs no process-wide `TZ`;
  - one test starts child processes with `TZ` set to `UTC`, `Europe/Warsaw` (across a daylight-saving change), `Asia/Kolkata`, `America/St_Johns`, an unknown name and empty, and compares Rust's offset with Node's for the same instants.
  - Move `standing_groups.rs`'s `time_text` onto the new helper, or say why it stays UTC.
- **Golden:** `test/contracts/status-text/`, from the real TypeScript functions, covering:
  - every export in scope;
  - plurals at 0, 1 and 2;
  - check names of each kind;
  - slow and group tiers with and without pauses;
  - ages at the minute and hour edges and in the future;
  - texts with lone surrogates and non-ASCII paths.
- **Owns:** `rust/crates/squeal-text/**` (new), `rust/crates/squeal-states/src/standing_groups.rs` (the `time_text` move only), `test/contracts/status-text/**` (new), `rust/Cargo.lock`. Exports added to the five TypeScript files above, if needed.

## Row 032-18: the `ps` host source

- **Outcome:** a new crate `squeal-ps` with the `PsSource` interface and its Linux and macOS implementations, equal to TypeScript's reads on the same `/proc` trees and command outputs.
- **Read:**
  - `src/core/ps/source.ts` (the interface; "no read throws"), `proc.ts` (`createProcSource({ root, run })`, the `ss -xle` parser and its signed inode), `darwin.ts`;
  - `test/ps/fixture.ts` (the `/proc` fixture tree: `writeProcess`, `statLine`, `CLOCK_TICKS`, `BOOT_SECONDS`) and the `test/ps/` tests of `proc.ts` and `darwin.ts`;
  - `rust/crates/squeal-presence/src/probes.rs` (`proc_stat`, `/proc` fixed at line 91) and `host/process.rs` (`read_proc_stat`, `pid_namespace`).
- **Shape:** slice.
- **Scope:** `source.ts`, `proc.ts` and `darwin.ts` only. `measure.ts`, `processes.ts`, `host.ts`, `locks.ts` and `model.ts` are row 032-20's; it reads this crate.
- **The root:** the Linux source takes its `/proc` root and its command runner as arguments, as TypeScript's does. Nothing reads `/proc` by a fixed path outside it. Presence's `/proc` stat reader and this one become one reader. Either presence calls `squeal-ps` with the root `/`, or the reader moves to a crate both use; presence's golden and the host-probes test pass unchanged.
- **macOS:** port `darwin.ts`'s parsing over recorded `ps`, `vm_stat` and `sysctl` outputs. Those run in the golden on every OS; a live check runs only where `cfg(target_os = "macos")` and needs no TypeScript.
- **Golden:** `test/contracts/ps-source/`. The generator builds `/proc` trees with `test/ps/fixture.ts` and records every `PsSource` method's result over them, from `createProcSource({ root, run })`, with a recorded `ss -xle` output given through `run`. Cases:
  - live, zombie and vanished processes;
  - an unreadable `environ` or `fd` of another user;
  - `cmdline` with NUL separators, an empty one, and non-UTF-8 bytes;
  - `comm` with spaces and parentheses;
  - `/proc/locks` lines of each kind;
  - `ss` inodes past 2^31 and the `/proc/net/unix` fallback;
  - a missing `pressure/` directory;
  - the macOS outputs, through the same records.
  
  The Rust test builds the same trees from the golden's description (or the generator commits them under the contract directory; say which), so `cargo test` needs no Node.
- **Owns:** `rust/crates/squeal-ps/**` (new), `rust/crates/squeal-presence/src/probes.rs` and `src/host/process.rs` (the reader move only), `test/contracts/ps-source/**` (new), `test/contracts/presence/**` only if a regenerated golden must change (say why; it should not), `rust/Cargo.lock`. Exports added to `src/core/ps/proc.ts` or `darwin.ts`, if needed.

## Both rows

- Final message: what was ported, the golden case count, every decision the brief did not settle, the dependency list, and `cargo test` and drift-test results. The worker does not run the parity suite of `test/contracts/cli/`: neither row changes the binary's commands.
- Affected TypeScript checks through `squeal status --wait 60000 <changed-path>...`; no full suite.
