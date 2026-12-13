# Open rows: Feature 006: model evals

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/006-model-evals.md`.

## Feature 006: model evals

Spec: `specifications/006-model-evals/spec.md`, approved 2026-10-11 by the human; the original order was to be ready before 005, which resumed on the human's go 2026-10-12; sections D1 to D8; no Opus in the baseline; briefs under `specifications/006-model-evals/tasks/`. A recurring baseline of how models use Squeal, run with every `/quality` scan and when the human asks, on Sonnet and Sol only; no release waits for it (the human, 2026-10-19, D7 amended; before then, at every hub release). Built from 005-06's prototype (`specifications/005-agent-adoption/research/probes/model-evals/`). First trend point: 005-07 (Squeal 0.1.101, effort `medium`). Shipped 2026-10-13 (`status.md`, `lessons.md`).

| Task | Status | Scope | Done when |
|---|---|---|---|
| 006-96 the retry reference texts follow 011-67's load retry clause | planned (coordinator 2026-10-23; from 011-67's notes) | `test/evals/retry-texts.ts` `INHERITED` is a hand-written registration for the reference sessions; its `CALENDAR` scenario (load `2.40`) now differs from Squeal's real line, which since 011-67 names `squeal retry <file> --reason load` after `no retry asked at these inputs`. The scenario measures whether the agent asks a load retry, and the text now names it. | The references match the real formatter, or 006 records why they need not; the measure of the `CALENDAR` scenario is re-judged, since the text now names the retry it scores. |
| 006-102 the `noskill` arm hides the Codex runtime's skill too, or is labelled "no catalog entry" | proposed (coordinator 6e3bce1c, 2026-11-01, from review `reviews/006-100.md` N1; authorizes nothing until the human approves) | Since 006-100 a Codex cell retains the pin's runtime with its `skills/`; `evals/variants/noskill.json` removes only the adapter's bridge, and SessionStart's `skillLine` still names the runtime's `SKILL.md`, so the arm measures removal of catalog discovery, not of Squeal's instructions. The adapter's `REQUIRED_ENTRIES` rejects a runtime without the skill, so deleting it is not enough. Either relabel the arm or build an instruction-free arm and test the context the model receives; any change to the arm follows D6's conditions-fingerprint rule. Not used by the atomic tier or the p0 baseline | the arm's name and D8 say what it removes; a test reads the context a Codex `noskill` session receives |
| 006-103 the run's pin check comes before paid judge calibration | proposed (coordinator 6e3bce1c, 2026-11-01, from review `reviews/006-100.md` N2; authorizes nothing until the human approves) | `evals/bin/run-baseline.mjs` checks every pin's CLI (`MissingPinCli`, exit 2) after `ensureCalibrated` and fixture installs, so a baseline on a broken pin can spend a calibration (about $1.85 for both judges on 2026-11-01) before it stops. Move pin build and the CLI check before calibration, keep calibration before every subject cell; make the check a function a test can call | a test shows a missing pin CLI stops before any calibration call or fixture install |

### Wave 19: configuration discovery (2026-12-13)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 006-104 diagnose missing checks without editing | running | D11, `tasks/wave-19.md`: three opt-in discovery cases in the isolated cell runner. | Verify pinned fixture states and distinct diagnosis, remedy and edit outcomes on Claude Code and Codex references, without adding baseline sessions. |
