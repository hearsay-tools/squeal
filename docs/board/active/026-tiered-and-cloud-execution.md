# Open rows: Feature 026: tiered local checks and cloud sandboxes

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/026-tiered-and-cloud-execution.md`.

## Feature 026: tiered local checks and cloud sandboxes

Spec folder `specifications/026-tiered-and-cloud-execution/` (stage: approved, human 2026-11-24: Track 1 local slim/tiered checks + Track 2 provider-agnostic remote execution targeting Agent37 EU `vm`; D2 2-min default settled; D5 pending human pick). Coordinator `2960bce7`.

### Waves 1 to 7 (`specifications/026-tiered-and-cloud-execution/spec.md`, `tasks/wave-1.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-q1 unify file lock (`machines-store.ts` + `tree-host.ts`) | proposed (`/quality` scan `8880743e` on `68f81651d..1e6877453`, 2026-11-24; awaits human approval) | Subtract ~100–220 src lines + merge lock tests: move local `machines-store.ts` onto `daemon/lock.ts` (`withFileLock`), extract shared lock helper for remote `tree-host.ts` | Single local lock + shared remote lock helper; lock tests pass |
| 026-q2 remove unused `withDaemonRemoteLane` / `remoteLaneOf` / `sleepsRemote` | proposed (`/quality` scan `8880743e`, 2026-11-24; awaits human approval) | Port `daemon-lane.test.ts` and `daemon-lane-sleep.test.ts` to `createDaemonRemote` + `vitestOver`, delete ~45 unused lines in `remote/daemon-lane.ts` | Dead exports removed; tests cover production wiring |
| 026-q4 reuse `runInGroup` in `remote/providers/hook.ts` | proposed (`/quality` scan `8880743e`, 2026-11-24; awaits human approval) | Move `runInGroup` from `lint/provider/oxlint/spawn.ts` to a shared process module and reuse in `remote/providers/hook.ts` (~55 lines saved) | Both callers share one group spawner; hook + oxlint tests pass |
| 026-q5 share `nodeTestStart` / `pytestStart` from `process-host.ts` | proposed (`/quality` scan `8880743e`, 2026-11-24; awaits human approval) | Export start-option builders from `runner-host/process-host.ts` and drop duplicate copies (`NO_VITEST_POLICY`, etc.) in `daemon/{node-test,pytest}-runners.ts` (~35 lines saved) | Single builder per runner; daemon runner tests pass |

### Wave 15: the remote cluster (gh-304, gh-303, gh-300, gh-289; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-15.md`; coordinator c507f083)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-42 an intent-to-add file whose name begins with a space reaches the remote index | proposed (from `reviews/0.1.662-r2.md` N2, coordinator c507f083, 2026-11-27; awaits the human) | `agent37/git-index.ts` `intentToAdd` reads `git ls-files --debug`, which prints a leading-space name unquoted; the parser takes it as stat data, so that entry is not transferred. The freshness hash sees the difference, so the remote stays not current (no false current result) and each check tries the sync again. | A `git add -N " leading.txt"` reaches the remote index as intent-to-add; the staged diffs match; an unchanged index makes no SSH call. |

### Wave 27: a closed set of reasons for "not run" (card 2 of `specifications/011-core/research/architecture-review-2026-11-30.md`; design `specifications/026-tiered-and-cloud-execution/research/not-run-reasons.md`; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-27.md`; coordinator b5be8b17)

| Task | Status | Scope | Done when |
|---|---|---|---|

### Wave 38: execution pools rename (`pools.json`, `squeal pools`, `remote.allowed: false` with `local` pools; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-38.md`; coordinator 12115aff)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-102 `pools.json` loader (fallback `remote.json`), `remote.allowed: false` honoring `local` pools, prune/summary wording | running (worker `910372ee`, claude opus high, 2026-12-04; approved by the human 2026-12-04, task `12115aff`; spec 026 D30.1, D30.3) | `settings.ts` loads `pools.json` first and falls back to `remote.json` (problem note when both exist; never falls back if `pools.json` exists and fails); `daemon-lane.ts` and `pool-router.ts` honor `local` pools and `maxLeases` under `remote.allowed: false` while skipping remote pools as forbidden; `prune.ts` names `pools.json`; `summary.ts` writes `squeal pools sleep` and parses both `pools` and `remote` | Unit and router tests prove `pools.json` primary, `remote.json` fallback, both-exist note, unreadable `pools.json` no-fallback, `remote.allowed: false` honoring `local` cap and skipping remote pools without slot/connect, remote-only stack uncapped and deadlock-free, and `nextCheckOf` parsing both old and new sleep wording |
| 026-103 `squeal pools` CLI, hidden deprecated `squeal remote` alias, and CLI wording | running (worker `916f483d`, claude opus medium, 2026-12-04; approved by the human 2026-12-04, task `12115aff`; spec 026 D30.2) | `main.ts` exposes `squeal pools list\|sleep\|prune` in `HELP` and `COMMANDS` with hidden `remote` alias (`HELP_OF.remote = "pools"`); `remote.ts` exports `poolsCommand`, `remoteAliasCommand`, `REMOTE_DEPRECATED` (stderr notice unless `--json`); `remote-list.ts` and `remote-outage-text.ts` name `pools.json` and `squeal pools` | CLI tests cover `squeal pools list\|sleep\|prune`, `squeal remote` alias deprecation notice (text vs `--json`), `squeal remote --help`, and updated wording across list, prune, sleep, outage, retry, and commit-force-check tests |
| 026-104 docs and skill policy reference for `pools.json`, `squeal pools` and `remote.allowed: false` | running (worker `f1467677`, claude opus medium, 2026-12-04; approved by the human 2026-12-04, task `12115aff`; spec 026 D30.4) | Update all four identical `policy.md` copies (remote.allowed row + Pools and remote runs / Proxy / Proxmox sections only; leave containers/jest/pytest/coverage sections untouched for peer Wave 41), Spec 029 `spec.md`, Spec 021 `spec.md` D9 cross-reference, and `skill-pools.test.ts` + `skill-remote-defaults.test.ts` | Four `policy.md` copies byte-identical; `skill-pools.test.ts`, `skill-remote-defaults.test.ts`, `skill.test.ts`, `policy.test.ts`, `pnpm run check:board` and `pnpm run check:private` pass |
