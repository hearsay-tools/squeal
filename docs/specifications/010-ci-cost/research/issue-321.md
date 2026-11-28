# Issue 321: CI complexity and file-size enforcement

Date: 2026-11-28. Issue: [#321](https://github.com/hearsay-tools/squeal/issues/321).
Owner: spec 010 (repository CI adoption); spec 020 D1, D2 and D6 own the
changed-function `squeal code --base` gate. Spec 015 D1 and D7 supply complexity
policy and distinguish background reporting from blocking.

## Verdict

The missing enforcement is reproduced by source inspection at `origin/main`
`e95f5a358e99b798a76b96318d84ee68fed14bc3`, Squeal **0.1.668**. A cheap
line-count probe confirms existing oversized source files. No failing CI fixture
was submitted, and no full repository `squeal code` or test suite was run.
The issue's 72 high-complexity functions were not independently recounted; this
session's Squeal notification reported 72 functions over 20 at revision 2.

Host load before probes: one-minute **2.19**, five-minute 2.53, fifteen-minute
2.22; **16** online CPUs. The one-minute load was below the CPU count. These
read-only probes took seconds and required no quiet host or heavy execution.

## Findings

| Question | Evidence and answer |
| --- | --- |
| Does repository CI run the documented changed-function gate? | **read in source code**, 0.1.668: `.github/workflows/ci.yml` runs tests, lint, typecheck, build/drift and version checks, but never invokes `squeal code --base`. It already triggers for `cand/**` pushes and pull requests (010 D1). `README.md` describes the separate gate, its base-policy pinning, CC threshold 20, CRAP threshold 30, and timeout. |
| Does a checked-in file-length ratchet exist? | **read in source code**, 0.1.668: no such CI step or package script exists. A search of `scripts`, `test`, `.github`, `package.json` and `biome.json` found no ratchet, max-lines rule or relevant 300-line assertion. `biome.json` uses its recommended preset and explicit unrelated rules, with no explicit complexity or file-length limit. This establishes absent repository wiring; it does not claim every Biome preset rule was experimentally tested. |
| Are existing source files over 300 lines? | **verified by experiment**, 0.1.668: the tracked-blob probe counted **1,457 nonbinary `src/` files**, of which **197** exceed 300 physical lines. Examples: `src/core/scheduler/scheduler.ts` 1,980; `src/core/daemon/daemon.ts` 1,942; `src/core/types/status.ts` 1,674. Counts include all nonbinary file extensions and exclude two WASM blobs; they differ from the issue's earlier 189 of 1,430. |
| Is 300 already a hard policy ceiling? | **read in source code**, 0.1.668: `docs/styleguide.md` says “A file over ~300 lines is a signal to split.” A mandatory 300-line ratchet strengthens that guidance and needs the human's decision. |
| Does enabling background complexity enforce this in CI? | **read in source code**, 0.1.668: `squeal.config.json` enables complexity counting; 015 D7 makes code checks nonblocking by default. Enabling counting does not add a workflow gate. |

## Exact commands

Run from the repository root, using the fetched `origin/main`:

```sh
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
git rev-parse origin/main
"$HOME"/.codex/plugins/data/squeal-hearsay/bin/squeal --version
git show origin/main:package.json
git show origin/main:.github/workflows/ci.yml
git show origin/main:biome.json
git show origin/main:squeal.config.json
git grep -n -E 'ratchet|maxLines|line.{0,12}300|300.{0,12}line' origin/main -- scripts test .github package.json biome.json
python3 docs/specifications/010-ci-cost/research/probes/issue-321/count-lines.py
```

The grep produced only unrelated timeout/deadline assertions. The probe uses
`git ls-tree` and `git cat-file --batch` to read blobs without changing the tree.
Its source and throwaway README are under `research/probes/issue-321/`.

## Recommendation and open decision

Approve repository adoption only after deciding whether ~300 lines becomes a
hard new-file/growth limit, what files and line-count convention it covers, and
how the base ref and gate's existing coverage/CRAP behavior fit candidate CI.
Do not infer approval for a legacy rewrite or for changing product gate semantics.
Keep existing holds. Related #318 concerns splitting existing large modules;
its scope excludes the enforcement ratchet, so it is related rather than duplicate.

Sources: `docs/specifications/010-ci-cost/spec.md` D1–D4;
`docs/specifications/015-coverage-complexity/spec.md` D1/D7;
`docs/specifications/020-quality-gate/spec.md` D1/D2/D6 (gate owner);
`docs/styleguide.md`; `README.md` “squeal code --base”; the fetched files above.
