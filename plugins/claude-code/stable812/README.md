# Squeal plugin for Claude Code

Spec 001 D9, ADR 0003. Released Squeal installs from the hub marketplace `hearsay` (the private repository `hearsay-tools/marketplace`), which pins this directory at a release tag (`squeal--v<version>`), so the plugin id is `squeal@hearsay` (row 001-164, `research/release-hub.md`). This repository's root `.claude-plugin/marketplace.json`, named `squeal`, lists this plugin with source `./plugins/claude-code` for installs from a checkout; Claude Code (verified with 2.1.288) resolves plugin sources of a `github` or `git` marketplace against the clone root, so that manifest cannot live in this directory.

## Install with install.sh

From a terminal, once per machine: `curl -fsSL https://raw.githubusercontent.com/hearsay-tools/squeal/squeal--v<version>/install.sh | sh` installs `squeal@hearsay` at user scope in Claude Code and Codex, whichever is on the `PATH`, and puts `squeal` on the terminal's `PATH` (the root [README](../../README.md#install)). Then `squeal setup` in each repository, and `squeal update` after a release. `bin/squeal-launcher` is what it copies to `~/.local/bin/squeal`: at each call it finds the installed plugin's `dist/cli/squeal.mjs`, through the first entry of `installed_plugins.json` that is user scope or project scope for the working directory, and the Codex plugin cache, and runs the newer of the two when they differ, with one line naming both versions and `squeal update`. Inside Claude Code's Bash tool, `bin/squeal` stays first on the `PATH`.

## Install in a project

The plugin-first way, from inside Claude Code. Nothing needs to be installed globally. The hub repository is private, so `claude plugin marketplace add` clones it with your git credentials: run `gh auth login` first (it sets up git's credential helper), or configure another git credential helper or SSH keys for GitHub. Claude Code does not pass `GH_TOKEN` to git and has no token option; without credentials the clone fails with `HTTPS authentication failed` and then `Permission denied (publickey)` (lessons, surprise 9). From the project's root:

```sh
claude plugin marketplace add hearsay-tools/marketplace
claude plugin install squeal@hearsay --scope project
```

Then run `squeal init` once through Claude Code's Bash tool, for example by asking the agent to run it: the plugin puts its `bin/squeal` on that tool's `PATH`. From a clone of this repository, `<clone>/plugins/claude-code/bin/squeal init` does the same with no `npm install`: the CLI is bundled and loads Vitest from the project only when the daemon runs.

`squeal init` writes a minimal `squeal.config.json` (only non-default keys, such as seeded `nodeTest` projects) if the file is absent, and adds two keys to `.claude/settings.json`: the `hearsay` marketplace (`github` `hearsay-tools/marketplace`) under `extraKnownMarketplaces`, and `squeal@hearsay: true` under `enabledPlugins`. It keeps every other key and never writes hook commands. Settings are written first and restored if the config cannot be written. Each collaborator installs the plugin once: `claude plugin install squeal@hearsay --scope project`.

A project set up before the hub has the previous id: the `squeal` marketplace and `squeal@squeal` in `enabledPlugins`. `squeal init` removes both entries, writes the two above, and prints the commands each collaborator runs once to drop the old install: `claude plugin uninstall squeal@squeal --scope project`, then `claude plugin marketplace remove squeal`.

The project needs its own Vitest (`npm install -D vitest`): the daemon resolves `vitest/node` from the project root. A project without it gets a runner failure note in `squeal status`, not a crash.

## Update an installed plugin

Claude Code compares the `version` in `.claude-plugin/plugin.json` with the one it installed, and changes nothing while they match, however many commits land (Claude Code docs, [Plugin loading reference, Versions and updates](https://code.claude.com/docs/en/plugins/loading#versions-and-updates): the manifest's version comes first and "keeps every user on the cached copy until its author changes the string"). A landing on `main` ships nothing: a release moves the hub's pin to a new tag, whose version differs from the last release's, so after one:

```sh
claude plugin marketplace update hearsay
claude plugin update squeal@hearsay --scope project
```

The first refreshes Claude Code's clone of the hub; the second installs the new version when it differs from the installed one, and otherwise prints that the plugin is already at the latest version. Then run `/reload-plugins` in a running session, or start a new one: a running session keeps the hooks it loaded. Use the `--scope` you installed with. `claude plugin list` shows the installed version; `bin/squeal --version` prints the version of the bundles it runs.

The marketplace does not auto-update unless you turn it on, under `/plugin` **Marketplaces** or with `autoUpdate` on its `extraKnownMarketplaces` entry; then Claude Code updates the plugin in the background and asks for `/reload-plugins`.

## Remove from a project

From any worktree of the repository:

```sh
squeal remove            # or: squeal remove --config
claude plugin uninstall squeal@hearsay --scope project
```

`squeal remove` asks the daemon of every worktree to stop and waits until each has let go of its lock, then deletes `<git-common-dir>/squeal/` (the store, locks, run logs and repository id) and the daemons' temp directories under `/tmp/squeal-<uid>/tmp/`. A daemon that does not stop within 5 seconds, usually one finishing a test run, makes it exit 1 with nothing deleted; run it again. `squeal.config.json` stays unless `--config` is given, and while it is there the next session starts Squeal again; it is committed, so other worktrees and clones keep their copy. Run it again on a repository with nothing left and it says so. `squeal remove` never edits `.claude/settings.json`: under "Still there" it prints the uninstall command of each Squeal id the settings enable, `squeal@hearsay` or the previous `squeal@squeal`, and the `extraKnownMarketplaces` and `enabledPlugins` entries still there, to delete by hand. Uninstall the plugin with the scope you installed it with.

## Develop

For development, load this directory for one session: `claude --plugin-dir plugins/claude-code`. An install from a checkout (`claude plugin marketplace add <checkout>`) is `squeal@squeal` while this repository's manifest keeps the name `squeal`: install it at user or local scope, since `squeal init` replaces `squeal@squeal` in project settings with `squeal@hearsay`, and set `"squeal@hearsay": false` under `enabledPlugins` in the project's `.claude/settings.local.json` so the two do not both run. Renaming the in-repo manifests to a dev name waits until every machine has moved to the hub: Codex refuses to upgrade a marketplace whose name changed (`research/probes/dev-marketplace`). Claude Code ignores a `--plugin-dir` that does not exist without any message, and a relative path resolves against the current directory, so pass an absolute path when in doubt. The `init` event of `--output-format stream-json` lists the loaded plugins under `plugins`; Squeal is loaded when `squeal` is there (lessons, surprise 10).

## Contents

| Path | What |
| --- | --- |
| `hooks/hooks.json` | SessionStart, SubagentStart, UserPromptSubmit, PostToolBatch, PreToolUse (`Edit\|Write\|NotebookEdit`), Stop, SubagentStop, SessionEnd: each `timeout: 2`. The idle waiter on SessionStart, UserPromptSubmit and Stop: `asyncRewake`, `timeout: 3600`. |
| `hooks/run` | Every entry's `command`. Without its `args` it exits 0 before reading anything, so a harness that drops them (Cursor CLI) runs nothing (spec 012 CC1). With them it `exec`s them, after the per-tool hooks' `--if-squeal` test for Squeal. |
| `dist/*.mjs` | One bundle per hook, Node built-ins only. Sources: `src/harness/claude-code/`. |
| `dist/cli/squeal.mjs`, `bin/squeal` | The CLI on the Bash tool's PATH, and the daemon the hooks spawn. |
| `dist/cli/ps.mjs` | `squeal ps` alone, which `bin/squeal` and `bin/squeal-launcher` run for `ps`, so it loads only its own code (spec 014 goal 6). Any other command goes to `squeal.mjs`. |
| `bin/squeal-launcher` | The terminal's `squeal`, copied by `install.sh`: runs the installed plugin's CLI. The same file as the Codex plugin's. |
| `dist/cli/front-desk.mjs` | The daemon's socket worker thread, loaded beside the CLI. |
| `skills/squeal/SKILL.md` | When and how to pull `squeal status`, wait with `squeal status --wait`, `squeal why`, `squeal run --all`; policy keys. |
| `.claude-plugin/plugin.json` | The manifest. `npm run build` writes its `version` from the root `package.json`, the one version source; the marketplace entry carries none. |
| `package.json` | Marks the bundles as ES modules; the build writes its version too. The bundles carry the version from the build. |

`dist/` is committed: a marketplace install copies this directory as it is in git. `npm run build` regenerates it; `test/harness/plugin.test.ts` fails when the committed bundles differ from a fresh build, and CI runs `git diff --exit-code -- plugins/claude-code/dist` after its build. A change to `dist/` must raise the root `package.json` version, or a release that pins it never reaches installed plugins: CI runs `scripts/check-version-bump.ts` on pull requests and pushes to `main`, and `npm run check:version -- <base> [head]` runs it locally. `test/e2e/shipped-plugin.test.ts` runs a `git archive` copy of this directory with no `node_modules` above it against a project with its own Vitest.

## Behaviour

- Every hook exits 0 with no output on any internal error, a missing or newer-schema store, or outside a git worktree. In a repository with neither a store nor `squeal.config.json`, SessionStart starts no daemon.
- SessionStart and SubagentStart start a daemon when none answers, passing the CLI bundled beside the hooks; after spawning one, registration waits up to 750 ms for its heartbeat. PostToolBatch and Stop start one when the recorded heartbeat is older than two intervals.
- Every header says when no daemon is validating (`No daemon has validated since <time>; results are as of revision N.`), and a tool-boundary delivery says so once per consumer when that changes.
- Stop speaks only with news: a delta, a first registration that lists known failures, or a policy block. Claude Code continues the turn on Stop context, so an unconditional status header would loop. `stop.blockOnKnownFailures` blocks only on failures current at the revision; pending ones are named as pending.
- SubagentStop delivers, then unregisters the subagent's consumer unless a block keeps it going.
- SessionEnd unregisters every consumer of the session, for any `reason`, in every worktree of the store, without the daemon; when its cwd is outside any worktree it uses `CLAUDE_PROJECT_DIR`. A SessionStart for a session id first unregisters what is left of that session (subagents, other worktrees), so a missed SessionEnd cannot keep a daemon alive past the next start of the session. The daemon expires consumers silent for 12 hours, and after 10 minutes a consumer whose waiter lock file exists but no waiter holds: Claude Code kills the waiter at every exit but runs no SessionEnd after an interactive exit that followed a typed prompt.
- `stop.waitMs` is capped at 1500 ms by the 2 s hook timeout; Stop's store lock wait after it is what is left of the 2 s minus 250 ms.
- The waiter runs only for the main agent of an attended interactive session (`CLAUDE_CODE_SESSION_ATTENDED=1`, `CLAUDE_CODE_ENTRYPOINT` not `sdk-cli`), one per consumer through a lock in `<store>/locks/waiter-*.sqlite`. Every prompt re-arms it, since Claude Code runs no Stop after an interrupted turn; a second waiter exits at once on the lock. A waiter that times out records its consumer as heard from. UserPromptSubmit records the consumer as heard from too, and in an interactive session re-registers one the daemon expired, speaking only when the registration lists known failures.
- `SQUEAL_HOOK_DEBUG=1` prints a swallowed hook error on stderr; `SQUEAL_WAITER_TIMEOUT_MS` shortens the waiter; `SQUEAL_CLI` overrides the CLI that the hooks and `squeal start` spawn as the daemon. All three are for tests and debugging.

Requires Node 22.19 or later on the PATH that Claude Code hooks see.
