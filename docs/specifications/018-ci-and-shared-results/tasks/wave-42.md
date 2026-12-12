# Wave 42: `ci record` and `ci export` say when a part is withheld whole (row 018-110)

Use `/worker`. The human approved this row on 2026-12-12 (coordinator ee5e5c6c): "Approve as proposed (Recommended)". Say it only: D8's rule, that a process naming another recording withholds every path of its part, stays as it is. It is a correctness fix under spec 032's TypeScript maintenance mode.

Read first:
- `research/ci-export-uncertified.md`, all of it, and its fixture and `run.sh` in `research/probes/ci-export-uncertified/`.
- Spec 018 D8, D9, D31 and D33.1.
- `src/runners/ci-runtime/children.cjs` (`foreign`, `withhold`), `src/runners/ci-runtime/evidence.cjs` (`withhold`), `src/core/ci/inputs.ts` (`readRecorded`), `src/core/ci/export.ts` and `src/cli/ci-export.ts` (the left-out lines), `src/cli/ci.ts` (`finishAll`, what `ci record` prints).

Hard rules:
- No repository path hardcoded in Squeal code or defaults.
- No credential read, printed or written.
- Never `npm install` or `npm ci`; this repository uses pnpm.
- Run tests directly under `timeout 600` with `--maxWorkers=2`; leave no vitest process running.
- No local full suite. Never `pnpm run build`.
- Never commit absolute home paths (write `~`).
- Read the host load (`cat /proc/loadavg`) before a heavy run; hold above 12.

Selection, export, carry-forward and proof stay runner-agnostic. Never weaken what an existing test checks.

Spec 032 freezes the key inputs, `KEY_FORMAT_VERSION`, the store schemas and encodings and the runner-host protocol; `test/contracts/` must pass unchanged. Check first whether the part (`ci record`'s output) is covered by `test/contracts/`. If carrying the reason needs a part field the contracts cover, stop and report before writing it: the coordinator needs a rust-parity row from coordinator 4398b747 first. Prefer carrying the reason in what the part already holds if that is sound.

## Row `018-110`

- Every whole-part withhold records its cause: a child or Worker naming another recording (`SQUEAL_CI_RECORD` different), a child started without the hooks, or any other `withhold(null)` path you find. Record the test file when the process knows it (Vitest's current file, node:test's current file); otherwise say it is unknown.
- `ci record` prints one line when its part is withheld whole: the cause, and the test file or files when known. Nothing new when no part is withheld. Agent-facing text: plain, short, says what the user can do (run that test outside the recorded command); see `docs/styleguide.md` on command output.
- `ci export` counts those files under their own reason and names it, instead of "inputs here are not what their shard read". The other reasons are unchanged.
- Tests: the fixture's two cases as a test (`a.test.ts` alone prints nothing new and exports; with `b.test.ts` the line names `b.test.ts` and the export gives the reason for both files); a Worker case; node:test if its hook entry differs. Each new test fails without the change.
- Propose wording for spec 018 D8 and D9 in your notes; do not edit `spec.md` or `status.md`.

## Finish

- Commit on your branch with the trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Notes in `tasks/018-110-notes.md`: the mechanism, the exact output lines, tests on Node 26 and the 22.19 floor (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`), and whether `test/contracts/` or `test/keys/key-format.test.ts` needed anything.
- Use `squeal status --wait 60000 <changed paths>` and say what it reported. A change on a hook path: run `test/harness/work-per-call.test.ts` too.
- Do not edit `docs/board/`. Ask your parent before any frozen-surface change or product decision.
