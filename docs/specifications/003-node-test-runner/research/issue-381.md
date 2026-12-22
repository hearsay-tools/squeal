# Issue 381: Vite-only detection blocks node:test and gives an empty clean checkpoint

Date: 2026-12-22. Issue: [#381](https://github.com/hearsay-tools/squeal/issues/381).
Verdict: **reproduced** on installed Squeal **0.1.812**, Linux, Node **26.13.0**.
The issue used Node 24.22.1; that exact Node version was not tested.
The one-minute host load immediately before the probe was **0.73584**, below
**16 CPUs**, so the live reproduction was permitted. The probe completed in
seconds with one test file and no dependency install.

## Questions and evidence

| Question | Answer and evidence |
| --- | --- |
| Does a root Vite config imply Vitest even with explicit node:test configuration and no Vitest dependency? | **Verified by experiment, 0.1.812:** yes. `setup --check --json` returned `runners.vitest: true`, one configured node:test project, no config problems and exit 0. |
| Can the configured node:test file still be listed and run when Vitest cannot load? | **Verified by experiment, 0.1.812:** no. Status notes named both `runner environment failed` and `runner testFiles failed` because `vitest/node` did not resolve. `checks` then listed 0 files; a named wait returned exit 3, `selection.result: "none"`, `reason: "not-run"`. |
| Is the empty checkpoint represented as clean? | **Verified by experiment, 0.1.812:** yes. `warmup` exited 0 with `0 test files, 0 already current, 0 run now`, followed by `every test file is current with no known failure`. The named wait's JSON also had `fullSuite.atCurrentRevision: true`, `testFilesListed: true`, `runnerPartPending: false`, and zero test files. |
| Does setup double-count the one physical file? | **Verified by experiment, 0.1.812:** yes. `setup --check --json` returned `warmup.testFiles: 2`, `paths: 1`, `withoutCurrentResult: 2`, and `outdated: []`, exit 0. |
| Does removing the Vite config restore node:test? | **Verified by experiment, 0.1.812:** yes. After stopping only the probe daemon, deleting `vite.config.ts`, committing that deletion and starting it again, `warmup` ran 1 file, exited 0 and recorded 1 passing test plus its loaded-file check. The named wait exited 0 with `selection.result: "pass"`, one current file, and `checks` listed 1 file. |

## Exact reproduction

The complete executable fixture and command sequence are preserved in
[probes/issue-381/probe.py](probes/issue-381/probe.py). Run:

```sh
python3 docs/specifications/003-node-test-runner/research/probes/issue-381/probe.py
```

It invokes `node --disable-warning=ExperimentalWarning <installed-0.1.812-cli>`
with these arguments, in order, in an independent temporary Git repository:

```text
--version
checks
setup --check --json
warmup
status --full
status --wait 3000 test/example.test.mjs --json
checks
stop --until-start
# git add -u; git commit after deleting only vite.config.ts
start
warmup
status --wait 3000 test/example.test.mjs --json
checks
stop --until-start
```

The fixture's complete configuration is:

```json
{"nodeTest":[{"name":"unit","include":["test/*.test.mjs"]}],"remote":{"allowed":false}}
```

`package.json` declares `type: "module"`, `private: true`, and
`test: "node --test test/*.test.mjs"`, with no dependencies.
`vite.config.ts` contains `export default {};`.
`test/example.test.mjs` imports `node:test` and `node:assert/strict`, then checks
`1 + 1 === 2`. The temporary Git repository isolates the store under its own
`.git/squeal/`; its daemon was stopped and the temporary repository removed.
No daemon or hold in the parent worktree was changed.

Key observed output, with generated identifiers omitted:

```text
Checkpoint ... completed at revision 0: no known failures; 0 test files, 0 already current, 0 run now
Known failures: 0; the daemon listed no test files
squeal warmup: every test file is current with no known failure.
[exit 0]

# After removing vite.config.ts and restarting:
Checkpoint ... completed at revision 1: no known failures; 1 test file, 0 already current, 1 run now
Known failures: 0; all 1 test file current
Affected checks: 2 passed (1 test, 1 test file loaded), 0 running, 0 queued
[exit 0]
```

## Ownership and decision

**Read in source code, checkout `aa06e54dcf` (package 0.1.812):**
`src/core/daemon/runner.ts`'s `VITEST_CONFIG` explicitly accepts `vite.config.*`;
`runsVitest` takes a positive detection even when another runner is configured.
`src/core/daemon/composite-runner.ts` uses rejecting `Promise.all` fan-out for
`environment` and `testFiles`, so a member's failure rejects the combined call.

**Read in source code (repository specifications at the same commit):**
003 D7 explicitly specifies Vite-config detection and owns the composite.
Thus narrowing detection requires a human-approved contract amendment, rather
than merely making the implementation follow today's spec. Related contracts
are 003 D1/D2 (configuration and listing), 011 C13/C14 (failure state and runner
interface), 005 D1 (checkpoint verdict) and D3 (setup and warmup); 013 V8 describes
the Vitest failed-start side. The primary owner is **003 node:test runner**.

**Inferred:** approve one bounded repair covering detection, isolation of a
failed member from healthy runners, and a no-verdict/nonzero warmup outcome
when runner failure prevents complete listing. Include setup's duplicate count
in the acceptance criteria. The exact detection predicate and representation
of partial multi-runner listing remain human decisions; this research does not
amend any contract or authorize implementation. Empty repositories without a
runner failure were not tested and should not be conflated with this case.
