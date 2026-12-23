# Beta.7 R9 on real Cezar (032-522)

2026-12-22, Europe/Warsaw. **BLOCKED. No release-check pass.** In both
trials A listed both runners, ran tests automatically and reported its
intentional failure once in the observed batches. In the fresh trial the
Edit batch was silent. The next Read delivered the failure. The **driver**
required delivery on Edit followed by silence on Read, and stopped. Decision
73344 requires once, not Edit specifically. This was not a duplicate. There
was no batch after that Read to verify silence. No restart or idle wake test.

Neither trial reached the fix, B's edit, slot handoff, or actual rollback.
No evidence here of a recovery, B listing or postrollback use. Separately,
[one affected Vitest file](#affected-file-without-a-verdict) was selected
four times in each trial without a usable result. Potential normal-use
blocker. No repair, manual test request, full suite or further trial.

## Inputs and boundaries

[522](../tasks/beta-7.md#522-real-cezar-release-check),
[434 isolation](beta-7-managed-r9.md), [433 rollback](beta-7-package-r9.md).
`GIT_NO_REPLACE_OBJECTS=1`. Coordinator's staged GitHub package from workflow
`51070001254`, commit `590d00a501afe8b07e31dfb26066639193de36ab`. No local
build or separate workflow download. `sh -n` and `cmp` with `git show
<commit>:install.sh` succeeded. `sha256sum -c ../checksums` in `assets`
returned OK for both Linux pairs. Verified x64 descriptor, archive and
manifest identity, target `x86_64-unknown-linux-musl`, all 46 payload paths,
modes, sizes and digests, and installed binary. SHA-256:

```text
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  staged-install.sh
997ef7b8e483eb4e0e0e86e0b413492354649c5c7eabd0773fe75c033f2341cf  squeal-linux-x64.sha256.json
96c17a38ff22787726933e0ffa424fc985ea59efb88405e006030be6136bfdd7  squeal-linux-x64.tar.gz
716f13e379588ad102bbff3f198a8bdc1a21396f28b81093a772735f9568c9bf  bin/squeal
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable Claude archive
efb02ca06bddfc341236205c9c1232bc5ac970cfa93efb0d93d5bbedbf1c4cce  squeal.config.json
aa57a593606e204d4bb40da69db46a29405520b9188a54fa9f5d711540ebb69b  pnpm-lock.yaml
```

Each trial used an anonymous public `git clone --no-checkout --single-branch
--branch main` of `hearsay-tools/squawk`, with `remote.origin.pushurl` set
to `file:///dev/null` and `push.default=nothing` at clone. `git checkout
--detach` A and `git worktree add --detach` B at
`a4eb4d54469b8e3676287a9e6bed5c35d603933e`, shared common dir. First clone
started at depth 8, then `fetch --no-tags --unshallow` for Git bundle
transfer. Both histories 4,291 commits. Node 26.13.0 from `.node-version`,
pnpm 12.11.2. `pnpm install --ignore-scripts --frozen-lockfile` (B also
`--offline`) rc 0 on both roots, clean status, Vitest 4.1.10. Unmodified
project config, remote setup, declared inputs, manual browser group and
lookup-only baseline. No live checkout or installed plugin as input.

Isolated HOME, XDG, temp, settings, state and caches per trial. Seeded
private Claude plugin cache, registry and launcher from `git archive
squeal--v0.1.812 plugins/claude-code` (`ace84ed8f3eb`). Private launcher
`--version` reported `0.1.812`. `sh staged-install.sh --prerelease --version
0.2.0-beta.7 --release-source <assets> --claude-code --yes` returned 0;
launcher then reported `0.2.0-beta.7`. This verified the upgrade, **not**
`sh staged-install.sh --rollback --yes`, which was never reached.

Verified [434's driver](beta-7-managed-r6.md) tar
`8b89726a6ddbaf2d9d42c808ff6807f32a2ff8a79201a74d528d5feccd2c0411`.
Adapted its isolation and cleanup in scratch. One private Proxmox LXC pool
per trial, configured access by reference. Only A's repository mapped.
Remote planning, `remote-key`, all runners and lanes, `maxLeases: 1`,
`keep: 1`, on demand, `listWhenDormant: false`, `whenFull: wait`,
`whenLost: not-run`. No local pool. Before provisioning checked acquisition,
cancellation and prune paths, empty private `pools list --json`,
`pools prune --dry-run` rc 0, pool and cluster exclusions and no matching
name. First guest removed and absence verified before fresh trial.

## First edit and delivery

Python driver invoked the installed Claude `hooks/hooks.json` synchronous
commands with distinct session IDs and working directories, not a harness
model or async waiter. `SessionStart` A/B registered, both root locks and
shared lifetime lock held, dormant, zero runs. `squeal checks` rc 0 on both.
`PreToolUse` Edit then changed only `packages/web/src/lib/report-title.test.ts`
in A: `.toBe('Results')` to `.toBe('Wrong522A')` in `reportTitle > uses the
title when present`. Intended B case: `proposeWorkflowName slugs a title to
the file-name form` in `packages/cezar/test/unit/planner.test.ts`, configured
node:test `test:unit`. B stayed dormant at revision 0. No queue time.

Seconds from write to observation, SQLite read-only samples about every
450 ms. The batch timings include waiting for other work to settle. They
are not minimum delivery latencies. All hooks returned 0.

| Observation | First | Fresh |
| --- | ---: | ---: |
| A/B worktree ID prefixes | `7e42d855` / `c0842b45` | `9390a904` / `a0cb51f8` |
| SessionStart A/B seconds | 0.124 / 0.082 | 0.206 / 0.114 |
| A edit, local clock | 20:07:31.487 | 20:17:17.373 |
| Revision 1 observed, trigger `watch` | 0.455 | 0.456 |
| Remote awake, Node v26.13.0 | 44.030 | 33.771 |
| A listing | 167.459 | 156.165 |
| Current assertion failure first seen | 310.231 | 309.976 |
| Last sampled run complete, no active pending files | 387.838 | 378.921 |
| B Read, before A batches | empty | empty |
| A Edit returned at | 391.813 | 386.630 |
| A Edit output / duration | 1 FAIL / 1.554 | empty / 1.805 |
| A next Read output / duration | empty / 1.686 | 1 FAIL / 1.804 |

Both A inventories (`test_file_keys` with `runners:<worktree>`) listed
2,471 files. Vitest 2,300: `server` 1,599, `web` 512, `contract` 47,
`api-client` 2 and manual `e2e` 140. Node:test 171: `root:test:unit` 163,
`test:unit` 8. Both chosen paths present and keyed in A. The 140 manual
files were unkeyed, queued in both **closed** stores, not observed running.
Fresh live samples had zero pending browser files. No browser run or
checkpoint row. No B inventory, runs, transitions or known states.

Both A failures came from run 3 (`d99d0582-3` / `5d6f5753-3`, suffixes),
current key `7e7587d592d2`, six other tests passing in the file. Stored
errors contained both strings. `failed-run-remotes` matched the run and
path to the exclusively leased LXC. `status --full` showed that machine
awake, remote planning and key, exact Node. One `first-seen-fail` transition
and one A failure view per trial. No target stale state sampled. In each
run 2, four other node:test files passed automatically: `change-surface-readers`
7 tests, `no-compat-policy` 3, `regression-proof` 14 and `test-inputs` 26.
This does not replace B's intended failure and recovery.

First driver exit 1: after delivery, an extra `status --json <web test>`
**without wait** returned 3, not the driver's expected 1. No verdict.
The driver did not retain the reason. No inference of a product fault or
pass. Parent approved a fresh complete trial for this driver interruption.
No immediate snapshot requirement there. Fresh driver exit 1: the batch
ordering assertion above. In both paths the diagnostic assertion looking
for A's inventory in dormant B also failed after stopping the scenario.
No B edit, demand or subsequent delivery probe.

## Affected file without a verdict

`packages/cezar/src/cli-references.test.ts` declares `packages/web/src/**`
as an input. Both A journals selected it for **execution**, not merely
listing. `runs.test_files` names it with the edited file in 1 and 3, alone
in 4 and 5, all revision 1. The standalone durations from `ended_at -
started_at` were 29.995 and 38.220 s first, 28.902 and 29.662 s fresh.
All five runs in each store say `completed`. None say crashed or timed out.
No check, result, known state or transition for this file in either closed
store. No retained run directory. The only three notes in each A store
were remote-lane notes, not runner errors.

Fresh live observations, before shutdown:

- Key `e4775c7437b8`, running at +157.102. Queued without a key at +187.692.
  Key `4d559b9d4b3d` at +220.062, with the observed set growing from 0 to
  2,960 entries. Both stores ended with that key, six recursive directory
  markers and static closure `complete=0`. Expanded markers are not proof
  of 2,960 individual reads.
- Running again at +270.741 and +343.886. Same sampled key and observed-set
  hash through run 5, no retained result sampled. No further edit. Pathless
  `status --json` rc 0: listed, 5 current, 0 pending, 0 stale, 2,466 unknown.
  Its group for this file had the `never-run` / `lookupOnly` signature.
  That is not evidence that no execution was requested. This gap already
  existed before stop. The first trial lacks that live key timeline.

At R9, `squeal-engine/src/assembly/run.rs:11-19` describes the original
selection. `squeal-daemon/src/results/mod.rs:81-90,125-148` records it even
when a nonaccepted file has no states. `completed` also covers cancellation.
The real test recursively scans those directories. Its initial key change
is consistent with learning inputs. It does not explain the later missing
verdict by itself. Unknown whether the assertions finished, a result was
rejected or cancelled, or a usable outcome was lost. No claim of pass,
assertion failure, legitimate invalidation or a specific product cause.

## Cleanup

Both runs stopped B then A via `stop --until-start` rc 0 (0.114/4.626 s,
then 0.146/2.504 s). One detached guest each, no slots or leases. Rechecked
new VMID, matching name in both inventories and guest config, managed marker,
repository hash, root, worktree ID, machine and private known-hosts location.
Changed only private `keep` to 0. Dry prune selected just that guest.
Revalidated ownership, `pools prune` rc 0. Confirmed VMID and name absent
from both inventories, empty registry, locks free, no sockets or guest
known-host files at 20:14:12 and 20:23:51. Rechecked exclusions and cleanup.
`PRAGMA integrity_check` returned `ok` for both sets of store, code and lint
databases.
Removed both disposable trees, including clones, installs and private state.
