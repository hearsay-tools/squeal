# Beta.22 in the real Codex and Antigravity CLIs

2026-12-23, 19:00 to 19:19 Warsaw time. Worker of coordinator `152e8132`'s line, task code 6524.24. Nothing was fixed.

**No real model ran.** The throwaway user has no Codex, Antigravity or Claude Code login. Each session below is the real CLI with its real hooks and tools, but a local script played the model: it replayed fixed commands, and recorded what the CLI sent it. That proves delivery (what reaches the model, when, how often). It does not prove what a model does with it, or that a signed-in session behaves the same.

## Answer

- **Codex: works, but only after the user approves Squeal's hooks again. Nobody is told.** After every switch and every rollback, all ten hooks lose their approval and Squeal is silent. The installer and the release notes do not mention it.
- **Antigravity: works.** No approval step.
- **Do not mix versions in one repository.** Nothing refuses it and no store was damaged, but a beta session can get no messages at all.

## Setup

| | |
|---|---|
| Squeal | stable 0.1.812, then `squeal--v0.2.0-beta.22`, both from their published `install.sh` |
| Codex CLI | 0.179.0 |
| Antigravity CLI | 1.6.3 (official installer) |
| Claude Code | 2.1.357 |
| Node, Vitest | 24.21.0, 5.1.2 |
| Repository | 3 source files, 3 Vitest files, git, `squeal.config.json` `{}` |
| User | `squeal-e2e`, its own home |

Stand-in model: Codex through a custom provider (`wire_api="responses"`), Claude Code through `ANTHROPIC_BASE_URL`, Antigravity through its `modelProvider: "gemini"` setting with `GOOGLE_GEMINI_BASE_URL`. All keys were dummy text.

All flags in the brief exist: `--prerelease`, `--version`, `--yes`, `--codex`, `--antigravity`, `--claude-code`. Naming at least one harness limits the switch to the named ones.

## Results

| Step | Codex | Antigravity |
|---|---|---|
| 1. Start message after the switch | Works after approval; nothing before it. Same message as stable | Works, same as stable |
| 2. Failure told once, test runs by itself | Works after approval | Works |
| 3. Fix told once | Works after approval | Works |
| 4. Claude Code and Codex together, both on beta | Works, with a limit: each session hears of its own failure and fix once, and also of the other session's. Stable does the same | Not tested (the brief names Claude Code and Codex) |
| 5. Rollback, stable session, switch again | Works; approval is lost at each step | Works |
| Real model session | Not tested: no login | Not tested: no login |

The start message, one FAIL and one PASS arrived in each of these beta sessions: Codex interactive, `codex exec`, and again after the second switch; Antigravity `-p` twice, before and after a rollback; Claude Code `-p` once.

## Finding 1: Codex drops the hook approval

New with the native switch. Codex stores two hashes per hook: the command and the plugin's contents (`trusted_content_hash`). The switch leaves `hooks.json` alone but rewrites `dist/<event>.mjs` in the plugin folder, so the contents hash changes and Codex marks all ten hooks `modified`. The rollback changes them back, and the approval given to the beta no longer fits.

- `codex exec` skips the hooks with no warning. An edit that broke a test produced no Squeal message (`beta-codex-unapproved.jsonl`).
- Interactive Codex asks at its next start: "Hooks need review. 10 hooks are new or changed." 1 Review hooks, 2 Trust all and continue, 3 Continue without trusting.
- Switching Claude Code and Antigravity later, with Codex already on the beta, kept the approval.

Smallest reproduction: install stable, approve, switch with `--codex`, then ask Codex for `hooks/list` (`hooks.mjs`): 10 `modified`.

What the user does: after each switch or rollback, start `codex` in the repository and choose "Trust all and continue". From a terminal, `squeal init --harness codex --trust` does the same and asks first; it was run here with `--yes`, on both versions. It also writes `squeal.config.json` if there is none.

## Finding 2: stable and beta in one repository

Codex on the beta, Claude Code on stable, one worktree. The installer allows this and prints no warning.

| Order | Beta session (Codex) | Stable session (Claude Code) |
|---|---|---|
| Stable first (2 of 2 runs) | **No Squeal message at all.** `squeal status --wait 30000` ends without a verdict | Works, also reports the other session's failure |
| Beta first (1 run) | Works | Gets its results, but also "No daemon is running". It starts another background process at almost every step: 7 at once here, each ending by itself after 30 s |

In the first run the beta session was still silent when it ran alone, right after the stable session had ended. Stable's store process and the beta's daemon from the mixed run were still alive then. Switching everything to the beta, which stops them, cured it. The smallest case needs no edit by the stable session: an idle one is enough (`small-*`).

Integrity checks of `store`, `code` and `lint` passed in all three repositories used for this. That covers sessions of under a minute, not long use. The cause was not traced in the code.

## Also seen

- `squeal update --rollback` needs a terminal or `--yes`. A rollback restored every installed Squeal file byte for byte (about 4,000 files compared); only Codex's own `config.toml`, which holds the approval, differed.
- Stable 0.1.812 gives no results with Vitest 4.0.18: "vitest.standalone is not a function". Not tried on the beta.
- After the switch `agy plugin list` still shows Squeal 0.1.812, although the beta runs.

## Commands for a user

```sh
curl -fsSL https://raw.githubusercontent.com/hearsay-tools/squeal/squeal--v0.2.0-beta.22/install.sh -o install.sh
sh install.sh --prerelease --version 0.2.0-beta.22 --claude-code --codex --antigravity
codex      # in the repository: "Trust all and continue"

squeal update --rollback
codex      # approve again
```

## Evidence and leftovers

Evidence: the folder `beta22-codex-antigravity` in this task's notes directory. `mock.jsonl` holds every request each CLI sent to the stand-in, but the stand-in was restarted during the work, so its request numbers repeat: use the times. `snap-*.txt` are the file hashes.

Left for the user `squeal-e2e` so real sessions can follow: `~/b22` (1.1 GB), `~/.local/bin/agy`, Squeal for Claude Code, Codex, Antigravity, Pi and OpenCode (stable's installer adds every harness it finds), with the first three on beta.22. The Antigravity installer added a line to `.bashrc` and `.profile`. All daemons and the stand-in are stopped.
