# squeal-ps: notes (row 032-18, 2026-12-12)

The `ps` host source: `src/core/ps/source.ts` (`PsSource`), `proc.ts` (`createProcSource`) and `darwin.ts` (`createDarwinSource`), at parity on `test/contracts/ps-source/ps-source.jsonl` (27 cases; its `README.md` lists them). `tests/golden.rs` rebuilds every case and compares the JSON text; `tests/live.rs` reads the machine itself.

## Where things are

- `lib.rs`: the `PsSource` trait, `ticks_to_ms`, `host_source()` (Linux `/proc` at `/`, macOS `ps`). `types.rs`: the values. `table.rs`: `ProcessTable`, TypeScript's `Map` (insertion order, a pid set again keeps its place, keys compared as `SameValueZero`).
- `root.rs`: `ProcRoot`, the one `/proc` reader, under a root. `squeal-presence` reads `/proc/<pid>/stat` (`lifeOf`, `readProcStat`) and `/proc/self/ns/pid` (`pidNamespace`) through `ProcRoot::host()`; its golden and host tests pass unchanged.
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
