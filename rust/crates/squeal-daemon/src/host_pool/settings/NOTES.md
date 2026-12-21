# Host pool settings (row 032-372)

`settings::resolve` gives the host agent one registration's `host::Config`
and the one note TypeScript 0.1.812's daemon says at start. Nothing calls it
yet: the agent, thread and registration wiring follow.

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
