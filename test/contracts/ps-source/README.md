# Golden `ps` source cases (spec 032 Wave 3, row 032-18)

`ps-source.jsonl` holds what TypeScript's `PsSource` implementations give over fixed `/proc` trees and recorded command outputs. `rust/crates/squeal-ps` must reproduce every `output` (`tests/golden.rs`). `ps-source.test.ts` regenerates the file in memory and fails on any difference. After a deliberate change, rewrite it and add a `rust-parity` row:

```sh
pnpm exec tsx test/contracts/ps-source/generate.ts --write
```

Line 1 is the header: `TICKS_PER_SECOND`, `CHILD_VARIABLE` and the `ps` command line. Every other line is `{"kind","name","input","output"}`. A number JSON has no text for is written `{"$number":"NaN"}` (also `"-0"`, `"Infinity"`, `"-Infinity"`), in inputs and outputs alike.

## Kinds and where they come from

| Kind | TypeScript | Rust |
|---|---|---|
| `proc` | `createProcSource({ root, availableParallelism, run })` (`src/core/ps/proc.ts`) over a tree built with `test/ps/fixture.ts` (`writeTree`, `writeProcess`, `writeHost`, `statLine`) or raw files (`proc-texts.ts`) | `squeal_ps::ProcSource::new(root).with_cpus(..).with_runner(..)` |
| `darwin` | `createDarwinSource({ run, os, now })` (`src/core/ps/darwin.ts`) over `test/ps/fixtures/darwin/` and `darwin-texts.ts` | `squeal_ps::DarwinSource::new(run, os, now, zone)` |

## Input and output

- `steps`: what both sides do, in order (`steps.ts`). `call` asks one method (`properties`, `clockTicks`, `bootTime`, `processTable` with `pids` and `since`, the index of an earlier table in `results`; `cmdline`, `markOf`, `memory`, `fds` with `pid`; `locks`, `fileKey` with a path relative to the root, `unixListeners`, `pidNamespace`, `host`). `set` changes what a command prints from then on (`ss`; `ps`, `vm_stat`, `sysctl`); `cpus` changes `os.cpus()`; `remove` and `add` change the tree.
- `proc` input: `tree`, the entries the generator built (`tree.ts`: directories, files as `text` or `hex`, links, `mode` where the owner may not read: `0`); `ss`, the first `ss -xle` output; `cpus`. Rust writes the entries, then the modes, deepest first.
- `darwin` input: `outputs` (the first `ps`, `vm_stat`, `sysctl` outputs), `os` (the `node:os` values), `now`, and `zone`: the zone's name and its offsets from UTC over a window of years, read from Node with `TZ` set (`zone.ts`), since `ps` prints each start in local time. The Rust test refuses an instant outside the window.
- `output`: `results`, one per `call`, as TypeScript returns it (`processTable` as its rows in `Map` order; a failed macOS `ps` as `{"error": message}`); `commands`, every command line the source ran.
- A row's uid in a `proc` case is always the generator's own; it is written `"self"`.

## Cases

- `proc`: `fixture-tree` (every read over `writeTree`), `table-pids-and-since`, `vanished-process`, `stat-lines`, `cmdline-bytes`, `environ-marks` (an unreadable `environ` included), `fds` (a mode-000 `fd` directory included), `status-memory`, `locks-lines`, `ss-outputs` (inodes past 2^31, 2^53 and 2^64, the `/proc/net/unix` fallback), `host-files` (a missing `pressure/` included), `no-proc`.
- `darwin`: `ps-utc` and `ps-warsaw` (`ps-1.txt`, then `ps-2.txt`), `malformed-lines`, `ps-fails-and-empty`, `pids-and-since`, `host-outputs`, four `os-*`, `uptime-not-a-number`, and the `lstart` cases: `lstart-utc` (calendar edges), `lstart-warsaw-dst` and `lstart-st-johns-dst` (skipped and repeated hours), `lstart-kolkata`.

`rust/crates/squeal-ps/NOTES.md` maps each branch of `proc.ts` and `darwin.ts` to these cases.

## What is not here, and why

- An existing file's `fileKey`: it holds this run's device and inode. `rust/crates/squeal-ps/tests/live.rs` checks it against the kernel's own `/proc/locks` line for a lock it holds.
- The real host: `tests/live.rs` reads this process through `/proc` on Linux and through one real `ps` on macOS (CI's `macos-26` job), with no TypeScript.
- Root: root reads a mode-000 file, so the unreadable cases differ, and the drift test is skipped as root.
- Another user's macOS home in `ps-1.txt` is moved under `/Users/user` by the generator: the private-material check refuses any other home name in new lines, and the source reads no path.

## Left to row 032-20

The stages over this source (`measure.ts`, `processes.ts`, `host.ts`, `locks.ts`, `model.ts`) and `ps --json`.
