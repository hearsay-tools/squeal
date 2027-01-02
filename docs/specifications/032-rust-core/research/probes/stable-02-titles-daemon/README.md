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

## Round2: ordinary-use safety probes

The second round uses the same pinned inputs above. Its temporary matrix was
inside `.github/workflows/rust.yml` on `probe/s5r2-6524.181`. Only research files
are in the final branch. These are paired Linux observations, not a full-suite
or macOS result. Squeal stayed stopped in the investigator's worktree.

| Run | Probe commit | Evidence and invalid cells |
|---|---|---|
| [52689445295](https://github.com/hearsay-tools/squeal/actions/runs/52689445295) | `739f07683a603ce4f4e981c0fb47431780f39b38` | Initial gate controls. Runtime-read assertions used node:test, whose stable contract observes module loads rather than arbitrary fs reads. CI parts also refused evidence under 2000 ms old. Neither establishes the corresponding generic Keeper or reuse promise. |
| [52690741770](https://github.com/hearsay-tools/squeal/actions/runs/52690741770) | `9d9737f1eb8274f2eee828464b18845326c09e05` | Corrected Vitest gate controls, load retry, actual process cleanup, real partial code-pass interruption, checkout failures and private temp namespaces. Its node:test CI recorder omitted the reporter and exported zero files, so CI/import cells are invalid. Its survivor note query used a nonexistent table. |
| [52691618294](https://github.com/hearsay-tools/squeal/actions/runs/52691618294) | `0c67fee776dcc48bb36de4ba4867162b4d16f6d3` | Corrected node:test reporter, nonempty part/export assertions and persisted notes query. Complete CI has 2 files/4 results, partial has 1/2, shared import has 3/6 on each version. The parent explicitly authorized this short correction run beyond the initial two. |

The investigator read both versions' artifacts and raw workflow logs for all
three runs. The fetched logs have no executed `probe_exit=N` marker for the
ordinary command steps, despite containing the shell's marker instruction.
Only the four temp namespace markers were present; their exact lines are in
`raw/round2-run2-exit.txt`. No ordinary wrapper exit number is reconstructed.
All three Actions runs concluded success, but fixture errors and prerequisite
failures in the raw rows remain invalid or not determined.

The final scripts are `round2-kit.mjs`, `round2-gate.mjs`,
`round2-system.mjs` and `round2-temp.mjs`. Earlier revisions remain pinned by
the probe commits above. After isolated runtime setup, the public probes ran as:

```sh
node docs/specifications/032-rust-core/research/probes/stable-02-titles-daemon/round2-gate.mjs "$SIDE" "$PROBE_EXE" "$PROBE_ROOT/gate-control.json"
node docs/specifications/032-rust-core/research/probes/stable-02-titles-daemon/round2-system.mjs "$SIDE" "$PROBE_EXE" "$PROBE_ROOT/result.json"
```

The last run sets `S5_CASES` to
`ci-complete,ci-partial,ci-environment,ci-remote,import-busy-rekey,unmarked-leftover-warning`.
`PROBE_DEPS` names the isolated stable toolchain's node_modules;
`PROBE_VITEST` names its Vitest entry point. The corrected CI command is:

```sh
squeal ci record --out "$PARTS" -- sh -c 'exec "$S5_NODE" --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr "$@"' s5-node-tests test/a.test.mjs test/plain.test.mjs
squeal ci export --parts "$PARTS" --out "$BUNDLE"
```

The fixture waits 2300 ms after writes before recording. It asserts recorded
files, exported files and exported results are all nonzero. Positive compatible
parts are reused; mismatched environment/config parts and a snapshot-update
part are compared with fresh no-parts gates. Fresh controls remove only their
own stopped scratch stores, so a preceding failed gate cannot seed their result.

The process cells prove the marked detached child is alive before its run ends
and gone afterwards, while an outside unmarked control stays alive. A separate
unmarked forced-stop probe leaves the child alive on both sides, as stable's
report-without-kill policy allows. Persisted notes are under `meta` keys
`notes.<worktree-id>`. Neither side produced a survivor warning in that fixture;
stable's `beforeForce` discovery path was not independently observed. Concurrent
lane isolation and the full run-group holder progression remain source claims.

The recount cell starts with 4800 published failing complexity rows, observes a
real partial passing stage before and after SIGKILL, changes policy while the
daemon is dead and restarts. Final publication is 4800 failing rows at the new
threshold, with no reserved stage. It does not inspect every transition/history
row or prove every possible intermediate read atomic.

Temp cases run only on a disposable Actions runner. A private mount namespace
binds a job-owned directory under its TMPDIR onto `/tmp`. It creates either a
root-owned mode 0700 blocked base or a mode 0777 base with a sentinel, then drops
to the runner's uid 1001 before starting Squeal. The actual test checks its uid
and private scratch mode 0700. Both sides preserve the blocked inode/owner/mode
and remove their actual scratch at stop. A safe short private XDG runtime is
provided; no recovery claim is made when no safe socket location exists. The
host's shared temp directory is never altered.

[round2-outcomes.jsonl](round2-outcomes.jsonl) is the authoritative 26-row result
index: 25 primary rows plus the optional stored-schema row. It records exact
stable title identity, same/different/not-determined, release class, both raw
files, their case selector and the scope limit. Full source correspondence is
kept separate from an observed safety subset. Missing named variable/config
and setup-selection diagnostics are class 2 under D15 because they lose
information, even though the verdict remains honest.

The original inventory now has 328 `inner` and 352 `missing` rows. Title 1394
was corrected to `inner`: stable's captured install log is a helper return
that its public commit checkout caller discards. That no-CI control does not
describe every beta route; the complete-CI fixture does print beta's npm tail.
The stable public status command also still checks out/installs even with
CI evidence; its helper-only no-checkout shortcut is not a public baseline.
All 24 read-only helper fixture-design rows were checked against pinned source
by the investigator; [round2-audit.json](round2-audit.json) records the audit.

Two cells remain not determined. The import fixture did not capture a stable
completed-import/pending-key window for 2044. The newer-schema fixture 3055
could inject stable's store, but beta had created no code store to inject.
The observed beta import adoption delay ends at 4.4 s and is not proof of
permanent evidence loss. No additional paired run is required by these claims.

## Research validation

Data checks found 3283 unique, unchanged `(id,file,line,title)` identities and
exact class counts 210/2286/107/328/352. All 26 outcome identities match the
original inventory; all 52 raw side/case references exist without a cell error.
All 24 indexed raw JSON snapshots match SHA256. The 10 corrected CI export
controls have nonzero recorded files and the expected file/result counts.
The 352 missing IDs agree in the findings, main JSONL and source-only JSONL.
Local Markdown links resolve. The only classification change is 1394, from
`missing` to `inner`.

`node --check` passed for all four round2 scripts. `git diff --check` passed.
The workflow is unchanged from the research branch's base. A recursive scan
of new/changed research files, including decoded JSON strings, found no private
home/worktree prefix or credential pattern. `pnpm run check:private` passed
before committing; it checks committed HEAD, so it is repeated after the
research commit. Its private denylist rule is skipped because
`SQUEAL_PRIVATE_DENYLIST` is empty. No product test, full suite, build or local
daemon execution is claimed for this documentation change.
