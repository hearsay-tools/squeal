# Issue 320: local candidate verification and package-manager guard

Recommend a bounded spec 010 tooling row, subject to human approval of gate
ordering and changes to human-owned process instructions. No implementation
is authorized by this research.

## Environment and verdict

2026-11-28; origin/main `3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee`;
source Squeal 0.1.668. Installed CLI reports 0.1.668 (Claude Code/Codex
plugins 0.1.668, Antigravity 0.1.665). Intake load 2.49 and probe load 4.30
(one-minute average), 16 CPUs. The load guard allowed lightweight probes.

**Partially reproduced:** both proposed verification commands fail because
scripts are absent. Manifest and source inspection confirm the missing
preinstall hook and the split local/CI gate. An actual npm/yarn install was
not reproduced, because this triage must not reinstall or mutate the project;
absence of a hook alone does not prove every package manager accepts an install.
No build, tests, install, CI dispatch or product edit was performed.

## Questions and findings

| Question | Answer and evidence |
|---|---|
| Are the proposed commands present? | **verified by experiment**, 0.1.668: `pnpm run check:bundles` and `pnpm run verify:candidate` each exit 1 with `ERR_PNPM_NO_SCRIPT`. Probe manifest output reports both absent. |
| Does the manifest enforce pnpm through preinstall? | **read in source code**, 0.1.668: `package.json` pins `pnpm@12.15.0` but has no `preinstall`. Actual npm/yarn behaviour is not determined; no install was run. |
| Is bundle validation CI-only? | **read in source code**, 0.1.668: `.github/workflows/ci.yml:121,125,166,168` runs inline tracked bundle diff and plugin status checks. There is no matching package script. Extracting the check must preserve both checks and their path coverage. |
| Does the local list cover every requested guard? | **read in source code**, 0.1.668: `docs/process.md` shared-host coordinator gate and coordinator skill section 6 list lint/typecheck/build/version plus key-format and version-sensitive tests; neither lists private, unit-isolation, ci-shard or install-sh. `CLAUDE.md` gives broader verification rules rather than the same seven-step list. The issue overstates identical duplication across all three files. |
| Does CI already validate these areas? | **read in source code**, 0.1.668: `private-guard.yml:37,39` runs `check:private`; CI's full test shards cover the test files. `test/ci-shard.test.ts` names 010 D5; `test/cli/install-sh.test.ts` names 005 D3. Adding local parity does not replace full-suite CI or candidate review. |

## Exact commands and observed results

```sh
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
git rev-parse origin/main
git show origin/main:package.json
python docs/specifications/010-ci-cost/research/probes/issue-320/probe.py
/home/agent/.codex/plugins/data/squeal-hearsay/bin/squeal --version
rg -n 'git diff|git status|check:private|unit-isolation|ci-shard|install-sh|lint|typecheck|build' .github/workflows/ci.yml
rg -n 'lint|typecheck|key-format|version-sensitive|pnpm|check:private|unit-isolation|ci-shard|install-sh' CLAUDE.md docs/process.md .claude/skills/coordinator/SKILL.md
rg -n 'check:private|unit-isolation|ci-shard|install-sh' .github/workflows test/unit-isolation.test.ts test/ci-shard.test.ts test/cli/install-sh.test.ts
```

The Python probe prints revision/version, current load and CPU count, then:

```text
check:bundles present: False
verify:candidate present: False
preinstall present: False
pnpm run check:bundles: ERR_PNPM_NO_SCRIPT; exit 1
pnpm run verify:candidate: ERR_PNPM_NO_SCRIPT; exit 1
```

## Scope and decisions still needed

Owner: spec 010 D4/D5 (guard coverage), D6 (local/CI process) and D13
(one runnable owner for local/CI checks). Related installer coverage is 005 D3.
D12 owns intake only. Existing holds stand.

**Inferred**, from the current coordinator sequence: a single command must
account for the bundle commit occurring after build and before version-sensitive
verification. A literal build-then-diff chain can reject an expected new bundle
before its commit; the human should approve how the command fits that sequence.
The preinstall guard must apply only to this contributor repository and preserve
Squeal's npm support in users' projects. Whether lifecycle bypass options are
acceptable is a policy question, not settled by this probe. The proposed guard
cannot yet be claimed to reject npm or yarn.

Sources: [issue 320](https://github.com/hearsay-tools/squeal/issues/320),
`package.json`, `.github/workflows/ci.yml`, `.github/workflows/private-guard.yml`,
`CLAUDE.md`, `docs/process.md`, `.claude/skills/coordinator/SKILL.md`,
`test/ci-shard.test.ts`, `test/cli/install-sh.test.ts`, and the throwaway probe
under `research/probes/issue-320/`. Source claims above refer to the stated SHA.
