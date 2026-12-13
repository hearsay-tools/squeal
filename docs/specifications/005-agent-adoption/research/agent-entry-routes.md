# Agent entry routes (005-166)

Researcher, 2026-12-13, 09:29 to 10:20 UTC. I walked the public site cold with only the three questions, using `curl` for text retrieval and Claude Code's WebFetch for the ordinary HTML route. I wrote down my answers before reading any implementation. Then I checked them against the Squeal source at tag `squeal--v0.1.809`, the installed skills (Claude Code plugin 0.1.809, Codex runtime 0.1.809) and `hearsay-tools/web` at `3f75319` (`apps/squeal`). The live site matched `3f75319`: `agent-quickstart.md` was byte-identical to `src/lib/agent-quickstart.ts`, and `cookbook.md` differed only in the absolute-link rewrite. Nothing was installed and no downloaded script was run. No agent subject sessions ran, because the brief forbids additional agents. The only isolated trial is one CLI probe (Q2d).

## Answers

| # | Question | Answer |
|---|---|---|
| 1 | What can an agent find within two clicks of the home page? | All four topics, but only two of them from a link on the home page itself. Lint and the cookbook appear nowhere on the home page. |
| 2a | Onboarding in Codex without `squeal` on PATH | Not covered on the site before setup. The hint it gives ("the launcher path from the SQUEAL message") cannot apply, because no message appears in a repository without Squeal. |
| 2b | Onboarding with only Pi | It works with `--harness none` and the generic CLI steps. The site never says that `squeal` is not on Pi's PATH. |
| 2c | Which actions need consent? | Installing, a Node switch, Codex hook trust, containers, repository policy and instruction-file edits are covered. Remote pools are not. |
| 2d | Diagnosing a missing check | Yes: the cookbook, `squeal checks` and `config.problems`. The site's version caveat is stale. |
| 2e | Verifying one project's tests without claiming more | Yes: a named-path wait, where a directory selects the tests under it, or a group run. There is no project-name selector. |
| 2f | Dead ends, unsafe advice, mismatches, fetch failures | 9 found. Ranked below. |

## Route walked before any implementation was read

Clicks from `https://squeal.hearsay.tools/`. All pages returned 200 to curl.

- **Text route.** Home → `/llms.txt` (1) → `/cookbook.md` (2) gives the lint recipe, the missing-check checklist and "Verify a fix without claiming too much". Home → `/agent-quickstart.md` (1), section 4, gives the evidence rules. Only these two pages, plus the alias `/docs/getting-started/agent-quick-start.md`, exist as Markdown. A guessed `<page>.md` such as `/docs/reference/cli.md` returns 404 with an HTML body labelled `text/markdown`.
- **HTML route.** Asked to pick links for the four topics, WebFetch picked:
  - `/docs/guides/runners/` for the slow suite: correct, the slow-tier section, 1 click;
  - `/docs/guides/remote-execution/` for remote: 1 click;
  - `/docs/reference/cli/` for evidence: 1 click;
  - the configuration reference for lint, which it called "a guess". The page that answers is `/docs/guides/check-groups#lint-groups` or the cookbook, 2 clicks through `/docs/` or `llms.txt`.
- **Fetch failure.** The `Python-urllib/3.12` user agent gets 403 on every page, including `llms.txt`, `agent-quickstart.md` and the HTML pages. curl, an empty user agent, `node`, `GPTBot/1.0` and ClaudeBot all got 200. `verified by experiment`, 2026-12-13. The advice for this case ("identify the client with a descriptive User-Agent… If the site returns 403, use the installed skill's references/policy.md") appears only on the HTML Agent Quick Start page, which returns the same 403 to that client.

## Findings per question

**Q2a, Codex without PATH.**
- `agent-quickstart.md`:6 says: "Under Codex, use the launcher path from the SQUEAL message if `squeal` is not on PATH. Check that launcher before deciding to reinstall." Before setup there is no SQUEAL message. Codex `sessionStart` calls `startSession`, which returns `null` unless the repository has a store or a `squeal.config.json` (`src/harness/shared/session.ts:50`, `usesSqueal` in `src/harness/shared/context.ts:47`). `read in source code`, 0.1.809.
- The cold path therefore reaches step 1.3, which prints "squeal not on PATH", and then step 2, reinstall. The only other fallback is in step 2.3: `"$HOME/.local/bin/squeal"`. `install.sh` always writes that file (`copy_launcher`, install.sh:474). `read in source code`.
- The installed Codex skills (`plugins/codex/skills/{setup,squeal}/SKILL.md`) give the full route the site omits: the SessionStart skill line, else `<CODEX_HOME>/plugins/data/squeal-hearsay/runtime/current.json` → `versions/<v>/`, else the plugin's `seed/`, then `node --disable-warning=ExperimentalWarning "<runtime>/dist/cli/squeal.mjs"`. `read in source code`. That route is useful only once the plugin's skills have loaded, which needs a new session after the install.

**Q2b, Pi only.**
- The site says to use `--harness none` (quickstart 3.2 and 3.3), that there is no setup skill, and to use `/reload` (Quick Start, "Using Pi or OpenCode only?").
- The source agrees. `squeal setup` accepts `claude-code|codex|antigravity|none` (`src/cli/setup/command.ts:13`), and `plugins/pi/skills/` holds only `squeal`. `read in source code`.
- Gap: the Pi skill begins "Under Pi `squeal` is not on the PATH…" (`PI_SKILL_NOTE`, `src/harness/pi/build.ts:39`). The site says this for Codex only.

**Q2c, consent.**
- The site asks first for:
  - the installer (quickstart 2.1);
  - a Node switch (1.1);
  - Codex hook trust ("Installation alone does not grant consent. Include `--no-trust` unless trust was approved, even when following the setup skill", step 3);
  - containers (3.2);
  - repository policy and machine settings (cookbook line 18).
- Disagreement:
  - The installed runtime setup skill (`plugins/codex-runtime/skills/setup/SKILL.md`, step 3) passes `--no-trust` only "when the user declines Codex trust". Its list of questions has no trust question.
  - With `--yes` and no `--no-trust`, setup's own default is to trust: `yes(…"Have Codex trust them (once per user)?", true)`, `src/cli/setup/questions.ts:158-164`. `read in source code`.
  - The site is the safer of the two. A reader following the skill alone grants trust without asking.
- Not covered: the remote page (1 click from home) explains `~/.config/squeal/pools.json`, `agent37` and `proxmox` with no line about asking first. Two facts make that consent material:
  - Squeal "syncs tracked and non-ignored files to the remote" (remote page).
  - Agent37 instances bill for compute until they sleep and for disk until the worktree is removed (`src/core/runner-host/remote/providers/agent37/index.ts:42-50`). `read in source code`.

**Q2d, missing check.**
- The cookbook's "Why isn't my check running?" covers rejected entries, lint off, manual triggers and the wrong runner. The installed squeal skill, step 1, says the same.
- `verified by experiment`, 0.1.809 bundled CLI, isolated `HOME`, throwaway repository with a lint group and a `"runner": "jest"` group:
  - `squeal checks` exits 0. It prints `"checks[1].runner" must be one of "vitest", "nodeTest", "pytest"; group "jestgrp" is left out`, and for the lint group `Runs: never: lint is off (lint.enabled in squeal.config.json)`.
  - `squeal setup --check --json` exits 1 with the same text in `config.problems` and `outdated`.
  - It wrote no file under the isolated `HOME`.
- The cookbook's warning "Squeal 0.1.807 can omit a rejected entry and even say 'no checks key'" is outdated. 0.1.808 fixed it (commit `fb3ff1ba24`, 005-164). `docs-contract.json` still says `"version": "0.1.807"`.

**Q2e, one project without overclaiming.**
- The site's rules match `squeal status --help` at 0.1.809 (`verified by experiment`):
  - `squeal status --wait 60000 <path>`: a folder selects "the listed test files under it". Exit 0, 1 or 3.
  - A pathless wait can exit 0 on a timeout.
  - A `--check` focus pass exits 3.
- No flag selects a Vitest project by name. A project is selected through its directory, or a `checks` group with `project` and `squeal run <group> --wait 60000`. The site says the same.

## Ranked repairs

1. **Codex/Pi CLI before setup** (dead end, both harnesses). In `agent-quickstart.md`, replace the SQUEAL-message hint with the order the installed skills use:
   - `~/.local/bin/squeal` if `install.sh` ran;
   - else Codex `$CODEX_HOME/plugins/data/squeal-hearsay/runtime/current.json` → `versions/<v>/dist/cli/squeal.mjs` run with `node --disable-warning=ExperimentalWarning`;
   - else Pi's package root `dist/cli/squeal.mjs`.

   Make step 1.3 check that launcher before it prints "not on PATH". Sources: web `src/lib/agent-quickstart.ts`; product `plugins/codex/skills/*/SKILL.md`, `PI_SKILL_NOTE`.
2. **Consent for remote pools** (unsafe by omission). Add an "ask before writing `pools.json`" line to the remote page and to `policy.md`'s pools section. It should name what is sent and that Agent37 and Proxmox create machines.
3. **One trust default** (site vs installed skill). Have the runtime setup skill ask trust as its own question and pass `--no-trust` unless it is approved, as the site says. Product file: `plugins/codex-runtime/skills/setup/SKILL.md`, step 2 and 3.
4. **Fetch failure advice where the failing client can read it.** Move the User-Agent and 403 note into `llms.txt` and the top of `agent-quickstart.md`. Make `_headers` stop labelling 404 bodies `text/markdown`. The cause is the `/*.md` rule in `public/_headers`.
5. **Stale version claims.** Drop or update "Squeal 0.1.807 can omit…" in `cookbook.md`, and regenerate `docs-contract.json` at the current release.
6. **Home page route to the cookbook.** Add a "Diagnose a missing check / find a setting" link on the home page. Lint and the cookbook are 2 clicks away today, and the HTML agent guessed wrong.
7. **Small mismatches.**
   - `harnesses.mdx` Codex says "On first use in a worktree, trust the hooks". The source and Quick Start say once per user.
   - The remote page's provider list omits `"local"`, which its own example uses.
   - Installed `policy.md` (0.1.809) says Agent37 makes "an instance per worktree". The source (`agent37/index.ts:42`, spec 026 D16) and the site say it is shared by the worktrees of one repository.

## Open questions

- Whether a default Codex sandbox lets an agent run `curl … | sh` or write `~/.local/bin` and `~/.codex` is not determined. The brief names no Codex sandbox documentation, and no subject session ran.
- Whether WebFetch's small-model summaries lose rules the raw Markdown carries. Here they did not: a verbatim-quote prompt over `agent-quickstart.md` returned every consent and evidence rule. That is one fetch, not a measurement.
- A trial with isolated agents (Claude Code `claude-sonnet-5-5`, Codex default, Pi) on a cold repository would confirm repairs 1 and 3. None was run here, by the brief.

## Sources

- Site, fetched 2026-12-13: `https://squeal.hearsay.tools/`, `/llms.txt`, `/agent-quickstart.md`, `/cookbook.md`, `/docs-contract.json`, `/docs/`, `/docs/getting-started/{installation,quick-start,agent-quick-start}/`, `/docs/guides/{runners,check-groups,remote-execution,harnesses,cookbook}/`, `/docs/reference/{cli,configuration}/`, `/robots.txt`.
- `hearsay-tools/web` `3f75319`: `apps/squeal/src/lib/agent-quickstart.ts`, `src/content/docs/docs/guides/{cookbook.md,harnesses.mdx,remote-execution.mdx}`, `src/content/docs/docs/getting-started/{quick-start,agent-quick-start}.mdx`, `public/_headers`, `src/pages/llms.txt.ts`.
- Squeal `squeal--v0.1.809`: `src/harness/shared/{session,context}.ts`, `src/harness/codex/{handlers,command}.ts`, `src/harness/pi/build.ts`, `src/cli/setup/{command,questions}.ts`, `src/core/types/check-groups.ts`, `src/core/runner-host/remote/providers/agent37/index.ts`, `install.sh`, `plugins/{codex,codex-runtime,pi}/skills/`. Installed skill copy: Claude Code plugin cache `squeal/0.1.809/skills/squeal/`.
- How to reproduce the probe: in a fresh `git init` repository with `squeal.config.json` = `{"checks":[{"name":"style","lint":true,"at":"commit"},{"name":"jestgrp","runner":"jest","tests":["test/**"],"at":"manual"}]}`, run `env -i PATH=… HOME=<tmp> XDG_*=<tmp> node plugins/claude-code/dist/cli/squeal.mjs checks`, then `… setup --check --json`.
