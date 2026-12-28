# squeal-ps: notes (row 032-18, 2026-12-12)

The `ps` host source: `src/core/ps/source.ts` (`PsSource`), `proc.ts` (`createProcSource`) and `darwin.ts` (`createDarwinSource`), at parity on `test/contracts/ps-source/ps-source.jsonl` (27 cases; its `README.md` lists them). `tests/golden.rs` rebuilds every case and compares the JSON text; `tests/live.rs` reads the machine itself.

## Where things are

- `lib.rs`: the `PsSource` trait, `ticks_to_ms`, `host_source()` (Linux `/proc` at `/`, macOS `ps`). `types.rs`: the values. `table.rs`: `ProcessTable`, TypeScript's `Map` (insertion order, a pid set again keeps its place, keys compared as `SameValueZero`).
- `squeal-presence/src/host/root.rs`: `ProcRoot`, the one `/proc` reader, under a root. `squeal-presence` reads `/proc/<pid>/stat` (`lifeOf`, `readProcStat`) and `/proc/self/ns/pid` (`pidNamespace`) through `ProcRoot::host()`; its golden and host tests pass unchanged.
- `proc.rs`: `ProcSource` (`new(root)`, `with_cpus`, `with_runner`), `file_key` and glibc's `major`/`minor` split. `proc_parse.rs`: the stat line, `kilobytes`, `pressure`, `cpuTime`, `btime`, `/proc/locks` and `ss -xle` lines.
- `darwin.rs`: `DarwinSource` (`new(run, os, now, zone)`, `host()` on macOS). `darwin_parse.rs`: `ROW`, `ticksOf`, `usedMemory`, `swapUsage`, `cpuTime`. `darwin_os.rs`: `DarwinOs` and `MacOs`, libuv's reads (`getloadavg`, `hw.memsize`, `host_processor_info`, `kern.boottime`).
- `date.rs`: re-exports `squeal-zone`'s `Zone`, `Local` (as `LocalZone`) and `local_time_ms`, `new Date(y, m, d, h, mi, s)` with `getDate()`/`getMonth()`. `squeal-zone` is the one home of the local zone, shared with `squeal-text`; it resolves `TZ` as ICU does for Node (review wave-3 B3, N1; its NOTES).
- `run.rs`: `CommandRunner` and `run_command` (`runCommand`). `js.rs`: `Number(string)` (re-exported from `squeal_keys::js_number`, the workspace's one converter since row 032-20), `Math.round`, `Math.max(0, x)`, `String(n)`, `path.basename`, and the pattern spelling.

## Rules kept on purpose

- **Every number is `f64`**, pids included: a pid from a directory name or a `ps` line is `Number(text)`, and paths are written with `String(pid)` (`squeal_json::number`), so `0042` reads `42/stat`, a 30-digit name reads `1e+30/stat`, and `NaN` reads `NaN/stat`.
- **Text is decoded as Node decodes `utf8`**: invalid bytes become U+FFFD by maximal subparts (`from_utf8_lossy` follows the same rule). A stat line's fields are cut by UTF-16 index, as `slice` cuts them, so `comm` and `state` are `JsString`: an astral character after the `)` leaves a lone low surrogate at the start of the state (case `stat-lines`, pid 5003).
- **Regular expressions** are TypeScript's, spelled for `fancy-regex` (`js.rs`): ASCII `\d` and `\w`, JavaScript's `\s`, `.` without line terminators, `m`-mode `^`/`$` beside `\n`, `\r`, U+2028 and U+2029, `\b` as a one-sided lookaround, `/i` as ASCII classes. `fancy-regex` is leftmost-first, so captures are irregexp's. Every quantified class ends at ASCII or whitespace, so matching characters instead of UTF-16 units changes no match.
- `end === "EOF"` is exact: `eof`, which `/i` matches, gives `Number("eof")`, `NaN` (case `locks-lines`).
- **`new Date(...)` in a zone** (`date.rs`): two-digit years are 19xx, fields overflow as `MakeDay`/`MakeTime` do, and `UTC(t)` takes, in a repeated hour, the earlier instant and, in a skipped hour, the offset before the change. V8 calls ICU with `UCAL_TZ_LOCAL_FORMER` for both. The golden pins this in Europe/Warsaw (March 29 and October 25, 2026), America/St_Johns (half-hour zone, gap at 02:00, overlap at 01:00), Asia/Kolkata and UTC. `the_local_zone_agrees_with_node` reruns every macOS case in a child process with `TZ` set to that zone, through `squeal-zone`'s `Local`. Node takes zones from ICU's bundled data and `squeal-zone` from the host's TZif files: they agree for these zones; a host whose tz data differs from Node's would differ.
- The macOS process table fails as TypeScript throws (`TableError`, same message); a failed read keeps the last table for `cmdline` and `memory`, as `#last` is assigned only after `#read()` returns.

## Every branch of the TypeScript, and its case

`proc.ts` (case names from the golden):

- `bootTime`: `btime` read (`fixture-tree`), missing (`no-proc`), not digits, CRLF, trailing space, 23 digits (`host-files`).
- `processTable`: every process (`fixture-tree`); `pids` with missing ones, `[]`, repeated pids; `since` with `pids`, with `[]` and alone; a process born after `since` (`table-pids-and-since`); a process that left (`vanished-process`); no `/proc` (`no-proc`); names that are not pids (`12a`, `sys`), leading zeros (`0042`, `043` and `43` as one key), a name past 2^53, and `NaN`, `-0` and `1.5` asked for (`stat-lines`).
- `#row`: no `(` (5007), `)` before `(` (5008), fields that are not integers (5000, 5001, 5004, 5013, 5014), `Number("")` is 0 (5006), hex and exponent fields (5005), a 22-field line (5009), an astral character after `)` (5003), non-UTF-8 bytes in `comm` (5010), `-0` (5011), integers past 2^53 (5012), `comm` with spaces and parentheses (5002, fixture pid 777), a missing stat (4242), `cutime + cstime` (pid 6000); radix literals past `u128` rounded once (review wave-3 B1): the review's tie with a low bit set (5017, and with leading zeros 5029, `0X` 5030), `u128::MAX` and 2^128 (5018, 5019), a tie to even and to odd (5020, 5021), a tie decided by a far sticky bit (5022), a carry into the next exponent (5023), `f64::MAX` (5024), rounding past it and 2^1024 (5025, 5026: `Infinity` is no integer, so no row), octal and binary (5027, 5028). `#uid` failing after the stat was read needs a race; no case.
- `cmdline`: NUL-separated, an empty file, no trailing NUL, an empty argument, only `\0`, invalid UTF-8, non-ASCII, no `cmdline` file, a missing process (`cmdline-bytes`, `fixture-tree`).
- `markOf`: the variable first, in the middle, after a lookalike, with invalid UTF-8, without a final NUL, empty, twice, only `_COPY`, preceded by a non-NUL byte, an empty file, the name inside its own value, an unreadable `environ` (mode 000), none (`environ-marks`); a kernel thread (`fixture-tree`).
- `memory`: `status` with all three, without `RssShmem`, without `VmSwap`, CRLF, `\s+` across a newline, a name twice, 400 digits, `kb`, U+2028 and U+2029 as line ends, a leading space, trailing text (`status-memory`); a kernel thread.
- `fds`: numeric order, `007` (reads `fd/7`: missing, left out), `foo`, a file that is no link, a non-UTF-8 target, an empty directory, a mode-000 directory, no directory (`fds`); the fixture daemons.
- `locks`: every line of `LOCKS` and 16 more: `LEASE`, lowercase `write` and `eof`, leading zeros and uppercase hex, two arrows, no space after the colon, `-0` and 20-digit pids, no range, no space after the inode, tabs, `EOFX`, `200x`, a trailing `\r`, `->` without a space, an end past 2^64, garbage, an empty line; no `/proc/locks` (`locks-lines`).
- `fileKey`: a missing path (`fixture-tree`, `no-proc`). An existing file's key holds this run's device and inode, so it is not in the golden: `tests/live.rs` holds an `flock` and finds its own lock in `/proc/locks` under the key, and `device_key_splits_as_glibc` checks the split.
- `unixListeners`: `SS_XLE` (a negative socket inode, a name with a space), the `/proc/net/unix` fallback and a relative name (`null`), abstract and unbound only (`[]`), no `ss`, an empty output, CRLF, inodes past 2^53 and 2^64, non-`LISTEN` lines, `ino:` after text, `xino:`, `ino:80x`, a name in two words, a non-digit queue (`ss-outputs`). The default runner: `run.rs`'s unit test; the live `ss`: `tests/live.rs`.
- `pidNamespace`: the link (`fixture-tree`), none (`no-proc`).
- `host`: the fixture host; no `pressure/`; then a short, a hex and exponent, a leading-space, an infinite load; `1.2.3` and `.` pressures, `some` twice, `full` without `some`; `meminfo` without `SwapFree`, with `SwapFree` above `SwapTotal`; a short `cpu` line, `cpu` across a newline, hex and CRLF, `cpu0` then a `cpu` line with text, 11 numbers, overflow to `Infinity` (`host-files`); an empty root (`no-proc`).

`darwin.ts`:

- The boot time: whole seconds (`ps-utc`), `uptime()` `NaN` (`uptime-not-a-number`, starts counted from 0).
- `processTable`: `[]` without `since` runs nothing; `[]` with `since`, `pids` with `since`, `since` alone (`pids-and-since`); `ps` failing, then empty, then failing after a good read (`ps-fails-and-empty`).
- `#line`: every malformed line of `ps-malformed.txt` (`malformed-lines`); in `lstart-utc`: February 30, hour 25, hour 24, minute 99, February 29 in 2028 and 2027, years 0026 and 0000, day 99, a lowercase month, an uppercase weekday, a one-digit day, before the epoch, `-0` nice, a repeated pid, `\r` in the command, no command, `/`, `a// b  c`, a pid past 2^53, tabs, non-ASCII, and the `time=` forms `1-02:03:04`, `2:03.5`, `75:30.07`, `0:00.994`, `1:00.005`, `1:2:03`, `1:2:3`, `-`.
- `host`: `vm_stat` missing, without its header, without a count, CRLF, used above total (clamped to 0), two page sizes, a trailing space, a count twice; `sysctl` missing, unavailable, zero, `G` and `K`, `1.2.3M`, `subtotal`, `T`, reversed (`host-outputs`); no CPUs, `irq` and `nice`, overflow; short, `NaN`, four-value and infinite loads, a zero `totalmem` (`os-*`).
- What it does not read (`markOf`, `fds`, `locks`, `fileKey`, `unixListeners`, `pidNamespace`): `null` with no command run (`ps-utc`, its `commands`).

## Decisions the brief did not settle

- The trees are not committed as files: the generator builds each with `test/ps/fixture.ts` (or raw files), records the tree it built as entries in the case's input (bytes as text or hex, mode 000 kept), and the Rust test rebuilds them.
- The golden decoder fails on a wrong type (review wave-3 B2): a recorded command output (`input.ss`, `input.outputs.<command>`, a `set` step's `output`) is read by `tests/common`'s `nullable_text`, where only `null` is `None` and only text is `Some`; a missing field or any other type fails with its path. A tree entry needs exactly one of `text` (or `target`) and `hex`. `a_wrong_recorded_output_fails_every_replay` replays real cases with `true`, `42`, `[]`, `{}` and the field missing.
- A row's uid is the generator's own in every `/proc` case; the golden writes it `"self"`, so CI's uid gives the same file.
- `DarwinSource::new` takes the clock's value, not a clock: TypeScript reads `now()` once, in the constructor.
- `run_command`: a command that writes past 16 MiB fails, as `maxBuffer` does, but only when it exits or times out (Node kills it at once). Commands that start children of their own are not waited for past their exit; `ss`, `ps`, `vm_stat` and `sysctl` start none.
- `available_parallelism` is Rust's, as `squeal-presence`'s `host::load` (its notes say where it differs from libuv: a cgroup `cpu.weight` other than 100).
- `ProcRoot` joins the root without normalizing `..` as Node's `path.join` does; the root is `/` or a test's absolute temp directory.
- `Number(text)` of a `0x`, `0o` or `0b` literal rounds the exact integer once (`round_bits`: 53 bits, a guard bit, a sticky bit, ties to even), not digit by digit (review wave-3 B1).
- `string_to_number` has one home since row 032-20: `squeal_keys::js_number` (review wave-3 N1). `squeal-ps`, `squeal-presence` and `squeal-sections` re-export it.
- `squeal-presence/src/host/load.rs` reads `/proc/loadavg` (libuv's `uv_loadavg` for `hostLoad`) through `ProcRoot::host()` since row 032-20.

## For row 032-20

- `processTable` gives rows in `Map` order; `ProcessTable::get`, `contains`, `iter`. Pids are `f64`; compare them with `==` (they are never `NaN` from a real host).
- `LockEntry::range` is `None` where TypeScript's entry has no `start` and `end`; `end: None` is `EOF`.
- `host_source()` picks the platform; tests build `ProcSource::new(root).with_runner(..)` and `DarwinSource::new(..)`.
- The macOS source has not run on a Mac here: it is compile-checked for `aarch64-apple-darwin` (`cargo clippy --target`), and CI's `macos-26` job runs `tests/live.rs`'s `this_process_through_ps` and the golden there.

## The model (row 032-20, 2026-12-12)

The stages between the source and the snapshot (`src/core/ps/` `measure`, `processes`, `host`, `reads`, `discover`, `store-processes`, `work`, `held-commands`, `locks`, `containers`, `checkouts`; `model.ts` is types only), in `src/model/`, at parity on `test/contracts/ps-model/ps-model.jsonl` (its `README.md` lists the cases). `tests/model.rs` rebuilds each host case (tree, stores from `schema.sql`, mtimes, both `/proc/locks` readings, `ss`) and compares every stage's value by path.

### Where things are

- `types.rs` (`PsPlaces`, `PsUnknown`, tiers, owners, attribution), `pids.rs` (`PidMap`, `PidSet`: `Map`/`Set` order and `SameValueZero` keys), `path.rs` (Node's `path.join`, `dirname`, `isAbsolute`).
- `measure.rs` (`take_sample` with an injected monotonic clock, `below`, `measure`, `sum_costs`), `host.rs` (`host_totals`, `cpu_share`, `memory_share`, `read_pool`, capacity), `processes.rs` (`parse_mark`, `attribute`, `host_of`), `store_processes.rs`, `reads.rs` (`names`, `pool_dirs`).
- `discover.rs` (`discover`, `locked_again`, `own_start_on`, sockets, lock files), `work.rs` (`read_work`, `phase_on`, `heartbeat_fresh`; stores read through `squeal_store::read_only`), `sql.rs` (a row as `node:sqlite` gives it; `JSON.parse` with V8's message), `settings.rs` (`settings_of`, `daemon_exits` with `squeal_policy::keying_deferred`).
- `locks.rs` (`read_locks`, `render_locks`, `code_store_of`) over `lock_holders.rs` (`holdersFrom`, `shortCommand`, `describeHolders` of `store/lock-holders.ts`, private).
- `held_commands.rs` (`read_held_commands`, `with_permits`, `held_pids`, `measured_pids`, `held_shape`) over `command_holds.rs` (`parseCommandHolds` of `scheduler/hold-rows.ts`, and `readMarks` of `capacity/marks.ts` for its `kind: "exec"` fields, private).
- `containers.rs` (`ps_args`, `parse_ps`, `list_managed_containers`, `ps_container`, `container_block`, `signal_zero`, `pid_alive`): `containers.ts` with `listManagedContainers` of `runner-host/container/manager.ts` and the `docker ps` arguments of `docker.ts`.
- `checkouts.rs` (`read_checkouts`, `cache_checkouts_root`, `git_checkouts_dir`, `list_checkouts`) over `checkout_identity.rs` (`commitIdentity`, `commitFolderName`, `isCheckoutLocation` of `checkout/commit-identity.ts`; Node's `realpathSync`) and `checkout_marker.rs` (`readMarker`, `markerPath`, `treePath`, `ownerOf`, `ownerState` of `checkout/marker.ts`; `leaseProcessAlive` of `daemon/lease-process.ts`).
- Split for size, as private submodules: `discover_files.rs` (sockets, lock files, `antigravity_installed`), `work_reader.rs` (one store's reads; 431 lines, most of them `read_one`, which mirrors `readOne`), `held_store.rs` (the stores `read_held_commands` reads).

### What is injected

Everything `psCommand` injects is a parameter: the source (`&dyn PsSource`, so `/proc` under any root and the `ss` runner), the places (home, user config, runtime and temp directories, uid, common dir), `now` for every stage that reads the time, the monotonic clock of `take_sample`, the runner of `docker ps`, the liveness of a pid, and the environment `readCheckouts` reads. No stage reads `std::env`, the real `/proc` or a clock of its own. Stores are opened only through `squeal_store::read_only::open_read_only` (immutable without `-wal` and `-shm`, plain read-only with both; a `-wal` with frames and no `-shm` refused), as `openReadOnly` does.

### Decisions the brief did not settle

- **Store reads belong to `squeal-store`** (the parent, request 92372e88): `squeal-store/src/read_only.rs` holds `open_read_only`, `ReadOnlyStore::changed` (inode, size, mtime and ctime in nanoseconds) and the refusal texts; `squeal-ps` adds `rusqlite` only for a row's value types.
- **`keyingDeferred` lives in `squeal-policy`** (`deferred.rs`), beside the groups it reads; `settings.rs` calls it. The golden compares it with TypeScript over 14 configs (`settings` cases); stubbed to `false`, six fail.
- **Numbers keep their JavaScript type**: every count, pid and time is `f64`; a stored value is a number when SQLite gives INTEGER or REAL, as `node:sqlite` does.
- **Text**: paths, commands and store values are `String`; a holder's command is a `JsString`, since `shortCommand` cuts it by UTF-16 index (case `store-write-locks`, pid 903: a cut inside a surrogate pair). A stored hold's token, command and remote machine id, an exec mark's worktree id and command, the held model and its output, and the daemon token are `JsString` too, since Node never encodes them to UTF-8 on this path (case `held-commands-lone-surrogates`, review wave-3b B2); enum fields such as a hold's placement compare as strict text.
- **`readdirSync` order**: libuv sorts names by `strcmp`, so `command_holds.rs` and `checkouts.rs`' `entries_of` sort bytes (review wave-3b B3); `names` (TypeScript `.sort()`) sorts UTF-16 units.
- **Golden comparison**: values compare by path, numbers as JavaScript holds them (`1` and `1.0` are one, tagged `NaN`, `-0` and `Infinity` by tag), an object's keys as a set. Key order is the JSON writer's, row 032-23's (`ps --json`).
- **The generator's own reads are not the stages' state**: a store is dumped from a copy, since opening it left its `-wal` and `-shm` beside it, which changed what `holdersFrom` and `openReadOnly` saw. The tree and each table's rows sort by text once worktree ids are placeholders, so the golden does not depend on the run's temp directory; this run's uid is `"self"` and `$UID` only in the temp dir's user directory, since fixture texts name a `/tmp/squeal-1000` of their own (CI and Squeal's runner have other uids).
- **Rust rebuilds stores before the tree**: closing a store removes its `-shm`, which the tree may hold.
- `read_locks` returns `Result<_, TableError>`: TypeScript's `readLocks` throws when the macOS table read fails.

### Containers and checkouts

- **Injected**: the `docker` runner (`run(args) -> Option<String>`: `None` when Docker is absent, fails or passes its bound) and the liveness of a container's pid (`pid_alive` over an injected `signal`, signal 0 as `process.kill(pid, 0)` sends it: `ESRCH` gone, `EPERM` alive); `CheckoutReads` holds `XDG_CACHE_HOME`, `os.homedir()` (read only when `places.home` is empty), the host `leaseProcessAlive` reads (PID namespace, `readProcStat`, signal 0) and the collation that orders the listing.
- **Collation is injected**: `readCheckouts` sorts with `localeCompare`, ICU's default locale. `squeal-ps` does not depend on `squeal-code`, so production passes `squeal_code::Collation::compare` (Wave 3c). Each checkouts case records its folders' `localeCompare` order (`collation`), and the test compares by it; two cases hold folders that collate equal (canonically equivalent names; names that differ by a variation selector, whose byte and UTF-16 orders differ), so only `readdirSync`'s byte order with the stable sort gives TypeScript's order (review wave-3b B3).
- **`realpathSync`** is Node's: the path resolved first (`..` taken lexically, as `path.resolve`), then canonicalized.
- **Texts** a folder name or marker field carries are `JsString`; `path.join` and `dirname` act on them through `JsPath`, which keeps every UTF-16 unit (a surrogate as one private-use character) and gives the `JsString` back exactly.
- `read_checkouts` is `Result<_, String>`: a cache folder that cannot be listed throws in TypeScript, `EACCES: permission denied, scandir '<dir>'`, which the snapshot reports (case `cache-root-unreadable`).
- The home's cache folder is `home/$CACHE` in the golden, `.cache` or `Library/Caches` on macOS for the generator and the test alike, so CI's macOS job replays every case but `canonically-equivalent-folders`, which a folding file system cannot hold (review wave-3b B4). The host's PID namespace is the case's `pidNamespace`; the generator serves it for `/proc/self/ns/pid` and fails on any other read of the host's `/proc` (`host-proc.ts`, review wave-3b B5).
- The ps-snapshot golden records it the same way (review wave-3c B1): `checkouts-home-cache`, with `XDG_CACHE_HOME` unset, builds its checkouts under `home/$CACHE`, and `snapshot.rs` expands it with the ps-model test's `HOME_CACHE` and `home_cache` before it fills the host, and writes it back first in `placeheld`. Simulated macOS (production's folder and `HOME_CACHE` both `Library/Caches`): the old line failed as the review's macOS run did (`stdout at byte 1778`), the new one passes. Exact-head macOS CI is still the proof.
- Not in the golden: `os.homedir()` (the real home; `xdg-unset` gives `HOME`), a directory entry whose type `readdir` does not give (skipped, as `isDirectory()` is false for it), and the production `docker` runner.

### Every branch

`BRANCHES.md` lists each branch of the TypeScript model files and of the ported helpers with a case that takes each arm, and why for the 45 arms no case takes (unreachable from `ps`, a race between a read and its check, the `STRICT` schema, a real home, macOS, Docker itself, or a store with `-wal` and `-shm`, which `squeal-store/tests/read_only.rs` covers). The cases were found by running each case group alone under V8 coverage.

Divergences no Squeal writer reaches: JSON nested deeper than `squeal_json`'s limit reads as no JSON in Rust (a mark, a hold row, a marker or a manifest), where `JSON.parse` reads it; a store value outside the fields above with a lone surrogate escape reads as no text.

### Reads left for Wave 3c

Row 032-23 ported them all (below) but two: `lockHolders` and `refusedLockHolders` (a busy store's message), which wait for `squeal-store`'s writer, over `lock_holders.rs` made public there or moved; and `render.ts`, the text form, which is not in this build.

## The snapshot and `squeal ps --json` (row 032-23, 2026-12-12)

The snapshot and `psCommand` are at parity on `test/contracts/ps-snapshot/ps-snapshot.jsonl`: 57 cases, whose `README.md` lists them with the input format. The TypeScript is `snapshot.ts`, `snapshot-shape.ts`, `snapshot-unknown.ts`, `flags.ts`, `flags-files.ts`, `flags-processes.ts` and `psCommand` (`src/cli/ps.ts`); the Rust is in `src/snapshot/` and `src/command.rs`.

- `tests/snapshot.rs` rebuilds each case's host (stores, tree, mtimes, `/proc/locks`) and runs `ps_command` with the generator's injections. It compares, byte for byte, the exit code, stdout, stderr, the waits asked for, the `docker` argument lists and the pids signalled.
- `squeal-cli/tests/ps.rs` runs the built binary on the real host.

### Where things are

- `command.rs`: `ps_command(args, io, options)`, with argument parsing, `--locks`, `placesOf` and the git common dir.
  - `PsIo`: stdout, stderr, cwd, env and the epoch clock.
  - `PsCommandOptions`: platform, source, monotonic clock, wait, temp dir, uid, `os.homedir()`, the container lister, `CheckoutReads` and the Node version.
- `snapshot/window.rs`: `take_snapshot`, plus `blind`, `ownersOf`, `followed` and `only`.
  - `readWindow` keeps TypeScript's read order: the first sample, discovery, work, attribution, held commands, the wait, the second sample, `lockedAgain`, the pool, then measuring.
  - The container lister runs on its own thread inside `thread::scope` while the window is read, as TypeScript's `Promise` runs beside the sleep.
- `snapshot/shape_of.rs`: `shapeOf` (repositories, `--repo` filtering, totals, the flag count), over `shape_daemons.rs` (a daemon with its work, consumers, test processes and runner hosts).
- `snapshot/unknown.rs`: `unknownOf`. `shape.rs`: the shape's types. `machines.rs`: `readMachinesAt`, `machineOf`.
- `snapshot/json.rs` and `json_daemon.rs`: `JSON.stringify`, with keys in the order of TypeScript's object literals.
- The flags:
  - `snapshot/flags.rs`: `flag`, the daemon flags, `rootGone`.
  - `flags_life.rs`: older, installed, hung, draining, past departure, idle and unused, dead consumers.
  - `flags_duplicates.rs`.
  - `flags_files.rs`: stale sockets and pool marks, unflagged files, `lstatOrNull` as `symlink_metadata`.
  - `flags_processes.rs`: `overdue`, `orphans`.
  - `model.rs`: `PsModel`, `FlagFindings`. `units.rs`: `sentenceDuration`, `dateOf`, `NO_BOOT`.
- `snapshot/installed.rs`: what the older flag compares with.
  - `claudeLoaded`, `codexNewest`.
  - `codexRuntimeVersion`, with `runtimeReadiness`'s current and seed runtimes (`checkRoot`, the canonical `runtime.json`, the required inventory, `meetsFloor`).
- `run.rs`: `run_command` (`execFileSync`, stderr ignored, 2 s, 16 MiB) and `exec_file` (`execFile`, 1 MiB on each stream), both through `squeal-exec`'s one collector (its NOTES have the Node semantics each policy keeps).
- `squeal-cli/src/ps.rs`: the production reads (next section).

### What production wires (`squeal-cli/src/ps.rs`)

- **The source**: `host_source()` (`/proc` at `/`, macOS `ps`). On other platforms there is none, and the command exits 3 as `sourceFor` does.
- **Signal 0**: `libc::kill(pid, 0)`. `ESRCH` means gone, `EPERM` alive, any other error unknown (`SignalRefusal`).
- **`docker ps`**: `exec_file("docker", .., 3 s)`, which is `PS_MS` and `execFile`'s default 1 MiB `maxBuffer` on stdout and on stderr: more stderr than that fails the listing (no containers), as `ERR_CHILD_PROCESS_STDIO_MAXBUFFER` does. At 3 s the command is killed and the reading stops even if a grandchild still holds the pipe. `squeal-cli/tests/ps.rs` runs a fixture `docker` on `PATH` for each bound. Each stub writes a marker, so a `docker` that never started cannot pass as "no containers". The control (a stub without the execute bit) runs with `PATH` = the stub's directory plus the directories holding the process source's own commands (macOS: `env`, `ps`, `vm_stat`, `sysctl`; Linux: none), and asserts none of those holds a `docker`. Linux and a compile of the macOS target (`clippy --target aarch64-apple-darwin`) are checked here; only macOS CI confirms the macOS run, including that its `/bin`, `/usr/bin` and `/usr/sbin` hold no `docker`. A container's owner is alive by signal 0.
- **`node --version`**: `exec_file("node", ..., 3 s)`, with no TypeScript caller (TypeScript reads `process.versions.node`).
- **`readProcStat` and the PID namespace**: `squeal_presence::host::{read_proc_stat, pid_namespace}`, mapped into `LeaseHost` in `squeal-cli`. Nothing moved: `squeal-ps` cannot depend on `squeal-presence`, and its goldens are untouched.
- **Collation**: `squeal_code::Collation::from_env` over the command's environment, the default locale `localeCompare` uses.
- **The environment**:
  - `HOME`, `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, and `XDG_CACHE_HOME` for `readCheckouts`, all from the command's environment.
  - `os.homedir()` is `getpwuid_r`'s home of the real uid, read only when `HOME` is unset or empty.
  - The uid comes from `getuid`. The temp dir is `/tmp` (`options.tempDir ?? "/tmp"`).
- **The clocks**: `Instant` for `performance.now`, `thread::sleep` for the wait.
- **The Node version**: `node --version` of the `node` on `PATH`, read once, bounded at 3 s, and only when a Codex runtime's floor is compared.

### Decisions the brief did not settle

- **The text form is refused.**
  - `squeal ps` without `--json` and without `--locks` exits 2 with `squeal ps: the text form is not in this build; use --json (spec 032 D10)`.
  - The refusal comes after the checks TypeScript makes first: usage, platform, and `--repo` outside a repository.
  - `--locks` without `--json` prints `renderLocks`, which row 032-20 ported.
- **A Codex runtime's Node floor is compared with the `node` on `PATH`.**
  - TypeScript compares with `process.versions.node`: the Node that ran `squeal ps`, and the one the hooks run.
  - With no `node` found, or one that prints no plain version, every floor counts as met.
  - Case `codex-runtime-node-floor` fails when the floor is ignored. Its floors are `99.0.0` and `0.0.1`, which give the same answer on every real Node; the replay injects `22.19.0`.
- **`readProcStat` and the PID namespace are wired in `squeal-cli`**, not moved (previous section).
- **A file time `toISOString` cannot hold ends the snapshot**, as TypeScript's throw does: `squeal ps: no snapshot: Invalid time value`, exit 3 (`date_of` returns `Err`).
- **Inputs TypeScript reads from its process are recorded per case** and injected in Rust:
  - `XDG_CACHE_HOME`: the generator sets `process.env`.
  - The signals: `fakeKill` makes the listed pids alive and any other `ESRCH`.
  - The PID namespace: recorded, but no case's lease has a start time, so none is compared.
  - The collation of the checkout folders: `localeCompare` groups, as in the model golden.
- **The replay compares text, not filled values.** It writes its own output with the generator's placeholders (`$FIXTURE`, `$UID`, `$ID(<root>)`, the roots taken from the line's own `$ID(...)` names). So padding or escapes cannot hide behind a filled expectation.
- **The binary test lives outside `squeal-ps`**, in a new file, `squeal-cli/tests/ps.rs`.
  - It starts `sh` through a link named `node`, since discovery reads `node` processes only, with the command line of a store process.
  - `ps --json` must list that pid once, with `file` and `commonDir`. The snapshot's keys must be in order, `sampleMs` plausible, and the exit 1 exactly when `flags > 0`.
  - `ps --locks --json` must parse as `{version, repositories}`.
  - On failure it prints only key names and its own child's fields, no host data.

### Every branch

`BRANCHES.md`, section "Row 032-23", covers `ps.ts`, the snapshot and flag files, and the helpers they call. It gives a case for each branch arm, found by running each case alone under V8 coverage, and says why no case takes the rest.

`malformed_input_fails_with_its_path` checks strict decoding. It replaces every input and output field of two cases with each JSON type the contract does not allow, or removes it, and the replay must fail naming that field. The whole input is decoded before the command runs (review wave-3c B4): every `input.env` variable, read by the command or not, and both samples in full (`host::Host`: stores and their rows' values, tree entries with each field, `removed`, mtimes, `/proc/locks`). So a case that never waits, or never asks for a variable, still rejects a malformed one. `ps_snapshot/eager.rs` drives the review's seven probes (`input.env.HOME` as `null`, `true`, `42`, `[]` and `{}`; `input.second.tree=[true]`; `input.second.stores={"x":[true]}`) and ten more of the delta through `check` on `unknown-option`; each must fail with its indexed path, such as `input.second.tree[0]`. Tree entries decode in `common/entries.rs` (exactly one of `hex` and `text` or `target`, no unknown field, no mode on a link), store rows in `ps_model/store.rs` (`store_rows`).

### Smoke run (2026-12-12, this host, release binary vs the committed bundle 0.1.805)

`rust/target/release/squeal ps <args>` and `node plugins/claude-code/dist/cli/squeal.mjs ps <args>` ran back to back from this worktree, three pairs for each command.

- **Masked**: `at`, `sampleMs`, the CPU, memory and swap figures and shares, `host`, `skipped`, `remainingMs`, `drainLeftMs` and `startedAt`. Every remaining value is compared by path.
- Nothing of the host's process list is kept here.

`ps --json`:
- Rust took 2.02 to 2.03 s at 26.6 to 27.3 MB peak RSS; TypeScript took 2.21 to 2.23 s at 106 to 110 MB.
- Both exit 1, because this host has flags. Key order is equal in every pair.
- The differing values all moved with the host:

  | Pair | Values that differ | Why |
  |---|---|---|
  | 1 | 1 of 375 | a consumer's `alive` |
  | 2 | 3 of 374 | another consumer's `alive`, flipped the other way, and one unknown entry |
  | 3 | 110 of 380 | a daemon stopped between the two runs (4 daemons, then 3) |
  | 4 (Rust first) | 0 of 360 | |
  | 5 (Rust first) | 4 of 372 | one consumer and one daemon's `departedAt`: a daemon leaving |

The other commands:

| Command | Rust | TypeScript | Masked diff |
|---|---|---|---|
| `ps --repo --json` | about 2.0 s | about 2.2 s | 0 of 183 values differ, three pairs |
| `ps --locks --json` | 0.01 to 0.03 s at 6.8 to 7.2 MB | 0.20 s at 94 MB | byte-identical |
| `ps --locks --repo --json` | under 0.01 s at 5.6 MB | 0.18 to 0.19 s at 93 MB | 0 of 7 values differ |

## The worktrees of a native daemon (row 032-1095)

A Rust daemon serves a clone, so its row has the native-only JSON field `worktrees`: `[{worktreeId, root, pending, running}]`, or `null` with a reason in `unknown`. `worktreeId` stays `null` for it, and `work.pending`/`work.running` are the sums. A TypeScript daemon has no such key, so the contracts in `test/contracts/ps-*` do not change.

`model/worktrees.rs` reads it: the daemon holds `locks/<worktree id>.sqlite` from before it opens a worktree until it has closed it, so the locks of its open files (`/proc/<pid>/fdinfo`) say what is open. A lock line that names another inode than the open file cannot be told. Not `/proc/locks`: one read of it can skip a held lock while other processes lock. macOS shows no locks: there an open lock file is the evidence. The store gives only the name and the waiting files; its rows outlive a close. A served worktree whose folder is gone is left out.
