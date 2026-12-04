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

Waits for the human's decision on the shutdown drain policy. Brief added here once decided.

## W3: row 017-40, implicit lint on request and named unknown files

Waits for the human's decision on how the implicit `lint` check runs on request. Brief added here once decided.

## W4: rows 027-08 and 005-161, container consent through setup, `{composeProject}` in `image`, setup wording

Waits for the human's decision on container consent. Brief added here once decided.
