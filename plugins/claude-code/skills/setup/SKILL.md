---
name: setup
description: Use when the user asks to set Squeal up in this repository, or to upgrade or change its setup (/squeal:setup in Claude Code, $squeal:setup in Codex). Runs squeal setup's plan, asks its questions, applies the answers and shows the diff.
---

# Squeal setup

You author the setup: `squeal setup` gives the facts and wires the harnesses; you ask the user what only they can decide, write `squeal.config.json` and verify it.

Find the CLI. Claude Code: `squeal` on the Bash tool's PATH, else `"${CLAUDE_PLUGIN_ROOT}/bin/squeal"`. Codex: `node --disable-warning=ExperimentalWarning "<plugin root>/dist/cli/squeal.mjs"`, the plugin root being the directory that holds `skills/setup/`. Antigravity: the command the SQUEAL messages name, else that same bundle in its plugin root. Below, `squeal` means that command.

## Steps

1. **Inspect.** Run `squeal setup --plan --json`: harnesses, runners, test files, lint tools, instruction files, `squealMentions`, gate lines. Read `../squeal/references/policy.md` for every config key. Then read the repository: each `vitest.config.*` and workspace config, `package.json` scripts, linter configs, the test and E2E helpers (does a suite test a real build output, or build a temp fixture of its own?), CI workflows (clues for `remote.setup`, `requires.commands`, `shared.ref`), `AGENTS.md` and `CLAUDE.md`. Done when you can name each suite, its runner, its cost and what it needs to run.
2. **Ask** only the real judgment calls, and not again what the user already said ("take the defaults"):
   - harnesses: `--harness claude-code`, `--harness codex`, `--harness antigravity`;
   - slow, E2E or build-output suites: a `checks` group with `at: "manual"` or `"stop"` and `limits`, or `slow.include`, or `vitest.exclude` / `vitest.excludeProjects` for tests of a build output Squeal never produces; show the evidence;
   - lint (`oxlint`, `eslint`), coverage and complexity preferences;
   - instruction files: update their existing verification instructions in place, or write the managed block; when `squealMentions` names a line, show it, since a block would repeat it;
   - warm-up (step 5) and the launcher (step 6).

   Show each gap with its fix: the JSON's `runners.vitestBelowRoot`, `runners.nodeTestLeftOut`, `runners.pytestOverlaps` and `runners.jestNotes`, text `--plan`'s `not run:` and `run twice:` lines. With `AskUserQuestion`, ask at most 4 questions a round, your recommendation first and marked so. Without it (`claude -p`, `codex exec`, Codex), print a short summary and numbered choices, say the user can reply with answers or "defaults", and end the turn without writing anything. Done when every call has an answer.
3. **Apply.** Wire the harnesses: `squeal setup --yes --no-warmup --block none --slow none --harness <chosen>`, one `--harness` per choice (`--harness none` when none), `--no-trust` when the user declines Codex trust, `--gate <id>=reword` for a gate line the user wants reworded. Then write `squeal.config.json` yourself, creating or replacing it: only the keys that differ from their defaults, never a dump of defaults. A file the suite's own bootstrap rewrites on each run (an environment descriptor, a PID file) never goes in `inputs`; name it in `runtimeFiles` (`{ "project", "tests", "paths" }`). Apply the agreed `AGENTS.md` or `CLAUDE.md` edit. Done when the command exited 0 and the files hold what the user agreed.
4. **Verify.** Run `squeal setup --check` and `squeal checks`. Fix each config problem or glob that selects no file they report, and run them again. A new untracked `squeal.config.json` makes `--check` exit 1 only for `squeal.config.json is not tracked by git`: then check `config.problems` is empty and no other `Outdated:` line remains. Without a daemon neither counts what `inputs` or `coverage.exclude` globs match: check them with `git ls-files`. Show `git status --short`, `git diff --stat` and each instruction file's diff. Never commit or stage. Done when both run clean, or you said what still fails and why.
5. **Warm up**, when the user chose it: `squeal warmup` runs every test file once, so other worktrees reuse the results. Here it runs on this session's daemon, which exits 3 s after the last session ends; in Claude Code give the Bash tool a 600000 ms timeout, in Codex poll the command. Say that `squeal warmup` from a terminal runs it on a daemon of its own. Done when it printed its verdict, or the user has that command.
6. **The launcher**, when the user wants `squeal` in a terminal: copy `<plugin root>/bin/squeal-launcher` to `${SQUEAL_BIN_DIR:-$HOME/.local/bin}/squeal` with `mkdir -p`, `cp` and `chmod 755`. A file already there without the line `# squeal-launcher format` is not Squeal's: leave it and say so. When that directory is not on the PATH, give the profile line `export PATH="$HOME/.local/bin:$PATH"`. Done when `squeal --version` runs from that path, or the user declined.
