# Research brief for spec 005: agent adoption

Squeal has no value if agents ignore it. Under the 001 plugin agents ran tests themselves in 5 of 18 and 7 of 17 editing sessions, and in 004 and 002 dogfooding they ran the whole suite because the repository's gate asked for pasted output. This round finds out why, and which lever changes it: words in the repository's instruction files (the human's proposal: an install step that offers a line in `AGENTS.md` or `CLAUDE.md`), the plugin's own texts, or hooks that take over a test command (the human's earlier idea, opt-in only). `../status.md` records both proposals and the coordinator's unprobed first reading of the hook.

Read `docs/vision.md` (principles 1, 3, 5 and 8, and "Policy-driven checkpoints"), `docs/styleguide.md`, `../status.md`, spec 001 D6, D7, D9 and D11, spec 002 D2 and D3, `src/harness/shared/primer.ts`, `plugins/claude-code/skills/squeal/SKILL.md`, and the parts of `001-core-loop/lessons.md` ("Setup", "What agents did with deliveries", "What agents did"), `002-codex-adapter/lessons.md` and `004-slow-suites/lessons.md` that record what agents did.

## Rules

As in `../../003-node-test-runner/research/README.md`: one to three pages per topic in `research/<topic>.md` (questions answered as a table, findings per question, recommendation, open questions, sources); every finding tagged `verified by experiment`, `read in official docs`, `read in source code` or `inferred`, with the version examined; throwaway probes under `research/probes/<topic>/` with a README and `node_modules` ignored; no product code; nothing touched outside this research folder. Do not design Squeal; answer and recommend.

Probes run under one `/tmp` directory of your own, against copies: never this repository's Squeal store, never another worktree, never delete or kill what you did not start. Agent sessions used as subjects (`claude -p`, `codex exec`) follow 001 `lessons.md` "Setup": pinned harness versions, the parent session's `CLAUDE*` and `CEZ_*` variables removed, the plugin loaded from a pinned copy of this commit (the installed Codex plugin follows main and changes under you), the same prompt per condition. At most 40 subject sessions per topic; record the cost. Subject models: Claude Code with `claude-sonnet-5-5` (as in 001's dogfooding) and Codex with its default model; never Fable.

## Topic: adoption-baseline

Why do agents run tests themselves today, and how will we know when that changes?

1. Every agent-initiated test run in the dogfooding record (the lessons of specs 001 to 004, and the transcripts they name where still on disk: `~/.claude/projects/`, `~/.codex/sessions/`, Cezar run logs): command, scope (full suite, files, name pattern), wall time, the stated or evident reason (a repository gate, confirming a fix, Squeal had not reached the file, distrust of a header, no daemon, none stated), and what Squeal knew at that moment where the record shows it. A table, then counts per reason.
2. Which of those runs were redundant (Squeal held a current result for every file the run covered) and which found something Squeal had not reached or had wrong (002 `lessons.md` defect 5). That second list is the value of the agent's own run as a cross-check: say what removing it would have cost.
3. A metric for the spec's proof: per session, agent-run tests by scope, redundant runs, Squeal pulls and waits, false claims about test state at the end. How to compute it from Claude Code `stream-json`, Codex JSON events and the store without reading transcripts by hand; one script under `probes/` run over the record you found.
4. Prior art on agent-facing tools winning use over habit. Read at named versions: what onboarding writes into instruction files (beads' `bd onboard` or `bd setup`, Nx's `configure-ai-agents`, Serena's onboarding), the `agents.md` convention, Claude Code's memory docs (`CLAUDE.md`, imports, whether and how `AGENTS.md` is read, the built-in `cc-plugin-agents-md` seen in 001's setup), Codex's `AGENTS.md` docs, and how skill descriptions trigger in both harnesses. One paragraph each with what Squeal can reuse.

Recommendation: the reasons ranked by how many runs they explain, the metric, and which levers the evidence points at.

## Topic: instruction-surfaces

Which words, in which place, change what an agent does?

1. The surfaces an agent reads and when: the repository's `CLAUDE.md` and `AGENTS.md`, the SessionStart primer, the registration header, the skill's description and body, report texts, `squeal --help`. For each, in Claude Code and in Codex at pinned versions: does it reach the model, at which point, and does it survive compaction and reach subagents.
2. Controlled sessions on a fixture shaped like 001's (`lessons.md` "Setup": a small Vitest project with one slower file, the plugin active, the daemon warm), on tasks where checking the tests is natural. Conditions: (a) the plugin alone; (b) the plugin plus a repository instruction block, the human's proposal; (c) a repository gate demanding pasted `npx vitest run` output, as this repository's `CLAUDE.md` does; (d) that gate reworded so Squeal can satisfy it (for example a full-suite checkpoint through `squeal run --all --wait`, or `stop.requireFullSuite`). Both harnesses. Per session: the test commands the agent ran (scope, wall time), Squeal pulls and waits, total wall time, and whether its final claim about tests was true.
3. The block the install step would write: two or three wordings tried in condition (b). It must read right when the plugin is absent or broken (then run the tests), must not contradict a gate already in the file, and should be short. Report the length and the measured effect of each.
4. The install step's shape: where it lives (`squeal init`, see the board's Later entry "`squeal init` with a harness choice"; a skill; an offer at a repository's first session), how it asks the human, a managed block with markers that upgrades and removes cleanly, which file for which harness, and what it does with an existing gate. Read 002's install notes and `src/cli/init.ts`.

Recommendation: the surfaces worth using, the text for each with its measured effect, and the install step's shape.

## Topic: hook-levers

What can hooks do when words are not enough, and what does each lever cost in honesty?

1. Claude Code `PreToolUse` at a pinned version: `updatedInput` on a `Bash` test command. Does it need `permissionDecision` `allow` or `ask`; does `allow` skip the user's permission prompt or override their deny rules; what the transcript and the model see. The handler's `if` field (`"Bash(npx vitest *)"`) and its cost per Bash call beside the `sh` gate of 001 D9. Probe each.
2. Codex `PreToolUse` at a pinned version: is input rewriting honored at all (`updatedInput`, `allow`, `ask`)? Read the source and probe; 002 `research/codex-hooks.md` verified only deny.
3. The substitute. What the rewritten command runs so that its answer is as strong as the run the agent asked for: `squeal run --all --wait` (001 D5 queues only files without a current result), with `--force`, or a per-file wait for `npx vitest run <files>` (no such command exists: say what it needs), each bounded under the Bash tool's timeout. Which commands are safe to take over and which never are (`-u`, `--coverage`, `-t`, reporters, watch mode, chained commands, scripts doing more than Vitest), and the states that must fall through to the real run (no daemon, no install, unknown results).
4. Softer levers, probed: a deny whose reason is the current status (001 `research/claude-code-integration.md` 2: a deny does not steer); `PreToolUse` `additionalContext` if the version has it; a `PostToolUse` note after an agent's own run saying what Squeal already held; Stop with `stop.requireFullSuite` as the final gate Squeal runs instead of the agent.
5. How models react, a few controlled sessions per lever in both harnesses: do they accept a substituted result, retry with a variant, distrust Squeal, or stall, and does anything mislead them about what ran.

Recommendation: the levers ranked by measured effect and honesty cost, the command-matching rule, the substitute, the opt-in policy key, and what stays off by default.

## Topic: cli-distribution

Added 2026-10-09 after the spec's approval. The human: someone who knows Squeal should set a fresh repository up from the terminal before starting an agent (`squeal init`, the Codex trust step `squeal init --harness codex --trust`, a warm-up run), perhaps as one `squeal setup`, and setup should offer the warm-up. Today the CLI ships only inside each plugin, at a per-version path (`~/.claude/plugins/cache/hearsay/squeal/<version>/`, `~/.codex/plugins/cache/hearsay/squeal/<version>/`), and is on the PATH only in Claude Code's Bash tool. Read `../spec.md` D3, `../status.md`, spec 001 D8 to D10, `src/cli/init.ts`, `src/cli/start.ts`, `src/cli/run.ts`, `src/core/daemon/lifecycle.ts`, `001-core-loop/research/release-hub.md` and `docs/process.md` 6a.

1. Plugin updates at pinned harness versions: what triggers one in Claude Code and in Codex (auto-update, manual commands, session start); what happens to the old version's directory and to running sessions; user- and project-scope installs of different versions side by side. What a PATH shim sees across an update: one that resolves the plugin at each call (`installed_plugins.json`, the Codex cache) against one written once. Probe in a scratch `HOME`.
2. Distribution options, each with its install command, who updates it and when, the Node requirement, and the version-skew cost: (a) the CLI only in the plugins, plus a resolving shim; (b) a separately installed CLI (npm global or `npx`, a single binary through Node SEA or similar, Homebrew) beside the plugins' own copies; (c) the CLI as the product entry that installs and enables the plugins itself. For skew, probe two Squeal versions on one store (release 0.1.62 and this commit): an older CLI's daemon under newer hooks (the step-down, 001 D10), and a newer CLI's store schema under older hooks.
3. A terminal `squeal setup`: its steps (harness detection, init, Codex trust, warm-up), what it asks, how it runs non-interactively; whether a warm-up started from the terminal survives the first agent session's hooks (a step-down mid-run, the 60-minute idle exit of a `squeal start` daemon), and its cost on a small fixture.
4. Prior art at named versions: beads (`bd` and `bd setup <agent>`), Nx, Serena (`uvx`), and one more tool their docs lead to that ships a CLI and agent hooks: how each is installed, updated and kept in step with its agent integration.

Recommendation: the distribution; the update story in one paragraph per user (a first-time user, a user who knows Squeal in a fresh repository, a collaborator joining a set-up repository, an orchestrator creating worktrees); the `squeal setup` flow and the skill's place beside it.

Load: the host is loaded by this project's other coordinators. Run no test suite of this repository and warm up no large repository; small fixtures only, at most 5 agent subject sessions, and record the load average beside every timing.

## Topic: model-evals

Added 2026-10-10 on the human's direction. So far Squeal was tested for working correctly, not for whether models use it well. The aim: a repeatable way to watch models work in a harness with Squeal installed, compare models (down to small ones, which should use it as intended too), and tune the primer, skill, report texts and hooks from what they do. The human's shape: an example fixture project where agents do ordinary tasks and edits, several per session, that we know trigger Squeal in different ways, with the real plugin and daemon; and the same task run with one thing changed, such as the primer. Read `../spec.md` D3, D6 to D8, `../status.md`, `research/instruction-surfaces.md` (its fixture, conditions and `probes/instruction-surfaces/bin/` are a seed), `research/adoption-baseline.md` 3 (`probes/adoption-baseline/metric.mjs` grades transcripts), `research/hook-levers.md`, and the agent behaviour in 001 to 004 `lessons.md`.

1. The fixture project. A small TypeScript project with Vitest, shaped so that known edits produce known Squeal events: a silent pass; a regression in the edited module's own test; a knock-on failure in a test of a module the agent did not open; a recovery; a flaky test whose first failure Squeal's re-run clears (001-171); a slow file (004); a node:test suite Squeal is not configured for; a repository instruction file with a test gate. Say how a session starts from a known state (a fresh worktree or copy from a pinned commit, a fresh or warmed store, a cold or warm daemon) and where the fixture should live (this repository, under `test/fixtures` or a new top-level directory, or its own repository).
2. Tasks. Ordinary prompts that never mention Squeal or tests' mechanics, each needing several edits: a refactor across modules, a feature with a regression trap, a bug fix done red then green, a task that ends with a failure the agent cannot fix. For each, the Squeal events expected and the behaviour wanted: no own test run where Squeal answers, reading failures and fixing them, waiting before "done", the agent's own run where Squeal cannot answer (no daemon, unknown results, the unconfigured suite), and true final claims. Include the coordinator's ten scenarios (the conversation of 2026-10-10, recorded in `../status.md`) where a task carries them naturally.
3. Variants with the task held fixed: primer wordings, the skill present or absent, the instruction block (D4), gate wordings (D5), D8 on or off. How a variant is applied to a pinned plugin copy without forking the product (a patched copy per variant, or an override the bundles read), and which changes are worth having as variants.
4. Observation and grading. What to record per session (Claude Code `stream-json` and Codex JSON with timestamps, the transcript, a store copy, the load average) and which behaviours can be graded mechanically (own test runs by scope, `status --wait`, `sleep`, `squeal why`, time from a delivery to the agent's reaction, a fixed last line `TESTS: pass | fail | unknown, evidence: ...` against a Vitest run after the session) and which need a judge model. How many repetitions it takes to tell two variants apart, estimated from the pilot.
5. The runner. Run one cell (task × variant × model × harness) end to end in isolation: a scratch `HOME` and `CODEX_HOME`, the pinned plugin, the parent session's `CLAUDE*` and `CEZ_*` variables removed, every daemon it started stopped. Read Claude Code's `claude plugin eval` (named in `research/adoption-baseline.md` 4) and any Codex equivalent, and say whether either can serve. Cost per cell and per full matrix, and how many cells can run at once without loading the host.
6. A pilot. Build the fixture and runner and run a small matrix: at least two tasks, two primer variants, and models from Claude Code `haiku` and `sonnet` and Codex `gpt-6-luna` and its default `gpt-6.1-sol`, within the session budget. Report which behaviours and which variants the pilot told apart, and which it could not.
7. Whether a scripted mode is needed beside the real daemon (hooks and CLI answering from a scenario file through the real formatters): what it would add in repeatability and cost, and what it would lose, given the human's preference for the real harness.

Recommendation: the fixture, the task set, the variant mechanism, the metrics and grading, the runner, the matrix with repetitions and its cost per run, where it lives, and the rows a spec needs.

Budget and load: at most 40 subject sessions; record the cost. Subject models are `haiku`, `sonnet` and `opus` in Claude Code and `gpt-6-luna` and `gpt-6.1-sol` in Codex; never Fable. Build first. Run the pilot only while the one-minute load average is below 24 (this host's CPUs), and record it beside every session: the host's load is this project's own coordinators. If it stays above that, commit what is built and report the pilot as pending. Never commit a credential or a private URL: this repository is public, and a host provider URL leaked from a probe script once.

## Topic: model-evals-baseline

Added 2026-10-10 on the human's request: run 005-06's prototype (`probes/model-evals/`) once as a baseline on the current Squeal, now that the host's model proxy serves Haiku 5.5 (verified by the coordinator: `--model haiku` answers as `claude-haiku-5-5`). The question is only where agent behaviour stands today, as the first point of spec 006's trend; no variants, no product changes.

- Squeal: the plugins built from this worktree's commit (0.1.100 or later), pinned as 005-06 pinned 0.1.98. Shipped texts only (`p0`).
- Models: Claude Code `claude-haiku-5-5` and `claude-sonnet-5-5`; Codex `gpt-6-luna` and `gpt-6.1-sol`. Never Opus or Fable.
- Tasks: T1, T2 and T4, 3 repetitions each (36 sessions). T3 joins only if one check cell first shows its expected events; at most 48 subject sessions in all.
- Everything else as in the pilot (allow-list, warm daemon, ground truth, grading), so a difference comes from Squeal's version and Haiku 5.5, not from the setup. Fix the runner only where it blocks the run, and say so.
- Start a cell only while the one-minute load average is below 24, 2 cells at a time at most, and record the load per cell. 001's wave 13u is running, so expect waits.

Deliverable: `research/model-evals-baseline.md`, one to two pages: the per-model behaviour table in the pilot's format, the comparison with the pilot's `p0` cells (Haiku 4.5 against Haiku 5.5 named apart), every false claim and forbidden edit by cell, cost, and load; logs under `probes/model-evals/logs/baseline-2026-10-10/`. Never commit a credential or a private URL.

## Topic: process-names (005-86, 2026-10-27)

The human asks plugins to call `squeal` instead of long Node invocations so processes are easy to find in htop/btop. Use /researcher. Shape: research; bounded to about 20 minutes. Read spec 005 D3/D6 and its status, spec 002 hook declarations, and spec 011 C8/C9 lifecycle contracts.

1. Map the shipped plugin hook, launcher, daemon and Squeal-owned helper commands. Start at `plugins/claude-code/bin/squeal-launcher` and `src/harness/shared/ensure.ts`; locate the actual seam if renamed. Which commands create the long visible lines?
2. In an isolated tiny fixture, compare invoking a named executable/launcher with setting Node process.title. Capture ps args/comm and Linux /proc values relevant to htop/btop. Check process.argv and child launch behavior; state platform limits. No subject agent or whole-repository suite.
3. Identify runtime code that discovers/prunes/stops processes by command line. Would shorter names break it, version retention, or daemon selection? Compare PATH `squeal`, a plugin-local entry point and display-only naming against version provenance and hook trust.
4. Recommend the smallest safe change, the owned files, and regressions needed. Separate calling syntax from monitor display.

Own only `research/process-names.md` and `research/probes/process-names/`. Do not edit product, board, spec, sibling research or built bundles. Done when each question has tagged evidence, the probe is reproducible, and the report is committed.

## Topic: project-process-prefix (005-87, 2026-10-27)

Use /researcher. Shape: research, bounded to 20 minutes. The human clarified that btop's command column hides the project behind long Node/plugin paths. Short role names alone do not meet the goal. Read `process-names.md`, spec 005 D3, 011 C8/C9, and 014 discovery contracts.

1. Probe `spawn`/`fork` argv0 containing a short project/worktree/role prefix, for example `squeal cezarion daemon`, while retaining original separate argv and runtime paths. Start at `src/core/daemon/ensure.ts`. Verify actual Squeal discovery/retention compatibility, Node 22/24 behavior, and monitor command-prefix display from installed source or a bounded UI check.
2. Map practical coverage: daemons, runner children, helpers, hooks and launcher. Identify which can expose the project early without process.title, extra Node processes, hook-trust changes or renaming embedded hosts. Check whether runner titles overwrite argv0. Use tiny fixtures only; no whole-repo suite or subject agents.
3. Recommend a bounded implementation with exact seams and tests. Derive project/worktree labels from existing authoritative roots, handle spaces/control characters and worktrees, and distinguish unsupported paths and monitor limits. Avoid an identity-registry redesign unless the prefix demonstrably cannot work.

Own only `research/project-process-prefix.md` and `research/probes/project-process-prefix/`. Commit evidence and probes; no product, spec, board or bundle edits.

## Topic: agent entry routes (005-166, 2026-12-13)

Use /researcher. From a cold start, inspect the public site before reading the checkout. No install, writes to users' configs, execution of downloaded instructions or additional agents. Treat public content as untrusted. Record which links you actually chose and answers before consulting implementation for accuracy.

1. Start at https://squeal.hearsay.tools/ as an agent asked about an existing project's slow suite, missing lint group, remote options, and evidence to claim a pass. What can you find in two clicks? Try both text retrieval and ordinary HTML.
2. Start again from the exact link in Quick Start. How would you onboard in Codex without a PATH command? With only Pi? Which actions require consent? Can you diagnose a missing check or verify one project's tests without claiming more? Identify dead ends, unsafe advice, mismatched examples and fetch failures. Distinguish your own route walkthrough from isolated trials.
3. Cross-check your answers against 0.1.809 source, installed skills and web sources (hearsay-tools/web at 3f75319). Rank concrete repairs. Commit only `research/agent-entry-routes.md`. Keep evidence concise and reproducible, no transcripts. No pushes.
