# Wave 45: 0.1.751 trial follow-ups

Rows 015-131, 015-132, 017-40, 005-161 and 027-08, from the `0.1.751` three-repo blind setup trial (the human, 2026-12-04, task 3ea875a0). Coordinator 4cd06d61. One candidate for the wave. Workers never edit `docs/board*`, never run `pnpm run build` or a full suite, and never touch `plugins/codex/**`.

Every worker: read `docs/vision.md`, `docs/styleguide.md`, the spec sections named, then test first. Verify with `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed-path>...`, and direct `pnpm exec vitest run <test paths>` for tests Squeal does not cover (cap each direct run with `timeout 600`). Final message: decisions the spec did not settle, any type change, commands run and their actual results.

## W1: row 015-131, valid TypeScript reported as "does not parse"

Use /worker. `claude` `opus` `high`.

- **Outcome:** `squeal code --json src/core/state/sink.ts src/core/store/repos/results.ts src/core/runner-host/remote/blob-cache.ts` judges `scoped`, `createResultRepo`, `createResultRepo.keysWithResults`, `createBlobCache`, `createBlobCache.blobs` and `createBlobCache.blobs.worker` with no parse-error `unknown`.
- **Spec:** `015-coverage-complexity/spec.md` D3; `src/core/code/count/README.md` (the four grammar misreads already worked around: rows 015-23, 015-29, 020-12, 020-14).
- **Shape:** repair.
- **Seam:** `src/core/code/count/parser.ts` (the parse-input rewrites, see the `\_` rewrite of row 020-12). First edit, as a lead: parse each of the three files with the bundled `tree-sitter-tsx.wasm` and print every `ERROR`/`MISSING` node's range, then shrink to the smallest snippet that fails. Fix it as the earlier workarounds do: keep every UTF-16 offset and line, read names and hashes from the file's own text.
- **Owns:** `src/core/code/count/**`, `test/code/count/**`. Leave everything else alone.
- **Done when:** a failing test first in `test/code/count/` (a new file or `constructs.test.ts`) with the minimal snippet; the three real files judged with zero parse errors; `test/code/count/` green; `COUNTER_VERSION` raised in `index.ts` if any counted result changes (say which), README's list of misreads updated.

## W2: row 015-132, drain coverage at shutdown

Use /worker. `claude` `opus` `high`.

- **Decision (the human, 2026-12-04, task 4cd06d61, option A):** at shutdown the writer keeps storing records of completed, stored results for up to 10 seconds, then drops the rest as `closed` and its note says how many.
- **Outcome:** a daemon stopped with a backlog of mapped or queued coverage whose results are stored keeps those records, up to the 10 s bound.
- **Spec:** `015-coverage-complexity/spec.md` D8 ("A busy record store" paragraph: today the retry budget ends at writer shutdown).
- **Shape:** slice.
- **Seam:** `src/core/code/coverage/writer.ts` `close()`: today it drops `held`, `stalled` and `queue` at once. Lead: `close({ drainMs })` (default for the daemon a named constant, 10 000) keeps the loop mapping and flushing without the pace wait until the queue is empty or the deadline passes; jobs whose run stored no result are still discarded, never mapped; held jobs whose result cannot arrive any more (the loop is already closed, `src/core/daemon/daemon.ts` `#shutdown`) are not waited on past the deadline. Use the writer's injected clock (`now`) and pin the bound in tests with it. `#shutdown` passes the bound.
- **Owns:** `src/core/code/coverage/**`, the `coverage.close` step in `src/core/daemon/daemon.ts`, `test/code/coverage/**`. Leave the rest of the daemon alone.
- **Done when:** failing tests first in `test/code/coverage/`: a queued backlog at close is stored, not dropped; past the bound the rest count `closed` with the note naming the count; unstored runs are still discarded; close never exceeds the bound plus one in-flight file. Daemon shutdown order unchanged otherwise. Also run the touched tests on Node 22.19 (`CLAUDE.md`, Node versions). Report the store/daemon bench cells to compare (`bench/README.md`), do not run the bench.

## W3: row 017-40, the implicit `lint` check runs on request; `squeal lint` names unknown files

Use /worker. `claude` `opus` `medium`.

- **Decision (the human, 2026-12-04, task 4cd06d61, option A):** `squeal run lint [--wait]` runs the implicit lint check (the tools no declared lint group owns) like a declared lint group. A group the project declares named `lint` keeps its meaning.
- **Spec:** `017-lint-checks/spec.md` D8; `019-run-triggers/spec.md` D6 (lint groups under `squeal run`).
- **Shape:** slice.
- **Seam:** `src/cli/run-group.ts` (where `no group "lint"` comes from) hands a lint group to `src/cli/run-lint-group.ts`; the daemon side resolves groups in `src/core/daemon/check-groups.ts` and `src/core/daemon/run-group.ts`. Lead: resolve the name `lint` to the implicit lint check (`lintGroupOf(policy, tool) === null` tools, as `src/cli/checks-text.ts` `defaultLintBlock` lists them) on both sides. Then `squeal lint` text and `--json` (`src/cli/lint.ts`, `src/cli/lint-report.ts`) name the unknown files: a bounded list (say 20) with a count past it, and the `--json` field listing them. `checks` names `squeal run lint --wait` under the lint block.
- **Owns:** `src/cli/run-group.ts`, `src/cli/run-lint-group.ts`, `src/cli/lint*.ts`, `src/cli/checks-text.ts`, `src/core/daemon/check-groups.ts`, `src/core/daemon/run-group.ts`, `src/core/lint/**` if needed, their tests. Not `src/cli/setup/**`, not skills.
- **Done when:** failing CLI tests first: `squeal run lint --wait` lints waiting files and exits 0 when clean, 1 with findings, as a declared lint group does; `squeal run lint` with lint off or no tools gives a clear usage error; `squeal lint` and `--json` list unknown paths. `--json` shapes stay versioned (additive field).

## W4: rows 027-08 and 005-161, container consent through setup, `{composeProject}` in `image`, setup wording

Use /worker. `claude` `opus` `medium`.

- **Decision (the human, 2026-12-04, task 4cd06d61, option A):** `squeal setup --allow-container <target>` (repeatable) writes the consent entry to the user's `containers.json` through the existing unused helpers (`src/cli/setup/containers.ts` `containerConsentEntry`, `withConsentEntry`) and prints `CONTAINER_RISK`. The setup skill asks the user before using it. The blocked note (`unconsentedNote`, `src/core/runner-host/container/consent.ts`) names that exact command.
- **Spec:** `027-docker-execution/spec.md` D4; `005-agent-adoption/spec.md` (setup).
- **Shape:** slice.
- **Seam:** setup's argument parsing in `src/cli/setup/command.ts` / `flow.ts`, then `apply.ts`. A target not declared in `squeal.config.json` is a usage error; `composeProject`/`networkOverride` flags only if needed for a declared `{composeProject}`. Item 4: fill `{composeProject}` in a target's `image` as `network` does (`resolveNetwork`-style, a problem when unset), wherever the image name is resolved under `src/core/runner-host/container/`; setup's warning shows it unfilled. Item 5: `src/cli/setup/format.ts` says `setup suggests slow` / `not slow` and that `--slow none` keeps it unmarked, instead of `default slow`.
- **Skills:** the four active mirrors `plugins/{claude-code,codex-runtime,antigravity,pi}/skills/setup/SKILL.md` and `.../squeal/references/policy.md`, byte-identical: setup asks the user before `--allow-container`; policy names the flag instead of hand-editing; reminders to keep a manual gate in the instruction files for every `lint.exclude` path, and to declare indirect `fs`-read `inputs` (a test that reads `squeal.config.json` or `plugins/**` by path). Keep SKILL.md short. Not `plugins/codex/**`, not `plugins/*/dist/**`, not `plugins/codex-runtime/runtime.json`.
- **Owns:** `src/cli/setup/**`, `src/core/runner-host/container/consent.ts` and the image resolution under `container/`, `src/cli/container-blocked.ts`, the skill files above, their tests (`test/cli/setup*`, container consent tests, `test/harness/setup-skill.test.ts`). Not `src/cli/checks-text.ts` (W3's).
- **Done when:** failing tests first: `--allow-container` writes the entry, keeps other entries, refuses an undeclared target and an unreadable file; the note names the command; `{composeProject}` fills `image`; plan wording; mirrors identical. Container key tests unchanged unless image resolution changes a key (say so).
