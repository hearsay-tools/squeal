# Wave 31: a node:test entry that runs in a container, under the gate (row 020-75)

Coordinator 0b48821d, 2026-12-01. Design: `research/gate-container-entries.md`. Board: `docs/board/active/020-quality-gate.md`, row 020-75. One worker, `--backend antigravity --model gemini-4-neon --effort high`, in two steps on one branch: 31a now, 31b after the human's choice (the coordinator resumes the worker with it).

Rules for both steps. Read `CLAUDE.md` and the files it lists, then the design note. Never run a full suite, and never `squeal run --all`. Read affected results with `squeal status --wait 60000 <changed-path>...`. Every direct `pnpm exec vitest run <test paths>` gets a timeout: `timeout 600 pnpm exec vitest run <paths>`. No `pnpm run build` in your worktree. Lint and typecheck before each commit: `pnpm run lint`, `pnpm run typecheck`. Do not edit `docs/board*`, `spec.md`, `status.md` or this file. Final message: commits, the commands you ran with their results, decisions the brief did not settle, any type change.

## 31a. Reproduce today's behaviour (shape: slice, tests only)

Use /worker.

Outcome: one test file shows what `squeal code --base` does today with a `nodeTest` entry that names a container: its file runs on this machine and is kept at the host's key.

Read: `research/gate-container-entries.md` ("What happens today"); spec 027 D4 and D7; `test/cli/code-gate-moments-kit.ts`, `test/cli/code-gate-keep-kit.ts`, `test/cli/code-gate-fixture.ts`; the fixture of `test/ci/export-container-parity.test.ts` (how an entry names a container and `containers` declares the target).

Owns: `test/cli/code-gate-container.test.ts` and, if a helper is needed, `test/cli/code-gate-container-kit.ts`. No file under `src/` changes. Leave every existing test and kit as it is.

First edit: create `test/cli/code-gate-container.test.ts` with a fixture made of `NODE_BASE` (`code-gate-moments-kit.ts`) whose `squeal.config.json` gives the `unit` entry `"container": "backend"` and declares `containers: { backend: { image: "example:latest" } }`, a branch that replaces `src/math.mjs` with `DOUBLED`, and one run through `runMoments(root, ["--base", "main", "--json"])`.

Done when, on the unchanged source, three times in a row (`timeout 600 pnpm exec vitest run test/cli/code-gate-container.test.ts`):

1. "today: a container entry's test file runs on this machine": the log holds `open node:test:unit` and `run test/math.test.mjs`, and the JSON report's `runs[]` gives the file as run by this command.
2. "today: it is kept at the host's key": with coverage on in the worktree's policy (as `keepPolicy` in `code-gate-keep-kit.ts` sets it), after the run `keysNow` gives the file a key, and `hasRecord` and `runIdsAt` show a record and a result at that key.
3. "today: no consent file and no docker are read": the run passes with `HOME` and `XDG_CONFIG_HOME` pointing at an empty temp folder and a `PATH` with no `docker`.

Name each case with the prefix `today:` so step 31b can find and replace them. Commit as `test(020-75): reproduce a container node:test entry under the gate`. Then stop and report; do not start 31b.

## 31b. The hold (shape: slice)

Written by the coordinator once the human has chosen how a function reads (design note, item 5). Not dispatched yet.
