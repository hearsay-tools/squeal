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

- User config: a FIFO or other special file, or a file over 1 MiB, is one
  problem (`could not be read: <path> is not a regular file` / `is larger
  than 1 MiB`) and the defaults. TypeScript blocks on a FIFO with no writer,
  parses what a device returns, and reads a large file whole. Symlinks are
  followed, as TypeScript follows them.
- `.git` file and `<common>/config`: the same cases are unread, so that
  layout is not matched; TypeScript would block or read them whole.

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
