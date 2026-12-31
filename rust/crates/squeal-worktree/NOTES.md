# Worktree registration and Node resolution (032-44)

`WorktreeEnv::new(root, temp, home_fallback, git, session_node, vars)` takes
owned absolute `PathBuf`s, `Option<PathBuf>` for the session executable and
a replacement `BTreeMap<OsString, OsString>`. Pass the actual Node executable
if known, not a manager shim. `HOME` wins over the explicit fallback. Supply
an absolute home, an existing cwd and a distinct temp directory per root.
The caller creates and removes directories. Re-register to change inputs.
`command(&absolute_program)` sets cwd and replaces the environment, including
`PWD`, `TMPDIR`, `TMP` and `TEMP`. The caller owns stdio and deadlines for
commands it starts. Registration and native work need no Node.

## Status (032-49)

Only for a Node mismatch, **after** the read transaction, call
`env.pinned_node()` or `env.pinned_node_until(deadline: Instant)`. Match:

- `PinnedNode::Pinned { binary, version }`: D19 `state: "pinned"`, `wanted`
  is `version` without `v`. The executable is an absolute `PathBuf`.
- `PinnedNode::Unpinned { reason, wanted }`: `reason.as_str()` gives `none`,
  `range`, `too-old`, `missing` or `session`. Omit an absent `wanted`;
  otherwise keep the first value's spelling, including any leading `v`.

## Engine (032-54)

For git, collect `env.vars().clone().into_iter().collect::<Vec<_>>()` once
and borrow that slice for `squeal_wire::tree::Tree` alongside `env.root()`,
`env.git()`, `env.temp()` and the engine's timeout. For JS, pass this
registration's pin to `env.node_launch(&pin)?`. `None` means no selected
executable, not permission to search the daemon's PATH. Move `NodeLaunch`'s
`program` and `env` into `squeal_wire::client::Launch` with `env.root()` as
cwd, `env.temp()` as temp and the absolute bundled CLI. Only a pinned launch
prepends its binary's directory to PATH. An unpinned launch uses the supplied
session executable with PATH unchanged. This selects a program, **not** a
verified identity. Take key inputs only from the verified host start (032 D14).

## Bounds and differences from `node-pin.ts`

- Unix. No downloads. A supplied session binary is checked with `--version`
  for an eligible pin because the Rust caller has no `process.versions.node`.
  When it matches, it is asked once which program it is, and the pin names
  that one: a version manager's program starts another Node when the
  project's files change (032-1280).
  Then nvm, fnm, Volta, asdf, mise, n and absolute PATH entries, in order.
  Ignore relative manager roots. A PATH shim runs from the project root and
  must report an absolute executable file. `path_first` rejects directories
  containing `:` since PATH cannot represent them as one element.
- A search gets 5 s total or the shorter caller deadline. Each candidate gets
  at most 2 s through stdout EOF **and** exit, and 16 KiB of stdout. A stuck
  or overflowing probe loses its private process group to SIGKILL and is
  reaped off the caller's path. An unsuccessful search, including timeout,
  means `missing` as in D18, not a separate status state. As with git, a
  blocking kernel operation (filesystem, spawn) itself cannot be preempted.
- The per-registration cache keeps up to 16 successful `--version` replies,
  checking executable status, device, inode, size, mtime and ctime. No lock
  spans a probe. No cached failures. Re-run PATH shims on the next search:
  the target can change independently of the shim. Search deduplicates PATH
  by real path. Resolution cannot prevent replacement before host startup.
- Read pin and config files afresh. Non-regular, unreadable or larger than
  1 MiB counts as unreadable (skip that pin file, default project policy).
  Only `node: "session"` opts out. Full policy diagnostics belong to the
  policy loader. The Node floor test checks `package.json`'s `engines.node`.
