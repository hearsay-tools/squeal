# Issue 327: stale orchestration instructions

2026-11-28. Recommendation: approve a bounded prose correction, preserving human holds and task-specific model decisions until their retirement is established.

## Scope and versions

Documentation-only triage of [#327](https://github.com/hearsay-tools/squeal/issues/327). Examined `origin/main` and HEAD at `0885bd20a637c8e0fb0fea14a8c4eac074030cdb`, Squeal package **0.1.669**, installed Squeal runtime **0.1.668**, Node **v26.13.0**, and installed `@hearsay-tools/squawk` **0.19.0-dev.8731** (`gitHead` `0e790c79c4bb3ee22f43f7ea1965c303c2e6d008`). Findings tagged below use these versions. No product changes, tests, builds, messages, worker resumptions or CLI state changes were requested by the probes.

Before CLI probes, `cat /proc/loadavg` returned `7.89 3.86 2.97 5/1947 1218402`; `getconf _NPROCESSORS_ONLN` returned `16`. The one-minute load was below the CPU count, so the bounded help/version/invalid-operation probes ran on this host. No heavy work was needed.

## Questions and verdicts

| Question | Answer and evidence |
| --- | --- |
| Does the documented worker operation still work? | **Reproduced, verified by experiment.** `hsq worker send` exits 1 with `unknown operation 'send'`. Both role skills still prescribe it, including their `.agents` mirrors. |
| Are `cez` and `--backend` obsolete? | **Partly reproduced, verified by experiment.** `cez --version` warns that the name is deprecated. Worker help still lists `--backend` as an alias of `--runner`; it is dated spelling, not a demonstrated execution failure. |
| Is the draft-PR requirement contradictory? | **Confirmed, read in source code.** The styleguide requires one draft PR per issue, while process steps 5–6 use reviewed `cand/<version>` branches and direct docs landings; `CLAUDE.md` explicitly says no PR is needed for CI. |
| Has the October model override expired? | **Not determined.** Its text is task-specific and says “until changed,” not a dated expiry. Age alone does not establish that the human revoked it. |
| Does the bundle warning describe CI fully? | **Incomplete, read in source code.** CI checks four harness `dist` trees, the Codex runtime, fixed Codex plugin and launcher copies, plus untracked plugin files. The Claude-only statement is true but omits those other checks. |

## Findings

**1. Distinct replacements have distinct meanings.** `read in source code`: `.claude/skills/worker/SKILL.md:29` uses the removed operation for a question to a parent; `.claude/skills/coordinator/SKILL.md:38` uses it with `--resume` for unfinished owned work. The same lines exist under `.agents/skills/`. `verified by experiment`: current help advertises `hsq message request <task-id> "<text>" --id <UUID>` and `hsq worker resume <worker-id> "<instruction>" --id <UUID>`. These are the issue's proposed replacements. Only syntax/help was verified; actual parent/worker delivery was not exercised. Retain `docs/agent-messages.md:38–42`'s restrictions: human-input channels cannot contact agents, messages cannot grant approval or remove a human hold, and owned-worker commands remain distinct from peer coordination.

**2. Renaming the executable will remove only one warning source.** `verified by experiment`: `cez --version` prints `[cez] 'cez' is deprecated; use 'hsq' instead.` Both executable names also printed an `[hsq] Legacy environment names are set: … Use the matching HSQ_* names. CEZ_HOME remains supported.` warning in this session. No environment values were inspected. Thus changing prose to `hsq` does not by itself guarantee warning-free sessions. The issue's “36 of 50” historical frequency was not independently measured. `read in source code`: the active examples in `CLAUDE.md:13–15`, `docs/agent-messages.md`, the coordinator skill and `docs/board.md:145` use old names. Replace executable/flag examples consistently without widening this row into harness-environment migration.

**3. Preserve authority while resolving the PR conflict.** `read in source code`: `docs/styleguide.md:34` says “One issue, one branch, one draft PR.” Its opening also says agents propose changes to the human-owned file through PRs. `docs/process.md` steps 5–6 instead define candidate review before product landing, with docs landing directly; `CLAUDE.md:17` agrees. `inferred`: align ordinary work instructions with that candidate flow, while explicitly deciding the styleguide's separate human-ownership/proposal wording. Removing a contradictory draft-PR default must not remove candidate review or grant permission to edit human-owned policy.

**4. The temporary model override is scoped, not proven expired.** `read in source code`: `docs/board.md:143` names “coordinator a1964cc6 / stable Codex plugin,” says “use OpenAI models for new workers until changed,” preserves three already-running Claude workers, and ends “for this task.” `005-agent-adoption/status.md:167` records that coordinator's stable-Codex approval; neither that record nor the standing-model paragraph proves revocation. `inferred`: ask the approving human to retire/archive this specific exception, or retain its explicit task scope. Do not delete broader holds, change model defaults, or treat peer replies as human approval during the cleanup.

**5. Prefer the authoritative bundle check over a new partial inventory.** `read in source code`: `.github/workflows/ci.yml:121` and `:166` run:

```sh
git diff --exit-code -- plugins/claude-code/dist plugins/pi/dist plugins/opencode/dist plugins/antigravity/dist plugins/codex-runtime plugins/codex plugins/*/bin
```

The adjacent step rejects untracked plugin output. `inferred`: point repository verification prose at those checks, or enumerate their whole scope. Do not run a build merely to confirm markdown disagreement.

## Probe record

Commands below used the installed PATH executables unless a path is shown. Output excerpts retain the decision-bearing lines; all `hsq`/`cez` invocations also emitted the legacy-environment warning described above.

| Exact command | Observed output |
| --- | --- |
| `node --version` | `v26.13.0` |
| `hsq --version` | `0.19.0-dev.8731` |
| `cez --version` | `[cez] 'cez' is deprecated; use 'hsq' instead.`; `0.19.0-dev.8731` |
| `hsq worker send` | Exit **1**; `{"code":"invalid_input","error":"unknown operation 'send'"}` |
| `hsq worker --help` | `--runner <name> claude \| codex \| opencode \| pi \| omp \| antigravity.`; `--backend <name> Alias of --runner.` |
| `hsq worker resume --help` | `hsq worker resume <worker-id> "<instruction>" --id <UUID> [--model <model>] [--effort <level>]` |
| `hsq message request --help` | `hsq message request <task-id> "<text>" --id <UUID> [--timeout-seconds <1-7200>]` |
| `~/.codex/plugins/data/squeal-hearsay/bin/squeal --version` | Exit **0**; runtime `0.1.668`; diagnostic names Claude Code/Codex `0.1.668`, Antigravity `0.1.665`. |

## Recommendation and remaining decisions

Owner: 005 D4–D6 (instruction surfaces and wording), with 010 D6's landing/CI process related. Approve one prose-only correction covering active instructions and mirrored role skills; retain historical research evidence as evidence rather than rewriting quoted commands. The human must settle retirement of the task-specific override and the human-owned styleguide wording. No implementation is authorized by this finding. Delivery semantics and historical warning counts remain untested.

Sources: [issue 327](https://github.com/hearsay-tools/squeal/issues/327); [examined Squeal revision](https://github.com/hearsay-tools/squeal/tree/0885bd20a637c8e0fb0fea14a8c4eac074030cdb); repository paths and lines above; `005-agent-adoption/spec.md` D4–D6 and `status.md`; installed package `~/.nvm/versions/node/v26.13.0/lib/node_modules/@hearsay-tools/squawk/package.json`; installed CLI help/version/error probes above.
