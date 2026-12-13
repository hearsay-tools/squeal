# 005-170 renderer and publication check: notes

Worker notes for row 005-170 (`tasks/wave-48.md`). `reference/README.md` is the user-facing account; this file records what the next worker or the coordinator needs.

## What landed

- `scripts/reference-format.ts`: the strict reader of `reference/{commands,repository,host,pools}.json`. Types `Command`, `Flag`, `Setting`, `Reference`; `parseReferenceFile(kind, text)` throws `ReferenceProblems` with every problem of the file, each naming the file, the entry (index and name) and the field.
- `scripts/reference-render.ts`: `renderCatalog(reference)`, the Markdown. No version, date or path of a machine.
- `scripts/reference-generate.ts`: `CATALOG_COPIES`, `SKILL_COPIES`, `renderTree(root)`, `generate(root, { check })` and `comparePublished(bytes, catalog)`.
- `scripts/reference.ts`: `pnpm exec tsx scripts/reference.ts [--check]`. Exit 2 on an input problem (nothing written), exit 1 on a stale copy in `--check`.
- Tests: `test/docs/render-format.test.ts` (schema negatives), `render-markdown.test.ts` (golden Markdown, escaping), `render-catalog.test.ts` (this tree's four copies and skill pointers; generation on fixture trees), `render-published.test.ts` (byte comparison; the live case runs only with `SQUEAL_PUBLISHED_REFERENCE`).
- The four live `SKILL.md` copies: step 1 names `references/catalog.md` beside `references/policy.md` before ruling a capability out.
- `.github/workflows/docs-drift.yml`: after the contract comparison, fetch `https://squeal.hearsay.tools/reference.md` under the same curl bounds and run `render-published` and `render-catalog`. Setup and install run even when the contract fetch failed, so neither result hides the other.

## Expected failures in this branch alone

The coordinator clears these by adding the sibling inputs (005-167 to 005-169), running `pnpm exec tsx scripts/reference.ts`, and the build:

- `render-catalog.test.ts` "is in every live skill": the four `reference/*.json` are missing here. It fails closed, by design.
- `test/harness/skill.test.ts` "points at every reference file": the skill now points at `catalog.md`, which only generation writes.
- `test/harness/codex/packaging/runtime.test.ts` and `runtime-release/limits.test.ts`: the Codex runtime manifest's sha256 of `skills/squeal/SKILL.md`. `pnpm run build` rewrites it; it must also list the new `references/catalog.md`.

## Decisions the brief left open

- Pointer placement. The Claude Code `SKILL.md` budget is under 8,500 characters (`test/harness/skill.test.ts`), and it was at 8,447. A Reference-list line costs at least 59, so the pointer went into step 1's list of things to check before saying Squeal cannot do something, at 8,471. `test/harness/skill-discovery.test.ts` keeps `references/policy.md` in that list, so both stay.
- Defaults: a value that parses as JSON renders as inline code; anything else (`required`, `automatic`) renders as escaped prose.
- Escaping: outside inline code, `\ * _ [ ] < > & ~ |` take a backslash; a leading `-`, `+`, `1.` or `1)` of a paragraph is escaped. Inside a table, `|` is escaped in inline code too (GitHub-flavoured Markdown needs it). Plain fields may hold no backticks, so a single backtick fence always works for them.
- Empty input files fail: an empty section means discovery broke, not that nothing exists.
- Intro text (the human, 2026-12-13, mid-task): it shows above the site's Commands page, so it names what is covered and how to check the installed version's help, and does not claim to cover every file Squeal reads (`containers.json` and others are not in it). The host line says `XDG_CONFIG_HOME` counts only when absolute (`userConfigPath`). The pool line says to ask the user before enabling remote execution.

## Detection boundaries

- The reader checks form, not meaning. Whether a description, default or example is true is the coverage rows' (names) and the reviewer's (meaning).
- Description rules are heuristics on the text outside inline code: `](` or `][` is a link; `<` followed by a letter, `/`, `!` or `?` is HTML; a leading `#` is a heading; a bare `|` is a table. A bare URL is allowed (plain text; GitHub may autolink it).
- The published comparison is byte equality. It names the first differing line; equal text from unequal bytes is reported as bytes that are not UTF-8. It runs after a release, not before.
- `generate` writes only the four live copies. `plugins/codex/skills/squeal` (the fixed Codex skill) is not a live copy and gets no catalog.
- The web side (`scripts/sync-squeal-reference.mjs` in `hearsay-tools/web`) does not exist yet; `reference/README.md` says it copies `plugins/claude-code/skills/squeal/references/catalog.md` unchanged. The coordinator writes and verifies it.
