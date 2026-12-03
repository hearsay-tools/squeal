# Issue 354: an edited untracked node:test file loses its key

2026-12-03. Recommendation: investigate the incident's failed runner/keying operation and reuse the approved #332 diagnostic work; do not assume Git-untracked files must keep an old key.

**Verdict:** not reproduced in a minimal local fixture on Squeal 0.1.741. The generic no-key diagnostic is confirmed in source. The original revision-9 cause remains undetermined because this investigation has neither that revision's store nor its runner logs. This is evidence against an unconditional failure on editing any Git-untracked node:test file, not evidence that the reported transient failure is fixed.

## Questions and answers

| Question | Answer and evidence |
| --- | --- |
| Does adding and editing an untracked node:test file reproduce the no-key result? | **Verified by experiment, 0.1.741:** no, four writes followed by named waits all returned exit 0 with one current test file. |
| Does the status text identify the incident's actual cause? | **Read in source code, 0.1.741:** no. A null key without an existing unknown summary emits the same alternatives and sets `cause: "runner"`. |
| Does “untracked” establish that Git did not track the test? | **Read in source code, 0.1.741:** no. Key assembly means a path whose hash source has no entry, normally Squeal's stat cache. Git-untracked files can have keys, as the probe demonstrates. |
| Why did revision 9 fail and revision 10 recover? | **Inferred from the issue report, 0.1.741:** a transient keying/runner failure is plausible; the responsible operation, path and recovery trigger are not determined. No restart is reported. |

## Reproduction

**Verified by experiment, 0.1.741.** Source checkout `812a16c7fa4279e459e551bdae22e5d95b925fd8`; the cited source files have no diff against tag `squeal--v0.1.741`. Installed launcher `--version` returned `0.1.741`. Node was `v26.13.0`. `os.availableParallelism()` reported 16 CPUs; load averages before the probe were `2.52, 2.63, 4.13`, after it `5.02, 3.37, 4.24`. Both one-minute values were below the CPU count. This was one small local daemon and one dependency-free test, with no heavy, quiet-host or remote experiment.

Commands run from the project root:

```sh
node -e 'console.log(JSON.stringify({version:process.version,cpus:require("node:os").availableParallelism(),load:require("node:os").loadavg()}))'
~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
python3 research/probes/issue-354/probe.py
```

The probe ran at the temporary root path above, then moved to the owning spec at `docs/specifications/011-core/research/probes/issue-354/`; the root `research/` directory was removed. The [throwaway probe](probes/issue-354/probe.py) creates a nested Git repository and commits only `package.json` and `squeal.config.json`. Configuration: `baseline.onStart: "lookup-only"`; one `nodeTest` project named `root:test:unit`, `argv: []`, `include: [".github/scripts/*.test.cjs"]`. There is no dependency install, Vitest project, remote lane or harness session. Before its checks, the session's Squeal skill was read and `squeal checks` confirmed the default `tests` group runs after each edit.

Inside the fixture, using that absolute launcher (abbreviated below as `$SQUEAL`):

```sh
"$SQUEAL" checks
"$SQUEAL" start
# Write .github/scripts/resolve-codex-thread.test.cjs, then repeat after each edit:
git status --porcelain
"$SQUEAL" status --wait 60000 .github/scripts/resolve-codex-thread.test.cjs
# After the fourth write:
"$SQUEAL" run tests .github/scripts/resolve-codex-thread.test.cjs --wait 60000
"$SQUEAL" stop
```

Each test imports only `node:test` and `node:assert/strict`, then asserts `i === i`, with `i` and its test name changed on each of four writes. `git status --porcelain` printed `?? .github/` every time. The waits returned:

| Write | Revision | Exit | Actual result |
| --- | --- | --- | --- |
| Add | 0 | 0 | `Run asked: ... was unknown with nothing queued`; `1 test file, each with a current result, after 1.3 s` |
| Edit 1 | 1 | 0 | `1 test file, each with a current result, after 0.3 s` |
| Edit 2 | 2 | 0 | Same current result, after 0.3 s |
| Edit 3 | 3 | 0 | Same current result, after 0.3 s |

The add landed during startup, so it belonged to revision 0; this is not the reporter's sequence of revisions 2, 9 and 10. The explicit `run tests` returned exit 0: `1 test file, 0 queued by this request` and `current; none runs again`. No no-key message or runner-opening timeout occurred. `stop` returned exit 0; the fixture was removed. No repository suite or full-suite checkpoint was run. The script now uses a fresh directory per run to avoid reusing evidence.

## What the sources establish

**Read in source code, 0.1.741.** [unknown-files.ts](../../../../src/core/status/unknown-files.ts), `reason`, first uses a stored unknown summary when available. Otherwise `row.key === null` yields exactly the reported text: `no key: its project's environment or closure is not known (a runner call failed), or a closure path is untracked`. It does not identify a failed operation or path. [next-step.ts](../../../../src/core/status/next-step.ts), `runnerStep`, supplies the next-edit or `run --all --wait` advice for the ordinary runner case. That suggestion was not executed in this investigation.

**Read in source code, 0.1.741.** [key-index.ts](../../../../src/core/keys/key-index.ts), `ClosureUpdate.untracked`, identifies paths the hash source does not track. `keyOf` returns null for an unverified closure or an entry whose hash is `undefined`; its comments specify the stat cache rather than Git's index. [keying.ts](../../../../src/core/scheduler/keying.ts), `WorktreeKeys.setClosure`, collects `update.untracked` for tracking. Spec [011 C2/C3](../spec.md) requires current input hashes and forbids keying with unknown closure paths. A content edit should compute a new key: keeping the old key unchanged would misattribute an old result.

**Inferred, 0.1.741.** The reporter's two no-key alternatives and later scheduler-open delay cannot distinguish a cache omission from an unsuccessful runner environment/closure call. The status text alone cannot establish that the edited test itself was the missing cache path. A separate report of remote graph failure, if related, still needs correlation to this daemon and revision before it establishes causality.

## Boundaries and next evidence

The fixture checks the simple local case only. It does not recreate the original Squawk/Claude session, mixed project configuration, remote lifecycle, earlier revision history, imported closure, workload or intermittent runner failure. It does not measure contention or force a runner failure. No product, spec, status or skill was changed.

The approved narrower [gh-332 scope](../../../board/approved/gh-332.md) already asks for the failed runner call to be named and selected files to be re-keyed. **Inferred:** #354 can supply a node:test case for that diagnostic work, but the minimal probe does not justify declaring the incidents duplicates or changing fallback policy. The next decisive evidence is the original daemon's revision-9 key row, stored runner notes and failed operation with its closure/cache paths, correlated with the delayed request and revision-10 recovery. C6/C15 govern the status and named demand behavior; C2/C3 govern observation and key validity.

Sources: [issue #354](https://github.com/hearsay-tools/squeal/issues/354), fetched with `gh issue view 354 --repo hearsay-tools/squeal --json title,body,url,createdAt`; spec 011 C2, C3, C6, C15 and its amendment log; the source paths linked above at tag `squeal--v0.1.741`; the probe and its command output. The original incident is reported evidence, not a reproduction performed here.
