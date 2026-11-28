# Issue 323: guard failures omit remediation

Recommend approving a test-diagnostics-only row under spec 010. All eight
reported assertion sites reproduce the missing guidance with synthetic
offenders; the guard invariants need no change.

Examined 2026-11-28: Squeal **0.1.668**, commit
`1f6cefa92b655d448897921a711769026d576f90`, Node **26.13.0**, Vitest **5.0.3**
(the lockfile version). Host load at the probe was **3.00 / 2.74 / 2.32** on
**16 CPUs**. The one-minute load was below the reproduction limit. Only the
assertion API ran; no suite, build or heavy work ran locally or remotely.

## Questions and verdicts

| Question | Answer and evidence |
| --- | --- |
| Does unit-isolation omit the cleanup/configuration remedy? | **Verified by experiment**, Squeal 0.1.668 / Vitest 5.0.3: the actual `:105` statement throws a generic array mismatch; its error payload contains none of `test/unit-cleanup.ts`, `vitest.config.ts`, `HOOKED`. |
| Do missing and stale shard pins omit the workflow edit? | **Verified by experiment**, same versions: actual `:312` and `:314` statements name only the synthetic offender; neither payload names `.github/workflows/ci.yml`, `SHARD_ARGS`, or `--pin`. |
| Do the five version-list assertions omit their destination? | **Verified by experiment**, same versions: `:137`, `:143`, `:149`, `:176`, `:202` all lack `test/version-sensitive.txt` and `# Exempt:` in their error payloads. |
| Do all three guard files pass on main? | **Not determined by this probe.** It does not run their complete bodies, discover real offenders, or supply a main CI result. This remains implementation verification. |

## What the source proves

**Read in source code, Squeal 0.1.668.**

- `test/unit-isolation.test.ts:102-105` collects `test -> helper` paths and
  passes no message to `expect`. Its comment at `:18-25`, `HANDLED` at `:34`,
  and `vitest.config.ts:14`, `:57`, `:100-106` explain the remedy: route cleanup
  through `test/unit-cleanup.ts`, or place the test in `HOOKED` so it runs in
  `unit-isolated`.
- `test/ci-shard.test.ts:309-314` compares required history readers and pins
  in both directions, again without messages. `.github/workflows/ci.yml:29`
  owns `SHARD_ARGS`; `:30` starts the `--pin <path>:1` entries. Missing readers
  require adding a pin, while stale pins require removing one. This is D5.
- `test/version-sensitive.test.ts:137` requires a selected entry for direct
  Node-version readers. `:143` allows either selection or a documented
  node:test exemption. `:149` rejects stale exemptions, `:176` rejects entries
  selecting no test, and `:202` requires header documentation of helpers and
  importers. `test/version-sensitive.txt:10-30` explains selection and
  `:50-53` defines `# Exempt:`. This is D4.
- `docs/specifications/010-ci-cost/status.md:41` records wave 4's ownership of
  sharding, version selection and unit isolation. `tasks/wave-4.md`, rows
  010-35 and 010-36, supplies their originating scope.

**Inferred from those source predicates, Squeal 0.1.668:** messages should
name the exact destination and direction of edit. Referencing `# Exempt:`
must not imply that it bypasses the direct-version-reader guard at `:137`:
that predicate does not consult exemptions. Header documentation at `:202`
also belongs in the helper/importer section, not automatically under
`# Exempt:`. Stale list entries and stale exemptions require different edits.
The deciding tradeoff is actionable guidance while preserving those existing
distinctions, rather than one generic instruction copied to every assertion.

## Reproduction and limits

The throwaway [probe](probes/issue-323/assertions.mjs) reads the eight exact
current source statements and executes each with synthetic nonempty offender
collections using Vitest's real `expect`. It asserts that each throws an
`AssertionError` and that its `message`, `actual`, and `expected` omit the
requested remediation tokens. [Output](probes/issue-323/output.txt) records
all eight payloads and the passing probe verdict. Example:

```text
test/ci-shard.test.ts:312
expected [ 'test/synthetic.test.ts' ] to deeply equal []
absent: .github/workflows/ci.yml, SHARD_ARGS, --pin
REPRODUCED: all 8 source assertions omit the requested remediation tokens from their error payloads.
```

Commands from the repository root:

```sh
gh issue view 323 --repo hearsay-tools/squeal --json title,body,url,state,comments
git rev-parse HEAD
node -e 'const os=require("node:os");const p=require("./package.json"); console.log(JSON.stringify({node:process.version,squeal:p.version,load:os.loadavg(),cpus:os.cpus().length,availableParallelism:os.availableParallelism()}))'
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
node docs/specifications/010-ci-cost/research/probes/issue-323/assertions.mjs ~/projects/squeal/node_modules/vitest/dist/index.js > docs/specifications/010-ci-cost/research/probes/issue-323/output.txt
```

The probe exited **0**, with **8/8** source assertions showing absent guidance.
This worktree has no installed `node_modules`, so it imports the installed
Vitest 5.0.3 package from the main checkout, matching `pnpm-lock.yaml`.
It does not import that checkout's Squeal sources. The output is assertion
payload evidence, not a full Vitest reporter transcript or a Squeal delivery
test. No real guard input was mutated. No suite pass is claimed.

`squeal checks` reported the default edit-triggered test check (2,357 files;
2,243 pass and 114 not current at that read), excluding e2e and not covering
typecheck/build. This inventory is not a verdict on the three guards.

Final read:

```sh
~/.codex/plugins/data/squeal-hearsay/bin/squeal status --wait 60000 docs/specifications/010-ci-cost/research/issue-323.md docs/specifications/010-ci-cost/research/probes/issue-323/assertions.mjs
git diff --check
```

Squeal returned **No verdict** because no test closure holds either research
path, with zero known failures and **4 of 2,357 test files unknown**. The
direct assertion probe above is the verification for this research, not a
replacement suite verdict. `git diff --check` exited 0 with no output.

Source: [issue #323](https://github.com/hearsay-tools/squeal/issues/323), open
with no comments when read; repository files and lines cited above are at
the examined commit. The issue's historical reading-cost and commit-count
claims were not independently measured. This research changes only this
findings file and the throwaway probe directory; it implements no repair.
