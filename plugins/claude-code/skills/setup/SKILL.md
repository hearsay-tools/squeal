---
name: setup
description: Use when the user asks to set Squeal up in this repository, or to upgrade or change its setup (/squeal:setup in Claude Code, $squeal:setup in Codex). Runs squeal setup's plan, asks its questions, applies the answers and shows the diff.
---

# Squeal setup

You author the setup: `squeal setup` gives the facts and wires the harnesses; you ask the user what only they can decide, write `squeal.config.json` and verify it.

Find the CLI. Claude Code: `squeal` on the Bash tool's PATH, else `"${CLAUDE_PLUGIN_ROOT}/bin/squeal"`. Codex: `node --disable-warning=ExperimentalWarning "<plugin root>/dist/cli/squeal.mjs"`, the plugin root being the directory that holds `skills/setup/`. Antigravity: the command the SQUEAL messages name, else that same bundle in its plugin root. Below, `squeal` means that command.

## Steps

1. **Inspect.** Run `squeal setup --plan --json`. Read `../squeal/references/policy.md` for every key. Then read each `vitest.config.*`, Jest and pytest config, `package.json` scripts, linter configs, test helpers (does a suite test a real build output, or build a temp fixture of its own?), Dockerfiles and Compose files (`docker compose config --images`, `WORKDIR`, `COPY` inputs, `depends_on`, DB bootstraps), CI workflows (`remote.setup`, `requires.commands`, `shared.ref`, and gates Squeal does not run: type-check, stylelint, ruff/black, migrations, build), `AGENTS.md`, `CLAUDE.md`. Done when you can name each suite, its runner, cost and needs.
2. **Ask** only real judgment calls, not again what the user said ("take the defaults"):
   - harnesses: `--harness claude-code`, `--harness codex`, `--harness antigravity`;
   - slow, E2E or build-output suites: a `checks` group with `at: "manual"` or `"stop"`, `slow.include`, or `vitest.exclude` / `vitest.excludeProjects`; show the evidence;
   - pytest, Jest and container suites: prune 0-file Jest configs; a container runs once the user allows it in `~/.config/squeal/containers.json` and its image is built; name DB/build bootstraps;
   - lint (`oxlint`, `eslint`), coverage, complexity;
   - instruction files: edit their verification text in place, or write the managed block; when `squealMentions` names a line, show it. Preserve every check Squeal does not run as a manual or CI command, and qualify a container suite not yet allowed;
   - warm-up (step 5), launcher (step 6).

   Show each gap with its fix: `runners.vitestBelowRoot`, `runners.nodeTestLeftOut`, `runners.pytestOverlaps`, `runners.jestNotes`, text `--plan`'s `not run:` and `run twice:` lines. With `AskUserQuestion`, at most 4 questions a round, recommendation first. Without it (`claude -p`, `codex exec`, Codex), print numbered choices, say the user can reply or say "defaults", and end the turn without writing anything.
3. **Apply.** `squeal setup --yes --no-warmup --block none --slow none --harness <chosen>`, one `--harness` per choice (`--harness none` for none), `--no-trust` when the user declines Codex trust, `--gate <id>=reword` to reword a gate line. Write `squeal.config.json`, creating or replacing it: only the keys that differ from their defaults, never a dump of defaults. A file the suite's bootstrap rewrites each run never goes in `inputs`; name it in `runtimeFiles`. Apply the agreed instruction-file edit.
4. **Verify.** Run `squeal setup --check` and `squeal checks`; fix what they report and rerun. A new untracked `squeal.config.json` makes `--check` exit 1 only for `squeal.config.json is not tracked by git`: then check `config.problems` is empty and no other `Outdated:` line remains. Without a daemon neither counts what `inputs` or `coverage.exclude` globs match: check them, and every other authored glob (`lint.include`, `checks`, `complexity.exclude`, `remote.*`), with `git ls-files -- ':(glob)<pattern>'`. Then a live smoke test: `squeal start`, `squeal status`, one test file per runner and project, `squeal lint` or `squeal run <group> --wait 60000` when configured; report unallowed containers, missing images and runner or lint errors honestly, not clean from `--check` alone; `squeal stop` if you started it. Show `git status --short`, `git diff --stat` and each instruction file's diff. Never commit or stage. Done when all run clean, or you said what still fails and why.
5. **Warm up**, if chosen: `squeal warmup` runs every test file once so other worktrees reuse results. Here it runs on this session's daemon, which exits 3 s after the last session ends; give Claude Code's Bash tool a 600000 ms timeout, poll in Codex. From a terminal it runs on its own daemon.
6. **The launcher**, if wanted: copy `<plugin root>/bin/squeal-launcher` to `${SQUEAL_BIN_DIR:-$HOME/.local/bin}/squeal` (`mkdir -p`, `cp`, `chmod 755`). A file there without the line `# squeal-launcher format` is not Squeal's: leave it, say so. Off the PATH, give `export PATH="$HOME/.local/bin:$PATH"`. Done when `squeal --version` runs.
