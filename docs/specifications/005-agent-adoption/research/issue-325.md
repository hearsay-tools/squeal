# #325: release automation gap

Recommendation: retain #325 as a proposed release-tooling task under 005 D3, preserving process 6a and 018 D20's release rules.

**Verdict: partially reproduced.** The missing release entry point is verified by a cheap filesystem probe. An actual incomplete release, including the historical 0.1.377 missing-assets incident, was **not reproduced**. No release, build, packaging or test command ran; no tag, remote or hub was changed. This documentation grants no implementation or release approval; existing holds stand.

## Questions and answers

All current-source findings below examine commit `0885bd20a637c8e0fb0fea14a8c4eac074030cdb`, Squeal source version **0.1.669**, on 2026-11-28. Installed Squeal was **0.1.668**, distinct from the examined source.

| Question | Answer and evidence tag |
| --- | --- |
| Does the requested release entry point exist? | **verified by experiment**, 0.1.669: `package.json` has no `scripts.release`; `scripts/release.ts` does not exist. |
| Is packaging already available? | **verified by experiment**, 0.1.669: `package:codex-runtime` names an existing script. **read in source code**, same commit: that script packages an exact commit and writes upload instructions; it does not publish. |
| Which rules constrain the proposal? | **read in official docs**, same commit: 005 D3 and its status amendments define release-pinned installation and separate Codex runtime distribution; process 6a defines publishing and its prerequisites; 018 D20.1 governs compatible moving tags and exact version tags. |
| Was the reported missing-assets incident reproduced? | No. **read in source code**, historical commit `c2122ecbe71e9504b3565636a064854f921b8291`: its commit message and process amendment record 0.1.377 shipping only `install.sh`, leaving Codex on 0.1.374. This is historical documentary evidence, not a live release experiment. |

## Probe and provenance

Initial load check: `cat /proc/loadavg` returned `7.82 3.98 3.02 24/1896 1220543`; `getconf _NPROCESSORS_ONLN` returned `16`. Load was below CPU count. The probe checked load again before reading the entry points:

```sh
node --input-type=module <<'NODE'
import { readFileSync, existsSync } from 'node:fs';
import { loadavg, cpus } from 'node:os';
const load = loadavg()[0];
const cpuCount = cpus().length;
console.log(JSON.stringify({ checkedAt: new Date().toISOString(), node: process.version, load1: load, cpuCount }));
if (load > cpuCount) {
  console.log('SKIPPED: one-minute load exceeds CPU count');
  process.exit(0);
}
const pkg = JSON.parse(readFileSync('package.json', 'utf8'));
console.log(JSON.stringify({ version: pkg.version, releaseScript: pkg.scripts.release ?? null, releaseEntryExists: existsSync('scripts/release.ts'), codexPackageScript: pkg.scripts['package:codex-runtime'], codexPackageEntryExists: existsSync('scripts/package-codex-runtime.ts') }, null, 2));
NODE
```

Output, exit 0:

```json
{"checkedAt":"2026-11-28T22:18:48.219Z","node":"v26.13.0","load1":7.27,"cpuCount":16}
{
  "version": "0.1.669",
  "releaseScript": null,
  "releaseEntryExists": false,
  "codexPackageScript": "tsx scripts/package-codex-runtime.ts",
  "codexPackageEntryExists": true
}
```

`git rev-parse HEAD` returned the source commit above. `~/.codex/plugins/data/squeal-hearsay/bin/squeal --version` returned `0.1.668`, with a notice naming Claude Code and Codex 0.1.668 and Antigravity 0.1.665. `gh issue view 325 --json title,body,url,state` read the open issue. `git show c2122ecbe7 -- docs/process.md` read the historical incident. `git diff --quiet HEAD -- package.json scripts/package-codex-runtime.ts install.sh docs/process.md docs/specifications/005-agent-adoption/spec.md docs/specifications/005-agent-adoption/status.md docs/specifications/018-ci-and-shared-results/spec.md docs/specifications/018-ci-and-shared-results/status.md` exited 0: these examined files match the recorded commit.

## Applicable contracts

**read in official docs**, source commit above:

- [005 spec D3](../spec.md#d3-install-and-setup), opening amendment of 2026-10-27: Codex uses a fixed adapter and separate managed runtime; runtime updates preserve active sessions' pins. The `install.sh` paragraph requires release-pinned distribution. [005 status](../status.md), entries 2026-10-09 (installer decision), 2026-10-14 (0.1.168 installer release), and 2026-10-27 (Codex packaging superseded by 002 D7–D9), record the decisions. Automation must respect the amended distribution contract.
- [Process, loop step 6a](../../../process.md#the-loop-for-a-feature): reviewed main commit, exact-commit green full-suite CI, build with no drift, pre-tag key-format check, plugin tag, both hub entries' ref and SHA, hub validation, latest GitHub release, tagged installer, and both runtime assets. Uploads must not use `--clobber`. Peer release coordination and release issue closure also remain part of the process. Its named three assets are `install.sh`, `squeal-codex-runtime.json.gz` and `squeal-codex-runtime.json`.
- [018 D20.1](../../018-ci-and-shared-results/spec.md#d20-a-ci-setup-that-follows-squeals-releases): all three release tags identify the release commit; `v0` follows compatible CI interfaces only. A breaking interface begins `v1` and leaves `v0` on its last compatible release. Plain `v<version>` tags support Dependabot. [018 status](../../018-ci-and-shared-results/status.md), 2026-11-11 approval and wave-13 integration entries, record these decisions.

**read in source code**, same commit: [`scripts/package-codex-runtime.ts`](../../../../scripts/package-codex-runtime.ts), header and `uploadNotes`, already separate exact-commit packaging from publication. [`package.json`](../../../../package.json) exposes that helper only. This supports the issue's orchestration gap; it does not establish a defect in the packager.

## Decision and limits

**inferred**, from the evidence above: release orchestration fits a proposed tooling change that preserves existing gates. #316's installer build synchronization overlaps the proposed installer-version check but does not supply the missing release orchestration. The human must approve scope before implementation, including the partial-release recovery and dry-run contract. Nothing here establishes that a proposed implementation is idempotent or fails closed.

Not determined: current or historical remote asset completeness, practical release permissions, interruption recovery, or an end-to-end release result. Those require separately authorized release validation; no remote asset query or external publishing experiment was needed for this triage.

Sources: [issue #325](https://github.com/hearsay-tools/squeal/issues/325); [historical process amendment c2122ecbe7](https://github.com/hearsay-tools/squeal/commit/c2122ecbe71e9504b3565636a064854f921b8291); linked source paths at the recorded commit. No test result is claimed.
