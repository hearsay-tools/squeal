# Host pool settings (row 032-372)

`settings::resolve` gives the host agent one registration's `host::Config`
and the one note TypeScript 0.1.812's daemon says at start. It runs once per
registration on the starting root's own owner during its asynchronous
startup (row 032-410), never on the socket thread, on the host agent or
under the registry lock: its reads have no time bound (research F7), so a
stalled file system delays only that root. A refusal (`Err`) means that
root runs no work under guessed limits.

## Inputs and where each comes from

| Input | Source at wiring time | TypeScript |
|---|---|---|
| `worktree_id` | the registration's stored id, `layout::worktree_id_of_real_path(settings.root)` (`registration/mod.rs`), the same id 363's `Config.id` and marks use | `opened.worktreeId` |
| `root` | `socket::Settings.root`, the registered root | `opened.root` |
| `common_dir` | the clone pool's `scratch.common_dir()` | `opened.commonDir` |
| `env` | `host_env(&settings.env, &settings.home)`, the same `HOME` fallback as `WorktreeEnv::new`; 363's `Worktree.env` takes the same value | `options.env`, `homedir()` for an empty `HOME` |
| `cpus` | `squeal_presence::host::host_load().cpus` in the daemon process | `os.availableParallelism()` |

Never the launching shell's environment or cwd: `resolve` reads no process
environment and changes none.

## What it matches

- `capacity.hostSlots`: positive integer, default `max(1, cpus - 1)`, cut to
  `cpus` with TypeScript's cut line. A `1e300` is an integer and is cut.
- `capacity.backgroundShare`: a finite number from 0 to 1, default 0.75.
- `capacity.projects[<repository root>]`: keys normalized by real path (else
  `path.resolve`), two spellings keep the tighter cap, the cap is at most the
  host's slots. The project id is `repositoryRootOf`'s string as returned:
  a main worktree's root as registered, a found candidate's real path, or the
  common dir (bare, linked worktree of a `--separate-git-dir` repository).
- `log: true`: the TypeScript daemon always gives its pool its log.
- The note: every problem of the file (`runner.hostIdleMinutes` and
  `capacity.groupSlotScope` included), then the cut line. `note_after(last)`
  is TypeScript's check against the newest stored note for `path`; the store
  read stays the caller's.

## Differences from TypeScript (bounded reads)

All reads go through one nonblocking descriptor each and take a regular file
of at most 1 MiB:

- User config (row 032-403, decision 25924): see "Personal settings" below.
  `resolve` fails, and the registration must run no work under guessed
  limits, when the file is a FIFO or a device (directly or through a
  symlink) or is past 536,870,887 bytes. TypeScript blocks on a FIFO with no
  writer, parses what a device returns, and from 536,870,888 bytes notes a
  read error and uses the defaults.
- `.git` file: the same cases are unread, so that layout is not matched;
  TypeScript would block or read it whole. Git itself refuses a `.git` file
  over 1 MiB ("too large to be a .git file", Git 2.43: 1,048,576 bytes are
  read, 1,049,000 refused), so no real worktree is lost.
- `<common>/config` (row 032-402): a FIFO or other special file is unread,
  where TypeScript blocks or reads a device. A regular file of any size
  TypeScript reads is read: see below.

## The common dir's config at any size (row 032-402)

`git_config.rs` streams `<common>/config` in 64 KiB reads and runs
TypeScript's two line regexes one character at a time; `worktree_path.rs`
resolves the value as it streams. Memory is one read buffer, at most three
carried bytes of a cut UTF-8 character, and per value two paths of at most
4096 bytes (as written, and without a `"..."` pair) plus one whitespace run
of at most 4096 bytes.

- Whole file first. `readFileSync` returns no text on a read error or past
  its size, so neither does this, even when `core.worktree` came early.
- Size: Node's largest `readFileSync(…, "utf8")` is 536,870,887 bytes; from
  536,870,888 (`MAX_STRING_LENGTH`) it throws `ERR_STRING_TOO_LONG`. The cut
  is by bytes, whatever they decode to (ASCII, 3-byte characters, invalid
  bytes), bisected on Node 22.19.0 and 26.13.0 on Boat. Past it the file is
  unread here too: only the parent candidate is tried.
- Text: lossy UTF-8 as of the whole file, split on `\n`; the header capture
  kept to five characters (`core` is four); first nonempty match in `[core]`
  wins; a header TypeScript cannot read keeps the section before it; one
  pair of quotes removed; leading, inner and trailing whitespace runs of any
  length handled, inner ones kept in the path; `\r`, U+2028 or U+2029 inside
  the value is no match. The unit tests compare every read size against
  `squeal_store::layout::core_worktree_named` over the whole text.
- Long values: `normalize(common_dir.join(value))` is built component by
  component. Only a path of at most 4096 bytes is kept; components past it
  are counted, and `..` pops a counted one first, so a value of any length
  that pops back (`./` or `d/../` repeated, a long component then `..`)
  resolves exactly. A path still longer is no candidate. TypeScript's
  `gitDirIs` of it is false too: no system call takes a path that long
  (Linux `PATH_MAX` 4096 with its NUL, macOS 1024), so both go on to the
  parent candidate.
- No time bound: a stalled file system stalls this read as it stalls
  TypeScript's (research `beta-5-r6-capacity-inputs.md` F7).

After this row `squeal_store::layout::core_worktree_named` has no production
caller; the unit tests keep it as the oracle.

## Remaining discrepancy, outside this row

`squeal-remote/src/daemon_lane/factory.rs` keeps its own `core_worktree` and
`repository_root` (parent's decision: byte-unchanged here). TypeScript's
`daemon-lane.ts:308` calls the same `repositoryRootOf`, and the remote copy
differs at the edges that `squeal_store::layout::core_worktree_named` keeps:
a header TypeScript cannot read (`[]`) keeps the previous section; JavaScript
`\s` (no-break space and U+FEFF are whitespace, NEL is not); a value cannot
span `\r`, U+2028 or U+2029; a found candidate that fails `realpath` is
`path.resolve`d, not replaced by the common dir; and its reads are unbounded.
The store's tests pin the parser cases; `settings/repository.rs` keeps the `realpath` fallback.

## Personal settings (row 032-403, decision 25924)

`squeal_policy::user::load_user_config(path, cpus) -> io::Result<UserConfig>`
and `resolve(&Inputs) -> io::Result<HostSettings>`.

- Ok, as TypeScript: a missing file or a directory is the defaults with no
  note; every open or read error (`EACCES`, `ELOOP`, a socket's `ENXIO`,
  `EIO`) and malformed JSON or a non-object is the defaults with
  TypeScript's note.
- Err, a refusal: a FIFO, a character or block device, a file whose
  `fstat` size or whose read on the same descriptor passes 536,870,887 bytes
  (row 402's measured `readFileSync` ceiling), or an input buffer that cannot
  be allocated. The text is self-contained: `personal settings file <path>
  <reason>; Squeal will not guess host limits without it, so work that needs
  them is refused. <remedy>`. It quotes nothing from the file. A caller may
  prefix its own context. Kinds: `Unsupported` (special file),
  `FileTooLarge`, `OutOfMemory`.
- No byte limit below that ceiling and no depth limit. Validity is V8's own
  iterative scanner (`squeal_policy::v8_json`, its messages too). The text is
  then read in place (`user/cursor.rs`): no tree, no recursion, no deep drop.
  Each object of the shape (top, `capacity`, `runner`, `capacity.projects`,
  each entry) is read as `JSON.parse` keeps it: a repeated name in its first
  place with its last value, array-index names first. Scalars are
  `squeal_json` values of their own text, so `2.0`, `2e0`, `20e-1` are 2.
  `SHAPE`, the leaves, `unknown_key` and the shared loader's wording are
  reused. Only the walk is new.
- A problem that quotes a container (`"capacity.hostSlots" must be ...,
  got [[...]]`) prints it as `JSON.stringify` does, by a loop
  (`user/stringify.rs`). Node 26.13 prints any depth (no `RangeError` up to
  16,777,216 levels). Node 22.19's `JSON.stringify` throws `RangeError:
  Maximum call stack size exceeded` from 4,165 nested arrays or 4,164 objects
  (bisected on Boat), so stable on the floor Node throws out of
  `capacityReader` there. Rust gives the settings and Node 26's note instead.
  This is the one recorded difference in values that stable reads (`tests/host_settings/large.rs`).
- Reader agreement: the cursor trusts the scanner's verdict. Should
  `squeal_json` refuse a scalar or name the scanner accepted, the load is a
  refusal (`InvalidData`, "could not be read consistently (byte N)"), never
  a guessed value. `user/agreement_tests.rs` checks every number spelling of
  up to five characters from `-+0123456789.eE` and every escape and raw
  character below U+0800 against both readers.
- Costs: `capacity.projects` normalizes each root once and finds spellings
  by hash (100,000 entries x2 took 528 s before, the whole unit suite now
  ~2 s). Not strictly linear: names are hashed, array-index names sorted
  (`O(k log k)`), and a quoted value's skips are binary searches over its
  container ends (`O(n log n)`).
- Memory: the read buffer and the scanner's UTF-16 copy (2 bytes per unit,
  freed before the walk) are the only fallible allocations (`try_reserve`,
  refusal `OutOfMemory`). Everything after is ordinary allocation, which
  aborts on exhaustion. A quoted value adds 8 bytes per container (ends,
  `u32`, sound because text is at most 3 x `MAX_BYTES` < 2^31) and 8 bytes
  per open level. An object whose members do not print as written also
  keeps its member list. Nothing in the loader recurses beyond the shape's
  two levels. Every load below ran on a 256 KiB thread stack.

Peak RSS and wall time, Boat `large` (BogoMIPS 7100), release build, 8 CPUs,
same files, Rust (`load_user_config`) against 0.1.812 `capacityReader` on Node
26.13.0:

| File | Bytes | Rust RSS / time | Stable RSS / time |
|---|---:|---|---|
| 500 MiB string beside the caps | 524,288,095 | 1.54 GB / 1.2 s | 1.11 GB / 0.8 s |
| same, invalid at the end | 524,288,096 | 1.54 GB / 1.4 s | 1.11 GB / 1.2 s |
| 64M-deep array, unknown key | 134,217,819 | 461 MB / 1.0 s | 6.63 GB / 10.7 s |
| 16M-deep array quoted at a known key | 33,554,459 | 330 MB / 1.7 s | 2.35 GB / 103 s |
| 4M-deep object quoted at a known key | 25,165,852 | 149 MB / 1.4 s | 615 MB / 7.4 s |
| same object, unknown key | 25,165,916 | 80 MB / 0.2 s | 593 MB / 0.7 s |
| 16M-item array quoted | 33,554,462 | 134 MB / 1.1 s | 319 MB / 0.3 s |
| 2M projects | 48,888,953 | 580 MB / 5.5 s | 1.06 GB / 12.7 s |
| 4M unknown top-level keys | 50,888,976 | 929 MB / 6.4 s | 1.86 GB / 8.3 s |

The near-ceiling rows are the read buffer plus the UTF-16 copy (about 3x).
The scanner takes code units, and `v8_json.rs` is outside this row. Many
small members cost the most per byte (about 18x for 4M keys: names, their
hash and one problem each).

Not bounded in time: a stalled file system stalls the read as it stalls
TypeScript (research F7). A socket stays TypeScript's `ENXIO` note and
defaults.
