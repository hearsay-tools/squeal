# Wave 39: git-ignored local build inputs run here (row 026-107, #308)

Decided by the human on 2026-12-05 (task c9ec54cf, card option "B. Run them here"). Contract: `spec.md` D8.5 (new), with D8.3, 021 D10/D11.3 and rows 026-24, 026-38, 026-40 as context. Evidence: `research/issue-308.md` and its probe `research/probes/issue-308/`.

Common rules: do not edit `docs/board*`, `spec.md`, `status.md`, `package.json`, `install.sh` or `plugins/*/dist/`. Do not run `pnpm run build`. Do not run a full suite: run the touched test files with `pnpm exec vitest run <paths>` (with a `timeout 900` prefix), `pnpm run lint`, `pnpm run typecheck`, then `squeal status --wait 60000 <changed paths>`, and report pending or unknown checks as they are. TDD: failing test first. End with the decisions the spec did not settle and every exported name you added or changed.

## W1: row 026-107

- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** a test file refused today because its proof names a git-ignored path that exists here and is not synced runs here, on the local bytes, under both `whenLost` values. Its siblings keep their remote result. `remote.ignoredInputs: "refuse"` keeps today's refusal, with a status that names the path and the ways out.
- **Starting seam:** `src/core/runner-host/remote/lane.ts`. `next()` and `settled()` (about lines 760 to 810) collect `tally.ignoredFiles`. Find where `settled()`'s `{ partial, refused, files }` outcome is turned into a report, and run the ignored-input files (not the `remoteOnly` and not the `stayed` ones) through `runHere` there. Then join that local report with the remote partial. A first edit to try: split `tally.ignoredFiles` into ignored-only and remote-only before `settled()` builds `files`. Message text goes in `lane-proof.ts` (`ignoredReason` and `unsyncableReason`). The setting goes in `src/core/types/policy.ts` and `src/core/daemon/policy-remote.ts`, next to `alwaysLocal`, wired through `daemon-lane.ts`'s options as `alwaysLocal` is. If a config schema or `docs/` config reference lists `alwaysLocal`, add the new key there.
- **Owns:** those files, plus `test/runner-host/remote/lane*.test.ts` and new test files beside them.
- **Leave alone:** the gh-343 row 026-108 (coordinator 7e70c1ae) also edits `lane.ts` (machine loss and recovery). Keep this row's `lane.ts` diff inside the proof and outcome code, and stay out of `down`, `connect`, `cutShort`, reconnect and `machine-share.ts`. Also leave `src/core/scheduler/` and `lane-compare.ts` alone: git-ignored config and setup files stay refused.
- **Done when** these are tests in `lane.test.ts` or a new `lane-ignored-inputs.test.ts` built on `lane-fixture.ts`; the issue-308 probe's eight cases are a template:
  1. A declared closure input `packages/cezar/dist/hsq.js` (ignored, present here) and an observed input `packages/cezar/web/dist/index.html`, each under `not-run` and `local`, in both background and group lanes. The dependent file runs here exactly once with a real PASS or FAIL. The clean sibling's remote result is kept. Nothing is sent a second time.
  2. A changed ignored file after a local PASS makes that result stale, never current.
  3. A file reading a remote-only input (026-38) or a tree that stayed different (026-40) is still refused under `not-run`.
  4. Under `"refuse"`, nothing runs here under `not-run`. The status names the path and lists the four ways out from D8.5.
  5. A named wait (`squeal run` or `status --wait` over the dependent file) returns the local result.
  6. One status line per run, not one per file. A run that went here is noted in status or log, not pushed as a transition.
- Run `test/runner-host/remote/` lane tests and `test/harness/work-per-call.test.ts` if you touch a hook path.
