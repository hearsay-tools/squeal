# Wave 48: make undocumented additions fail candidate CI

The human, 2026-12-13, task 6168deb7. 005 D6, following Wave 47. 005-166 is in `research/README.md`. Use /worker for one slice below. Test first. Leave `src/`, Rust, board, spec, versions, bundles, web and other rows alone. No new dependencies. Record notes under `tasks/<row>/notes.md` including detection boundaries. Check lint, typecheck, affected tests, no build, push or full suite. Ordinary offline Vitest tests run in mandatory candidate CI. Name missing/stale entries and the file to edit. Ensure tests fail closed if discovery stops working.

## Shared format

`reference/{commands,repository,host,pools}.json` at root. Each file is a JSON array, not a map; no duplicate names within a file. Use one-line text in fields. Descriptions may use inline backtick code but not tables, links, HTML or headings. Names, defaults, example commands and flags are plain strings (no surrounding Markdown or backticks); default is a JSON literal as text where fixed, or words such as `required`/`automatic` where not. Preserve source order for display.

- Commands: `{name:string, description:string, example:string, flags:[{name:string,description:string}]}`. E.g. `status`, `ci proof`, no `squeal ` prefix on names, `--json` as flag name. Examples include `squeal `. Discuss universal help/version forms once. Use concrete safe examples, mark prerequisites or effects in prose.
- Settings: `{name:string, description:string, default:string}`. Use dotted paths, including `checks[].limits.maxWorkers` or `containers.<name>.image` for children. Distinguish dynamic map keys from actual settings. Describe valid choices and restrictions. For existing website prose as a seed read `git -C ~/projects/web show 3f75319:apps/squeal/src/content/docs/docs/reference/configuration.mdx`; verify from source.

## 005-167 Command coverage

Own `reference/commands.json` and `test/docs/cli-*` only. Start at `src/cli/main.ts` COMMANDS, real help including setup, `ci.ts` and `remote.ts` dispatch. Check all public command paths and flags per path. Explicitly classify internal commands and hidden compatibility aliases. Check registration independent of help to catch silent additions. Include real parser flags missing from help; guard parser-only additions as far as practical without executing commands or altering runtime. Distinguish forwarded arguments and tools' flags. Provide focused mutation tests for missing, stale, help omissions, subcommand/flag changes. Document any residual limits. Include global help/version in catalog (names `--help`, `--version`).

## 005-168 Repository and host settings

Own `reference/{repository,host}.json`, `test/docs/settings-*` and existing `test/docs/docs-drift.test.ts` if sharing extraction. Reuse 005-165 discovery from actual shapes, not a restated list. Cover nested public fields in groups, projects, containers, runtime files, etc. Guard nested entry drift using authoritative validators/types as appropriate. Compare fixed defaults where possible (avoid machine-specific values). Test negative cases, including omitted nested fields. No pools or command work.

## 005-169 Pools settings

Own `reference/pools.json`, `test/docs/pools-*` only. Start at `src/core/runner-host/remote/settings.ts`, `pools.ts` and providers. Cover the actual user pools.json shape including public per-pool, repository and provider options, defaults and conditional scope; distinguish aliases and dynamic keys. Guard against omissions with loader/validator-derived tests, not just another hand list. Cover missing and stale fields and nested additions. No real providers, commands or secrets.

## 005-170 Renderer and publication check

Own `scripts/reference*`, `test/docs/render-*`, `reference/README.md`, `.github/workflows/docs-drift.yml` and the four live `plugins/{claude-code,codex-runtime,antigravity,pi}/skills/squeal/SKILL.md` pointers. Add deterministic `pnpm exec tsx scripts/reference.ts` generating `references/catalog.md` in all four copies from the four files, one short pointer per skill within cap. Test output equality offline for all, strict schema/duplicate checks, empty/malformed negatives. Validate, don't execute. Run via fixture/unit tests now; coordinator runs generation and integrated checks after all inputs land; don't commit dummy inputs or generated output. Output Markdown `# Squeal reference` then `## Commands`, `## Repository settings`, `## Host settings`, `## Pool settings` with appropriate file names in body. Use `` ### `squeal status` `` style headings per command, table rows with backticked key in first column for settings. Escape Markdown. No version/time in output. Keep existing publication check and compare published `https://squeal.hearsay.tools/reference.md` bytes with catalog too. Document source, limits, update and web sync. No workflow changes elsewhere.

## Site integration and review

Coordinator integrates the tagged catalog into `hearsay-tools/web`, verifies both raw and rendered routes, and retains the existing release contract. Review the exact candidate with /reviewer: prove omission detection, text and scope correctness, actual package inclusion, agent entry routes and release comparison. File only `reviews/wave-48.md`.

## 005-171 Setup and pools guidance alignment

Use /worker. Repair the instruction mismatches in `research/agent-entry-routes.md` findings 2 and 3 and the Agent37 share statement in 7. Start at the setup skill's ask and apply steps. Show the separate Codex trust decision, pass `--no-trust` unless expressly approved even under `--yes`, preserve existing unrelated configuration, point at the new sibling `../squeal/references/catalog.md` for options, keep the 005-163 diagnostics. For pools ask before configuring remote execution (file transfer, provisioning, cost); correct the instance reuse claim. Own only the three live setup SKILL.md and four live policy.md mirrors and focused tests in `test/harness/`. No changes under `plugins/codex/` (frozen) or runtime skill bodies (005-170), no CLI default change. Verify examples and consent wording, pin regressions, test current relevant suites. Catalog arrives on integration. No build, push, full suite or sibling edits.
