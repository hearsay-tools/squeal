# Squeal's reference

The source of Squeal's command and settings catalog (spec 005 D6, `docs/specifications/005-agent-adoption/tasks/wave-48.md`). One catalog feeds:

- `references/catalog.md` in each live skill: `plugins/claude-code`, `plugins/codex-runtime`, `plugins/antigravity` and `plugins/pi`, under `skills/squeal/`. Step 1 of each `SKILL.md` points at it.
- The website’s Commands and flags and Configuration pages, and `https://squeal.hearsay.tools/reference.md` with the same bytes as the skill.

## The files

| File | Holds | Checked against |
| --- | --- | --- |
| `commands.json` | every public command path and its flags, the global `--help` and `--version` | the CLI's registration and help (row 005-167, `test/docs/cli-*`) |
| `repository.json` | every setting of `squeal.config.json` | the repository config loader (row 005-168, `test/docs/settings-*`) |
| `host.json` | every setting of the user config, `~/.config/squeal/config.json` | the user config loader (row 005-168) |
| `pools.json` | every setting of `pools.json` beside it | the pools loader and providers (row 005-169, `test/docs/pools-*`) |

Each file is a JSON array in display order, never a map, with no name twice. Every field is one line of text.

- A command is `{ "name", "description", "example", "flags": [{ "name", "description" }] }`. The name has no `squeal ` prefix (`status`, `ci proof`, `--help`); the example is a whole safe command line starting `squeal `.
- A setting is `{ "name", "description", "default" }`. The name is a dotted path (`capacity.hostSlots`, `checks[].limits.maxWorkers`, `containers.<name>.image`). The default is a JSON literal as text where it is fixed (`"[]"`, `"60000"`, `"\"all\""`), or words where it is not (`required`, `automatic`).
- Names, examples, flags and defaults are plain text: no backticks or Markdown. A description may use inline backtick code, and no links, HTML, headings or tables; a `|` goes inside inline code.

The reader (`scripts/reference-format.ts`) refuses anything else, and names the file, the entry and the field to fix.

## Updating

1. Edit the file the failing check names. A new, removed or renamed command, flag or setting fails candidate CI until its file says the same.
2. Run `pnpm exec tsx scripts/reference.ts` to write the four catalog copies, and commit them with the change. `pnpm exec tsx scripts/reference.ts --check` only compares (exit 1 names a stale copy, exit 2 a problem in the inputs; nothing is written then).
3. `test/docs/render-catalog.test.ts` fails while any copy differs from the render, an input file is missing or malformed, or a skill no longer points at its catalog. It reads no network and runs no command the files name.

The renderer (`scripts/reference-render.ts`) keeps source order and puts no version, date or machine path in the text, so the same inputs give the same bytes.

## The site

When the catalog changes, sync the **reviewed release commit** (or its exact tag), not a moving branch. This is a separate publishing step: candidate CI has no write access to the site. From `hearsay-tools/web`:

```sh
node scripts/sync-squeal-reference.mjs <path-to-squeal-checkout>
```

The script reads committed `HEAD` in the Squeal checkout and splits `plugins/claude-code/skills/squeal/references/catalog.md` across two generated Markdown pages. Run the web checks, including `pnpm run build`. The raw route reassembles and checks the catalog digest. Before deploying, run this from the Squeal checkout:

```sh
SQUEAL_DOCS_CONTRACT=/absolute/path/to/web/apps/squeal/dist/docs-contract.json \
SQUEAL_PUBLISHED_REFERENCE=/absolute/path/to/web/apps/squeal/dist/reference.md \
  pnpm exec vitest run test/docs/docs-drift.test.ts test/docs/render-published.test.ts
```

Commit both pages together in web. Verify the deployment from web main. If the catalog is unchanged, its documented baseline can stay on the earlier release.

After each Squeal release, `.github/workflows/docs-drift.yml` fetches `https://squeal.hearsay.tools/reference.md` and `test/docs/render-published.test.ts` compares it byte for byte with the released tree's catalog, beside the existing `docs-contract.json` comparison. A red run asks for a site sync, not a new release.

## Limits

- The catalog says what each command, flag and setting is for. It does not replace `squeal <command> --help` of the installed version, the skill's other references, or the guides.
- The CLI check reads the current TypeScript registration, dispatch, help and literal parser patterns. Classify exceptions with reasons in `test/docs/cli-classes.ts`. A new parsing idiom, computed flag or a replacement dispatcher (including a Rust port) needs a corresponding discovery check.
- The settings checks use real loader shapes, representative entries and validator probes. New provider forms, conditional branches or keys never read by name may need new probes. See `docs/specifications/005-agent-adoption/tasks/005-168/notes.md` and `005-169/notes.md`.
- Check fixed defaults against loaders where observable. Review prose defaults, prerequisites, examples and consent by hand. Examples are not executed. The tests do not prove an agent follows the guidance.
- The published comparison runs after a release, so a site out of step is found after the release, not before it.
