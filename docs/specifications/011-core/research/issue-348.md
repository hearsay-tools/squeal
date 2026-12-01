# Issue 348: moved tests after a clean fast-forward

Keep the incident open under the existing #117 reproduction hold. **Not reproduced
on shipped Squeal 0.1.734 with Vitest 4.1.10**, in either an ordinary repository or a
clean linked worktree. This is not evidence that the reported 0.1.69x incident is
fixed. Research dated 2026-12-02 Europe/Warsaw; experiments ran 2026-12-01 UTC.

## Questions and verdicts

| Question | Answer and evidence class |
| --- | --- |
| What was reported? | **Read in official docs**, #348: a clean `git merge --ff-only origin/main` moved three tests, but absent old paths subsequently failed with `ERR_MODULE_NOT_FOUND`; the next daemon start cleared them. The exact 0.1.69x version and original failure output were not retained. |
| Does a live daemon retain/run the old paths after a real fast-forward? | **Verified by experiment**, 0.1.734: no in either clean fixture. Revision 0 ran the three old paths; revision 1 ran only the three new paths. All three new files were current and passing. |
| Was any transient failure persisted? | **Verified by experiment**, 0.1.734: both SQLite stores contained **0 failed results and 0 transitions to fail**. Old-path status selected no files; `why` for the old webhook path returned `found: false`. |
| Is this incident-matched? | **Inferred**, 0.1.734: no. The incident repository config at its reported commit declares remote execution, multiple projects, and additional runner/configuration layers. These probes ran one local Vitest project inside a sandbox. The incident daemon/store was not replayed. |

## Experiments

The installed launcher reported **0.1.734**, so the probe copied that retained
runtime to boat.dev rather than claiming to test the issue's "now 0.1.733".
Source inspected after the coordinator rebased: **2567c21b8551c9f51ac0029c4d677beca2699917**,
package **0.1.734**. Initial checkout was 0.1.726; neither experiment imported it.

**Verified by experiment**, 0.1.734: host one-minute load **1.24**, **16 CPUs**,
below the skip threshold. Isolated work used a new boat.dev small sandbox,
`bx_jdu96t3g`, with no account secrets. Node **v24.22.1**, pnpm **10.34.5**,
Vitest **4.1.10**, Linux x64, **2 CPUs**. No repository full suite ran.

| Case | Sandbox load (1 minute) | Result |
| --- | --- | --- |
| Ordinary repository | 0.65 | 10.74 s including dependency install; revision 1 clean, 3 current files, 0 failures |
| Linked worktree, initial setup | 0.41 | No failures, but untracked `node_modules` symlink made it dirty; excluded as clean-merge evidence |
| Linked worktree, corrected ignore | 0.48 | 7.75 s including install; revision 1 clean, 3 current files, 0 failures |

The fixture contains three trivial passing tests under `src/runs` and
`src/webhooks`. A prepared descendant commit moves them to `src/new-runs` and
`src/new-webhooks`; `refs/remotes/origin/main` points to that commit. With the
live daemon baseline complete, `git merge --ff-only origin/main` changes the
observed checkout. Named status waits for only the three new paths. Both clean
runs returned current results after **1.3 s**, before any restart. `git status
--porcelain` printed nothing after the merge; snapshots record `dirty: false`.
The script stops its own daemon on exit. The sandbox was deleted after capture.

The initial linked setup exposed a probe mistake: `node_modules/` ignores a
directory but not a symlink. The final script uses `node_modules`, committed
before either test commit. Its clean repeat is the linked-worktree evidence.
The ordinary case ran before this ignore-pattern correction and before the
optional linked-worktree branch was added; its executed logic otherwise matches.

Exact setup and probe commands (local home written as `~`; sandbox home
redacted as `<sandbox-home>`):

```sh
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
boat new --no-env --type small --ttl 900 --name issue-348 --json
boat push bx_jdu96t3g ~/.codex/plugins/data/squeal-hearsay/versions/0.1.734 --to <sandbox-home>/runtime
boat push bx_jdu96t3g research/probes/issue-348 --to <sandbox-home>/probe
boat exec bx_jdu96t3g -- bash <sandbox-home>/probe/probe.sh <sandbox-home>/runtime
# The probe was then relocated to its final documentation path.
boat push bx_jdu96t3g docs/specifications/011-core/research/probes/issue-348 --to <sandbox-home>/probe
boat exec bx_jdu96t3g -- bash <sandbox-home>/probe/probe.sh <sandbox-home>/runtime linked
# Same linked command again after correcting the ignore pattern.
boat exec bx_jdu96t3g -- python3 <sandbox-home>/probe/capture.py /tmp/issue-348.521msW/.git/squeal/store.sqlite
boat delete bx_jdu96t3g --yes
```

[The probe script](probes/issue-348/probe.sh) contains the exact fixture, Git,
Squeal, and install commands. [The collector](probes/issue-348/capture.py) records
snapshots and SQL queries; equivalent inline Python queries collected the ordinary
case. Preserved evidence: [ordinary snapshots and records](probes/issue-348/ordinary.json),
[clean linked output](probes/issue-348/linked-clean.txt),
[clean linked snapshots and records](probes/issue-348/linked-clean.json), and
[excluded dirty setup output](probes/issue-348/linked-dirty-setup.txt).

## Source evidence and limits

All points here are **read in source code**, Squeal 0.1.734 at the commit above:

- `src/core/scheduler/refinement.ts`, `fetchRunnerPart`: structural changes
  (null old/new hash) trigger a new test listing. Closure resolution filters
  references through the returned inventory.
- `src/core/scheduler/revision.ts`, `applyListing`: a successful complete listing
  removes absent files; a failed listing preserves inventory. Deferred runners
  not fully listed also retain their files.
- `src/core/scheduler/ledger.ts`, `removeFile`: removes keys and queue entries,
  retires checks, and completes checkpoint work for the removed file.
- `src/runners/vitest/stale.ts`, `invalidateStructural`: structural test-glob
  changes clear Vitest's specification cache.

These existing mechanisms explain the ordinary successful path. They do not prove
that a delayed, failed, partial or remote inventory cannot expose the reported
race. The experiment did not inject those conditions, run a hook delivery,
replay the original 0.1.69x runtime, or reproduce its larger project layout.

**Read in official docs**, 011 C2, C4, C5, C6 and C14 separate observation,
inventory, validity, failure transitions and runner calls. The vision requires
trustworthy current evidence. [Issue 117 research](issue-117.md) already tested
delayed inventory under a synthetic scheduler on 0.1.370 with Vitest 5.0.3,
without a live watcher or real merge. This research adds those paths and a
Vitest version matching the incident declaration, but not a root cause.

**Read in source code**, incident commit `37c0769db`: root `package.json` declares
Vitest `^4.1.10`; `squeal.config.json` uses baseline `lookup-only`, tier size 4,
multiple runner projects and a remote setup script. The exact installed Vitest
version and whether the reported failing tier actually ran remotely remain unknown.

```sh
gh issue view 348 --repo hearsay-tools/squeal --json title,body
gh api 'repos/hearsay-tools/squawk/contents/package.json?ref=37c0769db' --jq '.content' | base64 -d
gh api 'repos/hearsay-tools/squawk/contents/squeal.config.json?ref=37c0769db' --jq '.content' | base64 -d
```

Sources: [#348](https://github.com/hearsay-tools/squeal/issues/348),
[#117](https://github.com/hearsay-tools/squeal/issues/117), the source paths above,
[011 specification](../spec.md), and [amendment log](../status.md).
The next useful evidence is an incident-matched failing run retaining the daemon
version, lane, revision batch, listing response, selected paths and stored result.
No product change or relaxation of the existing hold is justified by these probes.
