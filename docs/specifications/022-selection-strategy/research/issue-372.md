# Issue 372: executed browser modules versus the safe closure

2026-12-11. Recommendation: consider a separate browser-evidence research decision while retaining safe closure selection and the existing held decisions.

## Verdict and scope

**Verified by experiment, Squeal 0.1.795:** both reported source paths select
129 browser specs and keep zero, all with reason `closure`. This is a replay
of the stateless selection symptom, not evidence that any particular spec
executes either module. No browser, test suite, dependency install or daemon
was started by the probe. No product implementation is proposed here.

| Question | Answer and evidence |
| --- | --- |
| Does the reported CI selection reproduce? | **Verified by experiment:** yes, both paths give 129 selected / 0 kept, with `full: false`; compact output in [results.json](probes/issue-372/results.json). |
| Why is every browser spec affected? | **Read in source code:** the historical Squawk config explicitly declares `packages/web/src/**` for every `packages/web/e2e/*.e2e.ts`. Squeal selects a changed closure member before reporting declared-input reasons. |
| Does the current loaded-module mechanism establish browser execution? | **Read in source code / inferred:** it reads the Vitest worker's evaluated-module map. This project's Node specs drive external Chrome. That worker map does not establish which modules Chrome executed. No browser-side measurement was made. |
| Is persisted executed-module narrowing already authorized? | **Read in source code (repository specifications):** no. 022 D3 stopped list storage, D4 removed its estimate, and D5 closed narrowing on 2026-11-21. The new advisory signal needs its own human decision. |

## Versions, commands and reproduction

Documentation/source checkout: `9793c268d6013ea4d95e16ec305bc04c18ecdb96`.
Runtime command: `~/.codex/plugins/data/squeal-hearsay/bin/squeal --version`
returned **0.1.795**. Its diagnostic separately named Claude Code 0.1.796 and
Codex/Antigravity 0.1.795; this session's command remained 0.1.795.
The inspected release tag `squeal--v0.1.795` is
`18599ed1887bdf4d339b5ba1de15e0a358a5e9d6`.

**Verified by experiment (environment check):** `cat /proc/loadavg` returned
`11.61 13.86 9.57 12/2332 1984824`; `getconf _NPROCESSORS_ONLN` returned `16`.
Immediately before replay the same commands returned
`10.50 12.99 9.72 3/2100 2021555` and `16`. The one-minute load was below the
CPU count both times. The probe was a small Git-only operation, not a browser
environment or performance run; no boat.dev or lab VM work was needed.

The issue was read with:

```sh
gh issue view 372 --repo hearsay-tools/squeal --json title,body,comments,url,createdAt,updatedAt
git -C ~/projects/cezar rev-parse --verify ff9fe58ad573a529e348ce4994ce26e10bbf118e
git -C ~/projects/cezar rev-parse --verify refs/squeal/ff9fe58ad573a529e348ce4994ce26e10bbf118e
git -C ~/projects/cezar ls-tree refs/squeal/ff9fe58ad573a529e348ce4994ce26e10bbf118e
python3 docs/specifications/022-selection-strategy/research/probes/issue-372/replay.py
```

The historical export ref resolves to `414ae3a190c15e42d43e47f73412d2d2d7bdbacb`;
its `squeal-results.json.gz` blob is `74349f574165ee3a8c8e9bf39e42f112f94c5e34`
(9,782,453 bytes, checked with `git cat-file -s`). The fixture borrows existing
Git objects without copying or changing the source checkout. Each child of
`ff9fe58ad573a529e348ce4994ce26e10bbf118e` appends one comment to one path.
For each child, the script executes:

```sh
~/.codex/plugins/data/squeal-hearsay/bin/squeal ci select \
  --base ff9fe58ad573a529e348ce4994ce26e10bbf118e --to <probe-commit> \
  --target-node 26.13.0 --target-platform linux --target-arch x64 --format json
```

`26.13.0` is the historical `.node-version`. Both commands exited 0.

| Changed path | Probe commit | Browser selected / kept | Reason counts | Whole-plan CLI summary |
| --- | --- | --- | --- | --- |
| `packages/web/src/routes/new-task.tsx` | `a5045177fc2c7c053ab07eab34c83e92ba058295` | 129 / 0 | `closure`: 129 | 178 selected, 2169 kept |
| `packages/web/src/routes/task-thread/task-menu.tsx` | `48cff861aae5acb9837ecab8ecfae66fb6dd94f7` | 129 / 0 | `closure`: 129 | 190 selected, 2157 kept |

The probe preserves the reported base, export, version and changed paths;
the issue does not supply its original edit contents. A comment-only change
suffices to reproduce selection. `squeal status <path>`, the reported empty
`squeal run browser <path>` match, and the linked Squawk regression remain
**reporter-only**, not independently reproduced here.

## Source findings and decision boundaries

1. **Read in source code, Squawk `ff9fe58ad`:** `squeal.config.json`, lines
   301–327, maps every browser spec to broad declared inputs, including all
   web source at line 310. `packages/web/e2e/vitest.config.ts` sets
   `environment: 'node'` and describes specs shelling out to agent-browser
   and real Chrome. **Inferred:** treating this case solely as unnecessary
   static imports would miss the deliberately broad declared-input rule.

2. **Read in source code, Squeal 0.1.795:**
   `src/core/ci/select-keep.ts`, `notKept`, reports `closure` for a changed
   closure member before it checks declared inputs. This matches 018 D37's
   keep-versus-select rule. 013 V3 defines the transform closure; V6 separately
   defines setup/config/environment inputs. Neither describes a per-browser
   executed-module map. D38 plans shards, D39 removes only proven-kept specs,
   and D40 carries passing evidence across PR pushes; none grants executed
   browser code the authority to remove safe inputs.

3. **Read in source code, Squeal 0.1.795:**
   `src/core/code/coverage/provider.mjs`, `loadedFiles`, reads
   `globalThis.__vitest_worker__.evaluatedModules.idToModuleMap`.
   `src/core/ci/parts.ts`, `PartFile.loaded`, carries worker module paths;
   `src/core/ci/export-report.ts`, `partsReport`, unions these through
   `withLoaded` and removes the separate list from its returned report.
   The provider and these selection/export paths were checked against the
   release tag; the examined provider, selection, union and report files
   have no diff from the documentation checkout. **Inferred:** this mechanism
   cannot by itself answer which app modules external Chrome executed.

4. **Read in source code (repository specifications), checkout above:**
   022 D1 permits isolated, completed Vitest-worker lists with coverage;
   D2 only adds missing inputs to keys. D3's dated decision is “Stop storing,
   keep keys”; D4's estimate is removed and D5 is closed. Its non-goals reject
   Kody-style removal of other inputs, CI lists as narrowing authority,
   recording with coverage off, and per-test/function/line selection.
   018 D8 still permits provider data in CI parts, which is not the same as
   persisting a browser execution signal in exports. 022's `status.md`,
   2026-11-21 entries, records the storage/lock cost and the human decision.

## Recommendation and open questions

**Inferred:** #372 establishes a real coarse-selection symptom and requests
new advisory evidence. Keep the existing default selection. Ask the human
whether to authorize research into per-test-file served-browser evidence and
its storage/export contract. Do not reopen 022 D5 or remove declared inputs
through this triage. No implementation shape is selected.

Not determined, because no browser instrumentation experiment ran: whether
the served build can attribute executed modules reliably to each spec,
what attribution misses, and its cost. Module presence, module execution,
and evidence that a spec is safe to skip remain distinct claims.

Sources: [issue #372](https://github.com/hearsay-tools/squeal/issues/372);
[Squawk config at the reported base](https://github.com/hearsay-tools/squawk/blob/ff9fe58ad573a529e348ce4994ce26e10bbf118e/squeal.config.json#L301);
022 `spec.md` D1–D5/non-goals and `status.md`; 013 `spec.md` V3/V6;
018 `spec.md` D8/D37–D40; source functions named above;
[replay script](probes/issue-372/replay.py) and [probe notes](probes/issue-372/README.md).
