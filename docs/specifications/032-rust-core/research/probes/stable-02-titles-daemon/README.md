# S5 daemon probes (throwaway)

These scripts exercise private fixtures on isolated GitHub Actions runners.
They are research, not product tests. Never run them against a live checkout,
installation or store. The investigator ran no local daemons, builds or test
suites. Dependencies already present in the investigator worktree were reused
for source parsing only.

The comparison is frozen:

| Side | Input |
|---|---|
| Stable | Tag `squeal--v0.1.812`, commit `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`; installed with the frozen pnpm lock and rebuilt on each runner |
| Beta | Published `squeal--v0.2.0-beta.255`, commit `cd67d09146002c60db4092edb2645aa9b73f8d60`; Linux x64 archive |
| Beta SHA256 | `dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce` |

Every matrix job downloaded that archive and verified its SHA256, or fetched the
stable commit and built it from source. Both sides used the workflow's Node
26.13.0 on Linux. The scripts use `GIT_NO_REPLACE_OBJECTS=1`, a private home,
private XDG locations and a private TMPDIR under the runner's temp directory.
They stop their daemons and remove exactly their fixture directory. No Docker,
remote machine or live installation is involved. Stale-summary seeding uses a
short separate Node SQLite process while the fixture's stores are closed.

## Commands and evidence

The temporary `s5-daemon` matrix job was inside `.github/workflows/rust.yml` on
`probe/s5-daemon-6524.181`. The final research commit does not change that workflow.
Each job used `set +e`, printed its exit status and uploaded `result.json` even
on failure. The investigator read both raw results and raw workflow probe logs;
a successful wrapper was not treated as proof of the outcome.

| Run | Probe commit | Script and result |
|---|---|---|
| [52681122648](https://github.com/hearsay-tools/squeal/actions/runs/52681122648) | `b4da361c5a5e3b75fd223bb2c5f2b465aa83e9f4` | Invalid smoke fixture: `nodeTest[0].slots` rejected, zero test executions. Both wrappers failed. No product finding. |
| [52681541197](https://github.com/hearsay-tools/squeal/actions/runs/52681541197) | `266a6a8adb4e94d4fe24b11024ee36ca06e3cb39` | `paired.mjs`: valid smoke, 100007 ms idle, requested file order, repeated unchanged gate. |
| [52682654357](https://github.com/hearsay-tools/squeal/actions/runs/52682654357) | `867900e74d4563cf2639bea53bd151645f2c4916` | `focused.mjs`: running process details, required commands, policy off, stale container summary and prepare stdout. Its clean-HEAD folder subcase was rejected on both versions. |
| [52684686776](https://github.com/hearsay-tools/squeal/actions/runs/52684686776) | `e382c479f9ba5df7500e887bcb609f72dbe64066` | `folder.mjs`: bypasses clean-HEAD guard with an untracked work edit. Both pass and reuse the work result; neither executes the folder reader at the commit. Inconclusive for held commit-directory reuse. |
| [52685282089](https://github.com/hearsay-tools/squeal/actions/runs/52685282089) | `eedf00cc361b786064c33b2d234a140f05d02011` | Invalid cancellation fixture: prepare was an array instead of `{command:[...]}`. Both wrappers failed. No product finding. |
| [52686047601](https://github.com/hearsay-tools/squeal/actions/runs/52686047601) | `dea5d7f5a3c7da22d0aeb1fbddd08f6d2989b0a4` | Corrected `cancel.mjs`: prepare and child stopped on stable, both left alive on beta after SIGINT. Both wrappers succeeded; the raw process counts establish the regression. |

An additional folder workflow dispatch, run `52684023025` at the same
`e382c479f9` commit, is not used as evidence here. No claim is made from its
wrapper conclusion.

The script command in each job was:

```sh
node docs/specifications/032-rust-core/research/probes/stable-02-titles-daemon/<script>.mjs <stable-or-beta> "$PROBE_EXE" "$PROBE_ROOT/result.json"
```

For stable, `PROBE_EXE` is the freshly built `dist/cli/squeal.mjs`; the script
invokes it with the runner's Node. For beta it is the extracted native executable.
See [raw/index.json](raw/index.json) for each snapshot's SHA256. These JSON files
preserve stdout, stderr, exit/signal information and numeric observations.
Fixture, temp, workspace and home prefixes were replaced inside the probe by
`$FIXTURE`, `$TMPDIR`, `$WORKSPACE` and `~`. Setup logs, machine identifiers and
agent transcripts are not included. `runN-exit.txt` contains the exact wrapper
exit lines from the raw Actions log.

The valid command sequences are in the scripts. Their key public calls are:

```sh
squeal start
squeal run --all --wait 60000
squeal status --at HEAD~1 test/z.test.mjs test/a.test.mjs test/m.test.mjs --run --wait 60000 --json
squeal code --base HEAD --test test/a.test.mjs --json
squeal ps --json
squeal status --full
squeal stop
```

The repeated gate calls use one unchanged fixture. The execution log grows from
1 to 1 on stable, and from 1 to 2 on beta; both report pass. For the order probe,
compare the actual execution log, not `scope.paths`, which preserves the request
on both sides. Stable also reused evidence across sides, so its work/commit mix
is not an equivalent amount-of-work comparison.

The process probe holds a test in a running explicit checkpoint. It sees one
running test on both versions. It does not establish a registered native
consumer: the hook invocation returned zero consumers on both versions. Thus it
is not evidence for the source-only consumer-PID gaps 2011, 2021 or 2023.

For cancellation, `prepare.cjs` starts a long-lived child and records both PIDs.
The script waits for that marker, sends SIGINT to the code-gate CLI, waits for CLI
exit, waits 500 ms, then reads `/proc` for each PID and excludes zombies. It then
kills any survivors. Stable: exit 3, 0/2 live. Beta: SIGINT exit, 2/2 live.
One execution per side. No SIGTERM, macOS or longer survival window was measured.
The actual foreground CLI signal is the user trigger; the fixture's final
SIGKILL cleanup is not product behavior.

## Source inventory and independent audit

`inventory.mjs` only parses pinned stable test sources. It never imports tests.
It includes `it.each`, `runIf`, nested suites and expression/template titles.
Parameterized declarations appear once; it is not a count of expanded cases.
The original 3252 literal declaration IDs are preserved and 31 expression
declarations appended, yielding 3283. The assigned folders are daemon,
daemon-loop, watcher, state, revision, checkout, commit, commit-side, capacity,
ps, shared and code.

To regenerate the source inventory with already installed repository tooling:

```sh
node docs/specifications/032-rust-core/research/probes/stable-02-titles-daemon/inventory.mjs "$STABLE_SOURCE" "$TMPDIR/titles.jsonl"
```

The main adjacent JSONL is the deliverable: `id`, stable `file`, `line`, `title`,
`class`, native/decision `evidence` and `rationale`. Missing rows add the concrete
`trigger`, candidate `risk`, likelihood tier, verification limit and any paired
observation. Source references are against the pinned beta source, not a moving
branch. Every `missing` appears once in the findings list and the separate
[source-only.jsonl](source-only.jsonl). A paired observation can prove a subset
without proving every condition in its parameterized stable title.

Three read-only native helpers covered disjoint files. The investigator audited
every sixth original row and every original or corrected missing/decided row,
including the relevant stable assertions and native/shared-JS sources.
[audit.json](audit.json) records the exact samples and correction sets. The
original helper samples were 101/606, 145/868, 47/281 and 192/1149; each exceeds
15%. The second helper owned both the 868 and 281 assignments. All 31 appended
expression declarations were reviewed. No title is credited from an unread list.

The audit corrected similar-but-narrower Rust tests, reversed deletion predicates,
rejection incorrectly described as recovery, and generic rewrite decisions used
to retire public diagnostics. A negative safety title may be preserved by omission
of an entire feature; its rationale explicitly limits that claim and keeps the
positive feature titles missing. No test result or full-suite pass is inferred
from source review. No source-only candidate is a proven release blocker.
