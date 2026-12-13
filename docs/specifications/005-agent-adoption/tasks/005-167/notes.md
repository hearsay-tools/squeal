# 005-167 command coverage: notes

Row 005-167, wave 48 (`tasks/wave-48.md`), spec 005 D6 as amended 2026-12-13.

## What landed

- `reference/commands.json`: 32 public command paths in help order, `--help` and `--version` first. Each has a one-line description, a copyable example and its flags.
- `test/docs/cli-reference.test.ts`: the catalog against the CLI, offline. A failure line names the file to edit: `reference/commands.json` or `test/docs/cli-classes.ts`.
- `test/docs/cli-mutations.test.ts`: one in-memory mutation per kind of drift, plus discovery that fails closed.
- `test/docs/cli-catalog.test.ts`: the strict reader's negative cases.
- Helpers: `cli-discovery.ts` (reads source and help), `cli-compare.ts` and `cli-compare-flags.ts` (comparison), `cli-classes.ts` (classification), `cli-catalog.ts` (schema), `cli-sources.ts` (real inputs).

Nothing runs a command. The test calls `main` only with `--help`, which `main` answers before it dispatches.

## Where the facts come from

| Fact | Source |
| --- | --- |
| Top-level commands | `COMMANDS` keys in `src/cli/main.ts`, read as text. An entry it cannot read (a spread or a computed key) throws. Each key is checked against `main([key, "--help"])` exit 0, and an unknown name against exit 2. |
| Subcommands | `sub === "x"` / `action !== "x"` comparisons in each `DISPATCHERS` file. Constants such as `ENDPOINTS_CHILD` are resolved from the files those dispatchers import; an unresolved constant throws. Any other file with `const [x, ...rest] = args;` must be classified. |
| Universal forms | `first === "..."` in `main()`: `--help`, `-h`, `help`, `--version`, `-v`. |
| Help flags per path | `squeal --help` and each command's `--help` (including `SETUP_USAGE`), usage text only. Flags named only in descriptions are skipped, for example Node's `--test-reporter` under `ci record`. |
| Parser flags | Every quoted flag literal in every `src/cli` file, comments stripped. |
| Which command a file belongs to | Value-import closure (`import type` skipped) from the module each `COMMANDS` entry names. |
| A command's own flags | Its entry modules, plus each file defining a `take*`/`parse*` function those modules or `main.ts`'s handler call (`parserFiles`). |

## Checks

1. Each public path is in the catalog, and each catalog name is a public path. Internal paths may not be listed.
2. Each help usage flag of a path is in that path's catalog flags. Paths that forward a command after `--` (`hold`, `exec`, `ci record`) must say so in their description.
3. Each registered public path has a help usage line.
4. Each catalog flag is in its path's help or in a literal of its command's closure. Otherwise it is stale.
5. Each flag literal in a CLI file is listed by some command whose closure holds the file, or is an internal path's flag, or is classified `FOREIGN` for that file.
6. Each literal in a command's own or parser files is that command's flag, or is classified (`FOREIGN`, `NOT_OWN`). A shared parser therefore binds every caller: removing `init --exclude` fails, and so does adding a flag to `takeSetupFlags` (row 005-71's case).
7. Every classification entry must still match the source; stale entries fail.

## Classification (`test/docs/cli-classes.ts`)

- Internal: `daemon`, `runner-host`, `store-process`, `remote-tunnel`, `codex-runtime ensure|update|status`, `ci endpoints-child`, each with the flags its parser takes. 005-165's `PRIVATE_COMMANDS` listed `codex-runtime` as private as well.
- Hidden aliases: `reach` (impact), `remote` (pools), `help` and `-h` (`--help`), `-v` (`--version`).
- Foreign flags, per file: git, ssh, ps, curl and node flags Squeal passes on; tsc and bundler flags `setup` reads from scripts; `vitest list --filesOnly --json`; `install.sh --pi|--opencode|--antigravity`; flags one command passes to another (`warmup` passes `--all --wait` to run, `setup` passes `--trust` to init); and `status --at --timeout`, which the parser names only to refuse it.
- Node's own test flag is written `` `--${"test"}` `` so `test/version-sensitive.test.ts` does not read the file as a node:test caller.

## Parser flags the main help does not print

The catalog lists all of these:

- `init --exclude`: in `takeSetupFlags`, not in `squeal --help`. Board row 005-71 plans to add it to the help.
- `ci record --select --shard --project` and `ci export --carry --select --with-input-hashes`: in their usage error text, not in `squeal --help`.
- `setup --harness --exclude --no-trust --no-warmup --allow-container --compose-project`: in `squeal setup --help` (`SETUP_USAGE`) only.

## Decisions the brief left open

- Flag names are bare (`--wait`). The value form goes in the description (`` `--wait <ms>`: ... ``). The schema refuses `--out <dir>` as a name.
- `status` is one entry. Its forms (`--wait`, paths, `--at`) are covered by its flags and description.
- Examples are safe to copy. Commands that delete, publish, install, update or run the whole suite use `--help` as their example: `remove`, `update`, `ci publish`, `warmup`, `init`, `pools sleep`. `ci proof` and `ci select` examples leave out `--github-output` and `--out`. The `hold` example builds instead of installing. `run` uses the default `tests` group with one path. Effects are stated in the descriptions. A test checks that each example starts with its own command, and that each `--help` example exits 0 from `main`.
- `code --base`, `proof`, `retry` and `exec` examples do run tests, and their descriptions say so.

## Residual limits

- Attribution goes by file, not by path. A literal in a file several commands reach passes if any one of them lists it. Check 6 narrows this for entry and `take*`/`parse*` files only. Example: adding `--json` to a status helper module that `why` also reaches is not attributed to `why`.
- A flag built at run time (`"--" + name`, a table of names without dashes) is not seen as a literal. The discovery case "sees ... every flag the help prints" fails if the help names a flag the code builds that way. A parser-only flag built that way goes unseen.
- A literal in code that only mentions a flag in a message (for example `"--check"` in setup text) counts as reading it. That is harmless while some reaching command lists it.
- Subcommands are found only in `DISPATCHERS`. Positional words such as `run <group>` and `remote-tunnel agent37` are not paths.
- Flag meanings, defaults, consent wording and example safety are prose. The test checks only their shape, so review still has to read them (spec 005 D6: "Reviewers check what each entry means").
- Text discovery depends on `main.ts`'s layout: `const COMMANDS = {` ... `};`, two-space entries, and the 32-column help layout. A layout change fails closed (throws, or the discovery cases fail). It does not pass silently.

## For the coordinator

- No `src/` change. `reference/commands.json` sits at the repository root, as the shared format asks. 005-170's renderer reads it.
- Accuracy pass: a read-only subagent checked every entry against the parsers. Its 15 findings were folded in: `proof --with/--source` meaning, `ci select` flag restrictions and defaults, the `--github-output` effect, `run --slow --wait <ms>`, `retry --reason` being required on a known failure, `ps --locks`, `stop --at` alone, and `init --exclude`.
