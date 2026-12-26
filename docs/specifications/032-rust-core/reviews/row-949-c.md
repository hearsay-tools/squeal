PASS 3ab111b46996ac28358e954c4d4c9578300d4895 (0 blockers)

# Row 032-949, third look

Range 2c7b103ee8..3ab111b469. The invariants were written down before the earlier looks were read. B1 and B2 of [row-949.md](row-949.md) are repaired: in every update to, from and between builds of the head, Codex kept all ten hooks trusted.

## Setup

Two boat.dev sandboxes. Real release builds, packaged with `scripts/package-rust-bundle.ts`, only the version stamped: head as .900 and .901 (a30723ab2dab, 94198d03d189), base as .898 and .899 (d92d4a51dc69, f698f6c5bad6). Published beta.165 and stable 0.1.812, the latter installed by its public `install.sh` with the real marketplace. Codex 0.180.0 and Claude Code 2.1.358 against a local fake model. Each installation had its own Linux user. A first round with one shared user mixed up the daemons of the homes and does not count.

## Run 1: Codex

Ten hooks approved on published beta.165, through Codex's own `config/batchWrite`. After each step one `codex exec` with an edit that breaks a test. "Same" means every byte and mode of the plugin folder and of `hooks.json` equals the approved ones.

| Case | 165 to 900 | 900 to 901 | 901 back to 165 | 165 to 900, the other way |
| --- | --- | --- | --- | --- |
| plugin, `install.sh` first | same, 10 trusted | `squeal update`: same, 10 | same, 10 | `squeal update`: same, 10 |
| plugin, `squeal update` first | same, 10 | `install.sh`: same, 10 | same, 10 | refused, note 1 |
| no plugin, `install.sh` first | same, 10 | same, 10 | same, 10 | same, 10 |
| no plugin, `squeal update` first | same, 10 | same, 10 | same, 10 | refused, note 1 |
| no stable before, `squeal update` first | same, 10 | same, 10 | same, 10 | refused, note 1 |
| plugin, `CODEX_HOME` with a space and a quote | same, 10 | same, 10 | same, 10 | same, 10 |

The start message and the new failure reached the model after every step in this table.

**Rollback to stable (`--rollback`, both programs):** exit 0, stable's files are back. **Here "all ten still trusted" does not hold.** With the plugin all ten are "modified" and no hook text arrives, because the approval was for the beta's bytes. Without the plugin `hooks.json` is gone. Published beta.165's own rollback and the base restore the same files, with the same silence seen on beta.165. A new install of 900 by `install.sh` afterwards has the approved bytes, ten trusted, text arrives. Not caused by this row and it cannot be repaired here: it is the other side of the known first switch from stable.

## Run 2: containers

Docker, image node:26.13.0, the user's own group and group 0. "Refused" means exit 1, no file of the home changed, and the text names PID, container and `squeal stop` there.

| Container | Head | Base |
| --- | --- | --- |
| `~/.claude` at another path, stable daemon in it | refused | goes through |
| only the plugin folder at another path, read-only | refused | goes through |
| `~/.codex` at another path, Codex's runtime in it | refused | goes through |
| whole native folder at another path, native daemon from it | refused, also in group 0 | goes through |
| `~/.claude` elsewhere, native folder at the same path (update, `install.sh`, rollback) | refused | refused |
| each of the first three, and the fifth, stopped | update goes on | goes on |

Base was run in the user's own group for these. After the switch, the stopped container started again: session start names the folder to mount, exit 0; the CLI says the same, exit 1 (base: "not found", 127). Codex there exits 1 without a word, as on the base; the fixture README accepts that.

**Second installation of the same user.** Its two containers, one with its files at the first one's path, do not hold up the first installation in the user's own group. Its own update is refused while they run (base: goes through) and works once they are stopped.

**Containers without Squeal of ours:** a server, a mounted repository with `node --watch`, `~/.claude` mounted with only other programs, a root container, an own stable at the same path with a daemon. Six switches and rollbacks in a row, both groups: exit 0 on head and base, no process ended. Two cases are refused in group 0, on the base as well: a process with a Squeal path as mere data, and the second installation at the first one's path.

## Claude Code

Not asked for, but its hook commands did change. Real `claude -p`, with the plugin, without it, and with a home named `o'b r $d`: 165, 900, 901, 165, 900. Start message and failure reached the model each time, also the start message after a rollback to stable.

## Run 3: tests

| | Head | Base |
| --- | --- | --- |
| install-sh-rust, Node 22.19.0 and 26.13.0 | 94 of 94, twice | not run |
| install-sh-containers | 28 of 28, twice | not run |
| install-sh-claude-cached | 5 of 5, twice | not run |
| `update::` as in packer-check | 74 passed, 1 failed | 72 passed, 1 failed |

None skipped in the three files. The one failure on both is the announced `one_execution_through_both_switches`.

## Older than this row, for rows of their own

1. `install.sh` stops with "unowned directory: …/versions/<v>" when `squeal update` installed that version earlier and `install.sh` has switched away since. Nothing changes. Same on the base.
2. **Codex can undo the beta by itself.** When it refreshed its marketplace, it put stable's files back into the plugin folder: ten "modified", hooks silent, and then every update and rollback stops with "changed since installation" or "modified since installation". Seen twice in the first round, once with published beta.165 installed. The exact trigger was not looked for; the runs above let that refresh finish first.
3. `squeal start` fails with "invalid input parameter" in a container whose user has no line in `/etc/passwd`. Same on the base. With such a line, or as user 1000 of the image, the advised mount works.

## Not tested

macOS, Podman, rootless Docker, Antigravity, Pi, OpenCode, the interactive Codex screen, a session kept open across a switch, two updates at once, the three installer test files on the base.
