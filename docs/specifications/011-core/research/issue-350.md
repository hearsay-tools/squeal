# Issue 350: heartbeat stalls during a mixed-version session

2026-12-02. Documentation-only triage. Source checkout: `466f7dd43833ee5d3d71b4a20929dcb1e8ed3dbf`, package version 0.1.737. [Issue 350](https://github.com/hearsay-tools/squeal/issues/350) was fetched with no comments.

**Recommendation:** retain the reported stall for investigation, with the output-parsing failure as a separate unproven symptom. Do not prescribe a stderr fix or conclude that an upgrade caused the stall from this evidence.

**Reproduction verdict: not reproduced, because** the incident's worktree and store, exact three-file patch, configuration, daemon timeline and raw separated command outputs were not supplied. The named repository was absent at `~/projects/squawk`; this researcher did not locate an incident snapshot. Reconstructing the mixed 0.1.727/0.1.736 session, 2,218-file state and loaded host faithfully is not a cheap experiment within the approximately 20-minute triage budget. No benchmark, tests, daemon restart, plugin update or synthetic stall was run. No existing daemon or plugin state was changed.

## Questions answered

| Question | Answer and evidence |
| --- | --- |
| What failed? | **inferred**, from the issue's report, CLI 0.1.736 and daemon 0.1.727: a named run timed out, a named status wait later reported a heartbeat 106 s stale with a live socket, and `prepr` reported no readable result. These are reported observations, not a local reproduction. |
| Can this session reproduce it cheaply? | **verified by experiment**, environment inspection at checkout 0.1.737: the host had 16 online CPUs and load averages `1.01 1.84 2.24`, unlike the reported 38.1 load. Release tags and installed version directories for 0.1.727 and 0.1.736 exist, but that does not supply the incident state. Not reproduced for the reasons above. |
| Does the notice go to stdout? | **read in source code**, release 0.1.736: the launcher's `notice` function calls `process.stderr.write(line)`. Stdout contamination is not established. The caller's actual stream handling is not determined, because neither its implementation nor separate raw streams are attached. |
| Does the diagnostic locate the cause? | **read in source code**, files byte-identical between release 0.1.727 and this 0.1.737 checkout: the run diagnostic combines heartbeat age with a reported holder and its operation age. The status diagnostic deliberately says “a busy store or a stalled daemon.” Neither message is a CPU profile or a record proving handover caused the stall. |
| Do existing performance results settle this? | **read in source code**, committed benchmark artifacts for 0.1.735 versus 0.1.736: the inspected scorecard and raw session cover ordinary fixed-version sessions on 500-file projects, without ambient load. They do not reproduce the mixed-version, 2,218-file incident. |

## Findings and limits

1. **inferred; reported 0.1.727/0.1.736.** Keep the two symptoms distinguishable. The issue's first request records no heartbeat for 28 s and “applying revision 82” for 4 s. The later wait records 106 s of heartbeat lapse. The short operation age is not evidence that the same application step occupied the main thread for the entire lapse. The supplied excerpt does not show a step-down request, successor PID, handover phase, SQLite busy error or stack sample. Upgrade, load, store contention and revision application are investigation dimensions, not established causes.

2. **read in source code; 0.1.736 launcher.** `plugins/claude-code/bin/squeal-launcher:222` writes the notice to stderr; lines 234–242 build the issue's wording. Its presence next to a failed command in a combined transcript proves neither stdout contamination nor a malformed JSON response. The excerpt also does not expose the exact status arguments or parser used by `prepr`. Preserve the wrapper's exit-1 report as reported, without treating it as the proven exit code of the earlier named wait.

3. **read in source code; 0.1.727 through checkout 0.1.737.** `src/cli/group-pending.ts` reads the heartbeat separately and renders the holder recorded by the daemon. `src/core/scheduler/refine-apply.ts` labels its locked application operation `applying revision N`; it includes applying the runner part and committing the ledger. `src/cli/status-wait-lines.ts` renders the stale-heartbeat/live-socket message. A source comparison showed no changes to these three files across that range. This locates the diagnostics, not the cause of the incident.

4. **read in source code; benchmark artifacts 0.1.735/0.1.736.** The inspected `bench/results/2026-12-02-0.1.735-vs-0.1.736-default-AMD-EPYC/scorecard.md` reports correctness PASS for `ref` and `wt-3`, 500 files, 0% ambient load, Node 24.22.1 and four vCPUs. Its raw `cells/ref@0.1.736-r1/session-wt0.jsonl` starts with all 500 files current. This is existing evidence only; this researcher ran none of those checks. `bench/README.md` describes approximately 35 minutes per paired cell run and version, before repetitions, beyond this triage budget. Any future load reproduction must run on boat.dev under the current host policy. A low current load is not permission to load this host.

## Spec sections and next evidence

**read in official docs; repository spec at `466f7dd43833ee5d3d71b4a20929dcb1e8ed3dbf`.** Relevant contracts are 011 C4 (revision application and scheduler), C6 (status snapshots and honest currentness), C9 (daemon liveness, successor and step-down), C10 (capacity under load), C15 (named demand and lapsed-heartbeat verdicts), plus 005 D2 (named wait output and exit behavior). The 011 status log records 0.1.727's observed-input change and the later 0.1.731 runner-assembly move; it supplies no incident evidence proving either caused this report.

An implementation decision needs an isolated incident fixture or another occurrence with the three-file patch, configuration and dependency versions, version/PID timeline, scheduler operation timestamps and store-busy evidence. Capture the precise `prepr` status argv, stdout, stderr and exit code separately. These distinguish a valid nonpassing result rejected by a wrapper from a malformed result or failed command. No source change is recommended until that distinction and the stall's cause are established. Related issues may share symptoms; this research proves no common cause or duplicate.

## Commands and sources

Commands below were read-only. Home paths use `~` as required by the styleguide. The report quotes the commands that produced its evidence; no original incident command was rerun.

```sh
gh issue view 350 --repo hearsay-tools/squeal --json title,body,url,createdAt,comments
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
git rev-parse HEAD
cat package.json | head -15
git tag -l '*0.1.727*' -l '*0.1.736*'
ls -d ~/projects/squawk ~/.codex/plugins/data/squeal-hearsay/versions/0.1.{727,736,737} 2>/dev/null
git rev-parse squeal--v0.1.727 squeal--v0.1.736
git show squeal--v0.1.736:plugins/claude-code/bin/squeal-launcher | sed -n '220,248p'
git diff squeal--v0.1.727 HEAD -- src/cli/group-pending.ts src/cli/status-wait-lines.ts src/core/scheduler/refine-apply.ts
cat src/cli/group-pending.ts
sed -n '520,560p' src/cli/status-wait-lines.ts
sed -n '1,120p' src/core/scheduler/refine-apply.ts
sed -n '1,55p' bench/results/2026-12-02-0.1.735-vs-0.1.736-default-AMD-EPYC/scorecard.md
head -c 1700 bench/results/2026-12-02-0.1.735-vs-0.1.736-default-AMD-EPYC/cells/ref@0.1.736-r1/session-wt0.jsonl
```

The release refs resolve to `1239846e293cfea7900d480ff0adfc5c8d3e98da` (0.1.727) and `b18cfba35be8efbc0c7dfc97e42d35ebdb0bd5e2` (0.1.736). The source diff printed nothing. The directory check printed all three version directories and no `~/projects/squawk`. The installed session version 0.1.737 came from the session registration; no version command was invoked. Additional sources read: `bench/README.md`, `bench/results/TREND.md`, `docs/specifications/011-core/spec.md`, `docs/specifications/011-core/status.md`, and the shared notes' boat.dev policy summary. No throwaway probe was needed.
