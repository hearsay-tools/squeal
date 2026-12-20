PASS 2866f637a4bdca80561ab3c9f9601de8b4c869ba

Rows 032-346 and 032-347. Narrow re-review of `a3750797f9..2866f637a4` against [R10-B12](wave-11c-r10.md) and [the Wave 11c brief](../tasks/wave-11c.md). Both branches closed. 0 blockers, 1 non-blocking should-fix (Darwin process census), 0 nits. One protocol note below.

## Verification

Linux x64. `export GIT_NO_REPLACE_OBJECTS=1`. Clean candidate worktree. Parent's prebuilt debug `squeal --version` returned `0.1.812`. No local full suite, live installation or benchmark. Step 6c: no benchmark inputs or job on these rows, unverified. No daemon or store code changed in this delta.

```text
git rev-parse HEAD HEAD^{tree}
2866f637a4bdca80561ab3c9f9601de8b4c869ba
f584756b9458f639bf98f609ca9df005c908bb7d
pnpm install --frozen-lockfile --store-dir=$(pnpm store path)    325 reused, 0 downloaded, pnpm 12.15.0
pnpm run build                         exit 0 on Node 26, no tracked drift
git diff --stat a3750797f9..HEAD       2 files changed, 180 insertions(+), 88 deletions(-)
git status --short                     empty before and after verification
```

On **both** Node v26.13.0 and v22.19.0, selected Node first on PATH and in `SQUEAL_NODE`, peer in `SQUEAL_PEER_NODE`. `pnpm exec node -v` confirmed each. `SQUEAL_BIN` set to the debug binary for the separate Vitest gates.

```text
sh -n install.sh                       exit 0
git diff --check a3750797f9..HEAD      empty
git diff --name-only a3750797f9..HEAD  install.sh and test/cli/install-sh-rust.test.ts only
git diff --name-only b387388dc9..HEAD -- rust/   empty since R6
pnpm run lint                          5528 files, 3 warnings and 2 infos outside delta, exit 0
pnpm run typecheck                     exit 0
pnpm run check:private                 8358 added lines in 50 files, ok (empty local denylist skipped)
pnpm run check:version origin/main     0.1.812 -> 0.1.812, adapter 1.0.4 -> 1.0.4, ok
squeal hold -- pnpm exec vitest run test/cli/install-sh-rust.test.ts test/cli/install-sh.test.ts test/cli/install-antigravity.test.ts
                                       3 files, 97 passed (26: 83.66 s, 22: 84.19 s)
squeal hold -- pnpm exec vitest run test/cli/update-cutover.test.ts
                                       1 file, 6 passed (26: 44.84 s, 22: 41.56 s)
squeal status --wait 60000 install.sh test/cli/install-sh-rust.test.ts
                                       revision 12 on both Nodes, revision 13 after restarting the idle daemon: 15 selected current, no known failures. One unrelated unknown: test/checkout/left-under.test.ts.
```

`gh run list -b cand/032w11c-r11 --commit 2866f637a4bdca80561ab3c9f9601de8b4c869ba` and `gh run view <id> --json headSha,status,conclusion,jobs` on that SHA:

| Workflow | Run | Conclusion |
| --- | --- | --- |
| Private material | 50573729101 | Attempt 1 success |
| Rust release bundles | 50573731406 | Attempt 1 success, four targets |
| Rust parity | 50573729149 | Attempt 1 success, six jobs |
| Rust | 50573728758 | Attempt 5 success, Ubuntu x64, ARM64 and macOS 26. Attempts 1 to 4 failed on macOS only, details below. |
| CI | 50573729093 | Attempt 1 success, six Node 22 shards, Node 24, Node 26, CI result, export and publish |

`gh run view 50573728758 --attempt 1 --job 156051279701 --log-failed`: macOS `code_gate::measures_uncached_node_test_and_reports_missing_loader` failed at `crates/squeal-cli/tests/proof/mod.rs:62` with `squeal code: budget` for `--timeout=1` (262 passed, 1 failed). Both Ubuntu jobs passed. Outside this delta.

**S1. Proven failure, plausible cause, non-blocking:** `gh run view 50573728758 --attempt 2 --job 156054151682 --log-failed`: macOS `update::rollback::upgrades_shell_install_and_preserves_backup`, `tests/update/mod.rs:65`. `install.sh --prerelease --yes --antigravity` printed the confirmation header then exited 1: `Command failed: ps -ww -p 49689 -o args=`. The unchanged Darwin probe (`install.sh:1026`, `git blame` `fa945e574d7`) failed closed. A process could have exited between the shortlist and per-PID read. The log does not prove that cause or an unsafe cutover. If handled separately, skip a failed read only after establishing that the PID is gone. Keep other errors fatal.

`gh run view 50573728758 --attempt 3 --log-failed`: macOS job `156057136522` passed both previous failures. Only `status_at::live::regressions::simultaneous_zero_wait_runs_serialize_admission` failed (`tests/status_at/mod.rs:206`, `--wait=12000`, expected exit 0, got 3, 262 passed). Outside this delta.

`gh run view 50573728758 --attempt 4 --log-failed`: macOS job `156059886843` repeated S1 in the same rollback test, this time `ps eww -p 49150 -o command=` at `install.sh:1030` (`d5781a41e87`). 262 passed. Follow up separately with live and exited PID controls for Darwin process reads. A nonzero command exit is not itself proof the writer disappeared.

## R10-B12: independent reproductions

On both Nodes I used fresh isolated HOME, XDG and TMPDIR values, a stripped copy of the binary packaged by `scripts/package-rust-bundle.ts` for `0.1.812`, and the [R6 fixture](wave-11c-r6.md) with a committed `nodeTest` case. `My App/bin/squeal` was a PATH alias to `squeal-beta`. I launched `squeal --serve-live "$common"`, registered `other` with `squeal start`, checked the real tag-7 reply against clone, server, PID and exact worktree IDs, and observed the runner host before mutating the fixture. The installer used its own valid `$HOME/run`.

```sh
strace -f -e trace=kill,connect sh "$installer" --native --version 0.1.812 --pi --yes
```

I also omitted `--yes` with a PTY supplying `y`. Refusal below means exit 1, `cannot verify daemon root for PID <pid>`, no installer signal, daemon still live and no `current` entry (including dangling symlinks). Drain means exit 0, exactly three connections to the expected socket, only the daemon signaled, daemon and hosts gone, `current` published and no nonempty `*.sqlite-wal` in the store directory.

| Scenario | Both Nodes |
| --- | --- |
| A: short missing runtime, healthy linked checkout | Fallback `/tmp/squeal-<uid>`, only `other` listed, drain |
| A: same, `other/.git` points at main's `.git` | PTY and `--yes` refused, host live |
| A: moved socket directory to `old-socket`, healthy or broken link | Both refused, zero connections to the former path, host live |
| A: runtime `0777`, symlink or regular file | Fallback, only `other` listed, drain |
| Runtime created after launch or changed to `0777` after launch | Original fallback or local socket respectively, only `other`, drain |
| B: `gitdir:` missing its space | Git exited 128. Installer refused. See host control below. |
| B: `commondir` redirects to `third/.git` | Git resolved the third clone. Installer refused, host live. |
| Invalid reverse pointer, oversized `commondir`, symlink gitfile, extra LF, or redirect in main `.git` | All refused, hosts live |
| Link lost its space or `commondir` changed at the PTY prompt | Refused on second census after `y`, no signal or publication |
| Both registered, linked only, idle `--serve-live`, foreground `squeal daemon './work tree'` | Drained. Listed `other` then `work tree`, `other` only, main clone path, main worktree respectively. |

Two controls distinguish installer behavior from other processes:

- **Regular file:** `--serve-live` bound the fallback. The unchanged `squeal start` client with that same file as runtime exited before installation with `Not a directory (os error 20)`. Unsetting `XDG_RUNTIME_DIR` for the registering client only joined the same daemon. Installer connections and drains then passed (PIDs 2736816 and 2737514).
- **Runner lifetime:** the missing-space case did not keep the host alive here. Daemons 2623766 and 2667369 still returned the linked ID after refusal, but hosts 2623809 and 2667400 were gone. In fresh controls with **no installer**, hosts 2629066 and 2629878 were already gone at the first 100 ms sample after that edit. With no edit, both controls retained their hosts for four seconds. Atomic replacement also reproduced the loss. This does not show an installer stop. No unconditional host-survival claim for this mutation.

## What fits and next inputs

- `install.sh:848-909`: `validLiveDir`, `gitLine` and `cloneWorktrees` check canonical live directories and bounded regular files against `scratch/git.rs`, including exact forward and reverse links and `../..`. A lost registered candidate now fails the ID join rather than vanishing from the displayed set.
- `install.sh:934-1008,1130-1178`: `alive` distinguishes a departed process from a live one with no socket. `queryStats` checks PID and incarnation. `nativeStats` tries the daemon's runtime and fallback under one two-second deadline. `probe` cannot substitute main for unavailable Stats. A verified empty inventory still identifies an idle clone. `discover` awaits this evidence.
- `install.sh:1190-1223`: `stop` compares the fresh list and probes again before signaling, including the claim, incarnation and per-root registrations. Preserve verification before drain, worktree before store, 15 s per shell group, WAL truncation before publication and the separate Rust 60 s stop budget. No D3, plugin or stable version change.
- **Plausible, non-blocking:** `install.sh:1140-1145` treats any non-`starting` phase with a nonempty registration string as a token. Rust `launch::registration_state` also checks the phase set, token format and uniqueness. No such malformed row observed from `service/registry.rs:210-221`, and no incorrect listing or stop demonstrated. If tightening this seam, mirror those checks with a malformed-inventory fixture.
