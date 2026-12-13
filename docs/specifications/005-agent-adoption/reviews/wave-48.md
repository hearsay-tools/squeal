# Wave 48 review

FAIL `9c578607a770d1953596297f8d76f52885ec7ca2`. Two proven blockers, one proven should-fix, no nits.

## Verification

Reviewed exactly `0b1cf286b105e23a4dd9e2f439d97d083a80b2c6..9c578607a770d1953596297f8d76f52885ec7ca2` (`cand/005-48-reference`), against 005 D6 and `tasks/wave-48.md`, rows 005-167 through 005-171. Paired website: exactly `3f75319..7e03f761757bf393996565657c10787a04cae29d` in `~/projects/web/.ai/worktrees/squeal-discovery-6168`, read only. Both HEADs matched and both trees were clean before review. No product, web, board, version or bundle files were edited. No build, push or full suite was run by this reviewer.

Independent checks on the candidate:

| Command or probe | Actual result |
| --- | --- |
| `git rev-parse HEAD`; paired web `git rev-parse HEAD` | The exact commits above. |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile unchanged, 325 packages reused. |
| `pnpm run lint` | Exit 0; 5,413 files checked, three warnings and two informational messages in unchanged files. |
| `pnpm run typecheck` | Exit 0, `tsrs --fast --noEmit`. |
| `git diff --check 0b1cf286..9c578607` | Exit 0. |
| `squeal checks` | Default `tests` group runs after edits; typecheck/build are outside coverage. Initially no dependencies or results in this worktree. |
| `squeal status --wait 60000 test/cli/status-wait-ask.test.ts test/docs/cli-mutations.test.ts` | Exit 0: two selected test files, each current; known failures 0. |
| `squeal status --wait 60000 test/docs test/harness/setup-skill.test.ts test/harness/skill-pools.test.ts test/harness/skill.test.ts test/harness/codex/packaging/runtime.test.ts test/harness/codex/runtime-release/limits.test.ts` | Exit 0: 16 selected test files, each current; known failures 0. Worktree total still had 14 of 2,878 files unknown; nothing else running. |
| In-memory command mutations, using `cliFiles`, `helpTexts`, `discover` and `compare` under `node --import tsx --input-type=module` | Baseline `[]`; both missing-subcommand-flag probes incorrectly returned `[]` (B1). No source file changed. |
| Real container leaf plus `discoverSettings`, `defaultFacts`, `compareSettings` | Baseline clean. Omitting `containers.<name>.workdir` names it missing in `reference/repository.json`; changing `keyMode` default to `"image-id"` reports the loader's `"build-content"`. |
| Real `poolsScopes`, `sourceCandidates` and `comparePools` | Baseline clean. Omitting `pools.<proxmox-pool>.providerConfig.tls.caFile` names it missing; changing `keepHours` to 12 reports the loader fills 8. |
| `renderTree`, four catalog comparisons, website `catalog` round trip, comparison with paired `dist/reference.md` | Exact byte equality throughout. Changing a generated website body without its digest throws `Reference digest mismatch`. |
| SHA-256 comparison of every entry of `plugins/codex-runtime/runtime.json` | All 65 files match; catalog is included. All three setup sibling catalog targets exist. |
| Both paired built raw Quick Start routes compared with `AGENT_QUICKSTART_MD`; home and Quick Start HTML link checks | Both routes equal source. Home and both Quick Start HTML pages link the runbook and catalog. Explicit `--no-trust` remains. |
| Isolated `runHook` probe with an existing executable in a temporary HOME | `~/bin/lan-up` fails with `spawn ~/bin/lan-up ENOENT`; the same executable's absolute path prints `ok` (S1). Scratch directory removed. |

The first named Squeal wait timed out after 60.1 s while the daemon was starting and had not listed files. The later results above supersede that initial unknown result. These are affected results, not a full-suite verdict. Environment-gated publication cases require the coordinator's supplied files, not just an ordinary offline test pass.

Coordinator evidence read from the supplied scratch directory `cez-agent-8fc0c645523c`:

- `floor`: `SQUEAL_DOCS_CONTRACT=<paired-web>/apps/squeal/dist/docs-contract.json SQUEAL_PUBLISHED_REFERENCE=<paired-web>/apps/squeal/dist/reference.md squeal hold -- env PATH="$HOME/.nvm/versions/node/v22.19.0/bin:$PATH" pnpm exec vitest run test/docs/*.test.ts test/harness/{setup-skill,skill,skill-pools}.test.ts test/harness/codex/{packaging/runtime,runtime-release/limits}.test.ts`: **16 files, 196 tests passed**, 7.05 s.
- `keys-log`: `squeal hold -- pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts`: **2 files, 19 tests passed**, 5.63 s.
- `web-lint`, `web-test`, `web-check`, `web-build`: `pnpm run lint`, `test`, `check`, `build`. Test output: **14 passed**; Astro check: **0 errors, 0 warnings, 0 hints**; build completed, 19 pages. These are supplied coordinator logs, not independent reviewer reruns.
- Read `view-docs.mjs`, the coordinator's Chromium smoke program: it checks local built routes and links, copy-button content, reference row totals and page width at 390 and 1440 pixels. Inspected the supplied 390-pixel settings screenshot; it shows readable stacked settings. Browser smoke was not rerun here.
- `gh run view 49095201711 --json headSha,status,conclusion,jobs`: exact head `9c578607a770d1953596297f8d76f52885ec7ca2`, **in_progress**, no final conclusion when checked. Full candidate CI is pending, not passed. This review does not certify release CI.

## Blockers

### B1. Proven: sibling subcommands hide missing and stale parser flags

Locations: `test/docs/cli-compare-flags.ts:23`, `:61`, `:88`, `:120`; `test/docs/cli-discovery.ts:230`.

005 D6 requires: “New, removed and renamed public paths and flags require the same change to the reference.” The brief expressly requires flags **per path**, including real parser flags missing from help.

The comparison follows a top-level command's combined closure. `flagsReaching` reduces every path to its first word, and `commandFlags` unions every child's flags. `parserFiles` similarly starts with `main.ts`'s top-level registration rather than each dispatched child. Thus a sibling's documentation satisfies another child's parser flag. The stale check has the same shared-closure problem.

Two independent mutations over the real inputs both returned `[]`, although each must report a missing flag:

1. Leave the actual `ci export` parser unchanged; remove `--out` from only its catalog entry and its usage line in the captured help. `ci record` and `ci select` still list `--out`. No missing `ci export --out` is reported.
2. In the in-memory text of the actual `src/cli/ci-export-args.ts` parser, insert `if (flag === "--json") continue;` immediately before its existing `--parts` branch. Leave catalog and help unchanged. This newly accepted literal parser flag is not documented for `ci export`, but `ci proof` and `ci select` already list it. No problem is reported.

Reproduce from the candidate without editing files:

```js
// node --import tsx --input-type=module
import { parseCatalog } from './test/docs/cli-catalog.ts';
import { compare, discover } from './test/docs/cli-compare.ts';
import { catalogText, cliFiles, helpTexts } from './test/docs/cli-sources.ts';
const files = cliFiles(), helps = helpTexts(files);
const catalog = parseCatalog(catalogText());
const missing = catalog.map(e => e.name === 'ci export'
  ? { ...e, flags: e.flags.filter(f => f.name !== '--out') } : e);
const noHelp = helps.map(t => t.replace(
  /(squeal ci export[^\n]*) \[--out <file>\]/g, '$1'));
console.log(compare(missing, discover(files, noHelp))); // []
const path = 'src/cli/ci-export-args.ts', file = files.get(path);
files.set(path, { ...file, text: file.text.replace(
  '    if (flag === "--parts" || flag === "--carry") {',
  '    if (flag === "--json") continue;\n' +
  '    if (flag === "--parts" || flag === "--carry") {') });
console.log(compare(catalog, discover(files, helps))); // []
```

This is the existing literal parser idiom, not an unsupported computed flag or new dispatcher. The gate can accept exactly the undocumented addition this wave promises to reject.

**One-worker fix:** discover ownership and parser reachability per full public path, including dispatched child handlers and their parser modules. Keep shared flags and tool/internal exclusions explicit. Compare missing and stale flags against that path's own parser and help. Add regressions where the flag already exists on a sibling, including both mutations above and a removed parser flag masked by a sibling.

### B2. Proven: the new status description hides a test-running form

Location: `reference/commands.json:16` and its `status --wait` text at `:33`, reproduced in every generated catalog and the paired website.

The description says: “Reads only, except that `--check` with `--wait` and `--at` with `--run` run tests.” That excludes the ordinary named wait. In fact, `squeal status --wait 60000 test/a.test.ts` can request one run when the named file is stale or unknown with nothing queued. No `--check`, `--at` or `--run` is needed.

Evidence: `src/cli/wait/named.ts:173` calls `WaitAsks.toAsk` and `askNamedRuns`; `src/cli/status-wait-ask.ts:249` selects askable named files; `src/cli/status-wait-ask-store.ts:55` stores the requests. The current affected result for `test/cli/status-wait-ask.test.ts` is passing. Its first case verifies that this ordinary wait asks the stale file's run, records its passing result and reports `Run asked:`. Source-path and plain snapshot forms have different rules and should remain distinguished.

An agent relying on this new reference to inspect state can execute project tests despite the read-only assurance. That breaks D6's command-effect review requirement and the vision's boundary that test execution is code execution. Runtime behavior is unchanged; the incorrect assertion is new in this range.

**One-worker fix:** describe the plain read separately from named `--wait`; say when named waits can request tests and promote work. Remove the exhaustive read-only exception claim. Regenerate all four copies and sync both website pages. Keep the existing named-wait behavior tests; no runtime change is requested.

## Should-fix

### S1. Proven: the command-provider example uses an unexpanded tilde

Location: `reference/pools.json:139`, `pools.<command-pool>.providerConfig.acquire`, propagated to catalogs and website.

The suggested argument list `["~/bin/lan-up"]` is passed unchanged through `command.ts` to `runHook`; `src/core/runner-host/remote/providers/hook.ts:39` uses `spawn(program, args)` without a shell or home expansion. The isolated probe failed with `spawn ~/bin/lan-up ENOENT` even with the executable present under HOME; using its absolute path succeeded. The existing validator's example has the same problem, but that pre-existing source text is outside this review.

Use a PATH command such as `["lan-up"]`, or an explicit absolute example, and say this is an argument list without shell expansion. Regenerate and sync. This illustrative example correction is not a blocker for the coverage gate.

## Nits

None.

## What fits

- Public registration, subcommand paths, internal protocol commands and hidden compatibility aliases are compared separately. Global help/version are represented, parser-only `init --exclude` is included, and forwarded/tool flags have explicit classifications. B1 concerns child flag ownership, not a missing top-level inventory.
- Repository, host and pools settings have separate source files and publication sections. Nested check limits, projects, runtime files, containers, provider configuration and Proxmox TLS fields are represented. Dynamic map names are distinguished from settings. Independent omission/default probes produced actionable file-and-key diagnostics.
- Validators and loader shapes drive discovery. Seeds, unknown-key rejection, unreadable registration and unknown provider kinds have fail-closed checks. Fixed defaults are checked as data; prose defaults and permitted-value descriptions still need review.
- The renderer rejects malformed/empty input, preserves order, escapes Markdown and keeps identical installed copies. The Codex manifest carries the catalog with matching hashes. Pi points at its packaged skills directory. The frozen Codex adapter was not changed.
- The paired website splits and reassembles the same catalog, guards both page bodies with a digest and exposes the raw route. Its production workflow fetches the reference separately from the prior docs contract and compares bytes against the checked-out release. Fetch failures cannot silently skip both comparisons.
- Entry routes separate setup from diagnosis, account for installed launchers missing from PATH, direct capability questions to installed help and diagnostics, preserve holds and qualify partial validation. The website and installed setup skills default to `--no-trust` and ask separately about Codex trust. Remote guidance asks before transfers/provisioning and states compute/disk billing. Agent37 reuse text matches repository-level sharing.

## Inputs for the repair and next wave

1. Repair B1's ownership mechanism before adding more parser exceptions. Recheck normal paths, internal paths and forwarded flags alongside the sibling mutation cases.
2. Repair B2 in the authoritative JSON, then regenerate catalogs and resync website pages from the resulting immutable commit. Include S1's small example correction in that sync if accepted.
3. Keep the paired contract/reference checks with explicit `SQUEAL_DOCS_CONTRACT` and `SQUEAL_PUBLISHED_REFERENCE` inputs on Node 22.19. Recheck generated bytes and the runtime manifest after regeneration; this reviewer intentionally ran no build.
4. Obtain final exact-head candidate CI before landing and the required full-suite release evidence before publication. Pending CI here is a verification limit, not a third blocker.

Limits: no cold agent trial, production deployment check, real provider execution or new package installation through a harness was performed. Website browser evidence is the coordinator's local build smoke; source/built-byte checks here are independent. Literal CLI discovery still needs adaptation for new parsing idioms or the Rust port. Conditional provider branches, new nested provider objects, keys never read by name and word defaults retain the documented probe limits. No issue is inferred merely from those limits. No benchmark was required: this range changes reference tooling and instructions, with no store, daemon, scheduler, hook or delivery behavior change.
