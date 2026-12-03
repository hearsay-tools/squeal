# Issue #355: missing remote node:test graph artifact

2026-12-03. Recommendation: investigate remote log lifetime before adding a node:test-only retry. A controlled local reproduction proves that production cleanup can remove a passed run's graph while its logs are being collected. Whether this caused the reported deployed incident remains unproven.

Issue: [hearsay-tools/squeal#355](https://github.com/hearsay-tools/squeal/issues/355). Reported version: **0.1.741**, Claude Code under Squawk, revision 10 after a commit. The report names 22 checks in `.github/scripts/vitest-file-duration.test.cjs` changing PASS -> UNKNOWN, with `ENOENT` opening `runs/<run-id>/node-test/root%3Atest%3Aunit/graph-0-5855.ndjson`; a retry and later runs cleared it. These are reporter observations, not independently recovered remote logs.

## Questions and verdicts

| Question | Answer and evidence |
| --- | --- |
| Can Squeal delete a graph after its test passes? | **Verified by experiment, 0.1.741:** yes, when a new run starts during another run's log collection. The controlled overlap uses production cleanup; it does not unlink the graph itself. |
| Was the deployed remote race reproduced? | **Not reproduced, because** this bounded probe used a private local directory with the remote host's production methods, not the affected remote session. Ten ungated local overlaps also produced zero failures. The controlled overlap establishes a possible lifecycle, not its incident frequency or actual historical cause. |
| Is this necessarily the node:test graph reader failing? | **Read in source code, 0.1.741:** no. Both graph ingestion and remote log collection can open that path. The probe fails during remote log collection, after graph ingestion and a passing runner report have succeeded. The issue's error text alone does not distinguish them. |
| Why can successful tests become unknown? | **Read in source code, 0.1.741:** the remote host collects logs before returning the completed report. A log-read exception rejects that request. Generic runner rejection becomes a crashed report with no completed files/results; the core's incomplete-run semantics are UNKNOWN. The probe verifies the exception after a pass, not the complete daemon/harness transition. |

## Version, load and commands

Examined checkout `812a16c7fa4279e459e551bdae22e5d95b925fd8`, package version 0.1.741, Node **v26.13.0**. Release tag `squeal--v0.1.741` resolves to `dcb6976711eef2534d82008db3da309d1c4bf920`. The three mechanism files below have no diff between that tag and the examined checkout.

Commands run from the worktree root:

```sh
gh issue view 355 --repo hearsay-tools/squeal --json title,body,comments
uptime
getconf _NPROCESSORS_ONLN
git rev-parse HEAD
node --version
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
git rev-parse squeal--v0.1.741
git diff --stat squeal--v0.1.741 HEAD -- src/runners/node-test/run/run.ts src/core/runner-host/remote/tree-host.ts src/core/runner-host/host.ts
uptime
pnpm exec tsx docs/specifications/021-remote-store-and-execution/research/probes/issue-355/log-lifetime.mjs
```

Initial research load was **2.31 / 16 CPUs** at 14:06:40 Europe/Warsaw; immediately before the probe it was **4.46 / 16** at 14:09:17 Europe/Warsaw. Both were below the skip threshold. The probe completed in approximately two seconds, exit 0. No heavy work, remote provisioning, daemon restart or shared artifact manipulation occurred. Dependencies were initially absent; the coordinator subsequently installed them while running its board check. `squeal checks` at the initial state listed zero test files. The explicitly requested standalone research probe ran directly; no full suite or targeted Vitest suite was run or claimed.

Probe and exact output: [probes/issue-355/README.md](probes/issue-355/README.md), [log-lifetime.mjs](probes/issue-355/log-lifetime.mjs).

## Mechanism

**Read in source code, 0.1.741:** `src/core/runner-host/remote/tree-host.ts:133` describes `running` as the set of runs whose logs are not yet read. `runDir` at line 256 removes this process's directories absent from that set. However, `logs` at line 299 deletes its directory from `running` **before** awaiting recursive `readdir` and each `readFile`. A concurrent new `runDir` can therefore remove the directory while `logs` is still consuming it. The existing `test/runner-host/remote/tree-host.test.ts:298` coverage awaits both log collections before starting a new run, so it does not exercise that overlap.

**Verified by experiment, 0.1.741:** the probe's sequential control passed one test and collected seven log files. The second test also returned a completed, passing report. The probe paused the first graph read in `tree.logs`, invoked `tree.runDir` for the next run, then resumed the read. The graph was gone and the read raised `ENOENT`, syscall `open`, at `node-test/root%3Atest%3Aunit/graph-0-1743899.ndjson`. This is a controlled interleaving, not synthetic fault injection: the probe does not throw ENOENT or delete the file. Production `runDir` performs the deletion. Without the pause, 0 of 10 overlaps failed on this host.

**Read in source code, 0.1.741:** `src/core/runner-host/host.ts:304-325` awaits a runner report, then `tree.logs`, then blob proof, and only afterwards returns the report. Its dispatch rejection at line 415 sends `errorOf(cause)`. `connection.ts:207-211` makes an ordinary remote error a rejected `Error`, and `proxy.ts:285-286` rethrows errors other than `HostLost`. `src/core/daemon/composite-flights.ts:95-113` converts rejected adapter calls to `crashed`, with empty results and completed files. Thus a successful test result can be lost when supplementary log collection fails. This source path is consistent with the issue; the complete delivered PASS -> UNKNOWN transition was not exercised here.

**Read in source code, 0.1.741:** a separate exception site is `src/runners/node-test/run/run.ts:336-341`: it synchronously lists graphs then reads each file without an ENOENT handler. The run-directory ownership check at line 227 only guards an earlier instant. This remains a possible source if another process deletes artifacts concurrently. Our experiment did **not** demonstrate this graph-ingestion failure; all `runNodeTest` calls returned normally. The synchronous ingestion and asynchronous transport collector must not be conflated.

## Scope and open questions

**Inferred from the experiment and source, 0.1.741:** the strongest first investigation is the remote host's log lifetime, a shared mechanism that can affect other runners and log filenames. A node:test graph-read catch alone would not fix the demonstrated failure. Silently accepting missing graph data could weaken observed-dependency guarantees, so absence must not become an ordinary pass without preserving those guarantees.

Relevant contracts: spec **003 D5** (completed files and observed closure), **021 D6-D7** (runner-host reports and incomplete runs), **021 D10-D11** (remote trees and proof), and **026 D8.1-D8.2** (concurrent lanes and all runners remotely). The human must decide the intended recovery and presentation policy, including whether one bounded infrastructure retry precedes an explicit runner diagnostic. This research makes no normative spec change.

Not determined: which read threw in the incident, what other run overlapped it, whether the host's logs were removed by this sweep or an external actor, and whether current retry/recovery paths already retry some related failures. Resolving those requires the affected remote host's stack/run timeline or a targeted host/proxy integration reproduction. No automatic-retry guarantee is inferred from the later recovery.
