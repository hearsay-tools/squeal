# Beta.7 candidate 9: managed Proxmox verification (032-434)

2026-12-22. **PASS with ESLint 9.39.5** on Node 22.19.0, then 26.13.0.
On each Node a fresh LXC ran Vitest and node:test. A linked worktree waited
for the sole slot and reused the same guest after release. Both roots
reported failure and recovery once. Both guests were removed. Scope:
[434](../tasks/beta-7.md#434-managed-provider), [candidate 9](../tasks/beta-7.md#candidate-9-checks),
verification only under 44164, 54157, 60987 and 61400.

**The [9.39.1 floor failure](beta-7-managed-r5.md) stands.** On 22.19.0 the
shared provider can fail to load the config and return no lint verdict.
[479](beta-7-floor-lint.md) reproduced this on stable too. The separate
fixture is a control, not a fix. No changes to the provider, loader, keys,
TypeScript or user dependencies. Leave the shared defect for later Rust work.

## Installed bytes

`gh run view 51070001254` reported Rust release bundles completed successfully,
all four jobs successful, head `590d00a501afe8b07e31dfb26066639193de36ab`.
This staged commit, not the documentation worktree, was the target.
`GIT_NO_REPLACE_OBJECTS=1` throughout. SHA-256:

| Input | Digest |
| --- | --- |
| GitHub artifact 17552786689 zip | `85946d0cab397d6a0003bd6091897e72bf072ead84877e4e1800debc15c25509` |
| `squeal-linux-x64.sha256.json` | `997ef7b8e483eb4e0e0e86e0b413492354649c5c7eabd0773fe75c033f2341cf` |
| `squeal-linux-x64.tar.gz` | `96c17a38ff22787726933e0ffa424fc985ea59efb88405e006030be6136bfdd7` |
| `staged-install.sh` | `634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3` |
| Installed `bin/squeal` | `716f13e379588ad102bbff3f198a8bdc1a21396f28b81093a772735f9568c9bf` |

The independently fetched zip matched GitHub's digest. Both files inside
matched the staged pair byte for byte. Descriptor and manifest matched the
commit, version, platform and `x86_64-unknown-linux-musl` target. Archive
and binary sizes and hashes matched. `sh -n` and `cmp` against `git show
<commit>:install.sh` passed. In each disposable home, `sh staged-install.sh
--prerelease --version 0.2.0-beta.7 --release-source <assets> --claude-code
--yes` exited 0. The installed launcher reported `0.2.0-beta.7` and the
installed binary matched the descriptor.

Compared both staged Linux archives against R8 (`b20115f15d`, workflow
`51054318950`). Each of the four archives matched its descriptor and all
46 manifest entries by mode, size and digest, no extras. Each R9 manifest
matched R8 except `commit`, including both native binaries. Linux arm64
binary SHA-256 `287beaa01d896cf4fe9596fb147c2268b355b3c2c3b1892ade1903b51d4f9ce7`.
Only x64 ran here.

## Fixture and isolation

Verified R5 fixture tar `008ceb3ec90b91c58eb3adbca6d54046aad8472bb13c765e89b7786598ecdd3b`
and reviewed [R6](beta-7-managed-r6.md) driver tar
`8b89726a6ddbaf2d9d42c808ff6807f32a2ff8a79201a74d528d5feccd2c0411`.
Used a disposable driver copy with R9 artifact identities, private names,
fresh exclusions and the supplied lock frozen on both Nodes.

- Started each seed from the 14 tracked R5 files. Original lock SHA-256
  `b895a11f62039eda9a2226a3e05bcabb7e263fbb76b79af3ad07555f8877bcee`.
  Changed the exact ESLint pin and used lock
  `975e2bed5ca4ffcd77cce33c1d50c0da015fd35372dc104a1b5fb80328408a15`.
  On 26 only, also changed the expected runtime literal in `guard.mjs`.
- Text and parsed lock comparisons: `eslint` and `@eslint/js` moved from
  9.39.1 to 9.39.5 with both integrity values, importer and snapshots.
  The `@eslint-community/eslint-utils` 4.10.1 peer context followed ESLint.
  No other dependency moved. Lock version 9.0, pnpm 12.30.1, Vitest 5.0.3.
- Selected Node first on PATH with the Node 26 bin available for pnpm.
  `pnpm --version` printed `12.30.1`. `pnpm install --ignore-scripts
  --frozen-lockfile` exited 0 on each seed. Fresh `git clone --no-local`
  A and detached linked B installed with `--offline` added, all rc 0.
  Checked tracked bytes and modes in both roots against the expected delta.
- All four roots reported 9.39.5 for `require('eslint/package.json').version`
  and `require('eslint').ESLint.version`. Automatic judged keys joined to
  `lint.sqlite` results with `tool_version` 9.39.5 for both files. This is
  the local lint provider. Neither guest had a fixture setup command or
  driver cache preseed. The [install failure](beta-7-remote-pnpm.md) did
  not recur. The guest pnpm executable was not measured.

Each trial used fresh HOME, XDG directories, temp, settings, state, caches,
clone and separate installed Claude hook sessions. One private pool using
only configured Proxmox LXC access, SSH key referenced in place, proxy and
CA by environment. Only fixture A mapped. Remote planning and keys, all
lanes and runners, on demand, `listWhenDormant: false`, `maxLeases: 1`,
`keep: 1`, `whenFull: wait`, `whenLost: not-run`, ignored inputs refused.
No local pool, managed retries or fault injection.

## Cold A and queued B

`session-start` registered A then B (rc 0). Both dormant, distinct held root
locks, shared clone lifetime lock, no machines or runs. Lookup-only baseline,
tier size 2, coverage off. Applied R5's A edit in order: new independent
Vitest pass, new `grade` with 24 branches and an unused variable, tracked
title fallback broken. B used a different label, comment and broken value.
Repairs simplified `grade` and restored `untitled` with distinct root bytes.

Read-only SQLite samples every 250 ms observed automatic tests, lint and
complexity before PostToolBatch, named waits or manual lint. Seconds from
edit to observation for each revision. B's first time includes queueing.

| Node | Root | Registration | Revision 1: 6 pass, 1 fail | Revision 2: 7 pass | Stop |
| --- | --- | ---: | ---: | ---: | ---: |
| 22.19.0 | Cold A | 0.135 | 28.554 | 1.767 | 1.990 |
| 22.19.0 | Reused B | 0.080 | 23.051 | 1.766 | 2.002 |
| 26.13.0 | Cold A | 0.136 | 19.176 | 1.767 | 2.019 |
| 26.13.0 | Reused B | 0.080 | 23.412 | 1.765 | 1.978 |

B's `status --full` showed `waiting for lease` and `1/1` at 1.209, 5.313
and 7.598 s on 22 and 1.210, 5.320 and 7.624 s on 26. At each sample,
including after A recovered, B had zero runs and A held the only slot and
machine lease. After `stop --until-start` on A, B took both under its own
root and worktree ID on the same VMID and guest name. No further edit or
run request. B's first verdict and producer checks finished 13.485 s (22)
and 13.771 s (26) after A's stop returned.

For **each** root on both Nodes:

- Every test guarded the managed hostname pattern, remote tree path and
  runtime before its assertion. `status --full` showed that awake LXC,
  remote planning, remote key and exact Node. `failed-run-remotes` mapped
  `test/reader0.test.ts` and its failing run to that LXC. The failure was
  `broken-a` or `broken-b` versus `untitled`, not a location guard failure.
- Four completed runs per revision: three Vitest and one node:test. Result
  groups 2/2/2/1 then 2/2/1/1. All six readers ran again after repair.
  The independent pass stayed current from revision 1. Six test states went
  stale during repair, zero at both verdicts. Final `status --json`: listed,
  seven current, zero inherited, pending, stale or unknown.
- One `first-seen-fail` then one `fail-to-pass` test transition. First
  `post-tool-batch` produced one failure line, then after repair one
  `FAIL -> PASS`. All eight immediate duplicate polls were empty across
  the four roots. All 16 batch hooks exited 0. Active delivery only, not
  idle wake or a change to the [398 commitment](../tasks/beta-7.md#first-fix-after-publication).
- `status --json --wait 60000 lib/title.mjs`: rc 1, five pass and one fail,
  then rc 0, six pass. Six current and zero stale at every source wait.
- Automatic ESLint: one `no-unused-vars` at `lib/complex.mjs:1:32`, then
  zero findings and `fail-to-pass` at revision 2. Title clean throughout.
  Zero stale lint states sampled. `run lint --wait 60000` returned 1 then 0.
  `code lib/complex.mjs` returned 0 both times. Stored CC 25 over 20 then 1.

## Ownership and cleanup

Checked staged acquisition, cancellation, exit and prune paths before creation.
Each private `pools list --json` showed just the new pool and no machines,
slots or leases. `pools prune --dry-run` returned 0. Read-only pool and
cluster inventories supplied excluded VMIDs and showed no matching name.

Both trials ran cleanup on exit. Both roots' `stop --until-start` returned 0.
One detached machine, zero slots and leases. Verified new VMID, matching name
in both inventories and guest config, `squeal-managed` marker, repository hash,
root, worktree ID, machine ID and private known-hosts location. Set only the
private `keep` to 0. `pools prune --dry-run` selected only that machine.
Rechecked ownership, then `pools prune` released it. Both commands returned 0.

Confirmed VMID and matching name absent from both inventories, empty registry,
no guest known-host files or sockets, both root locks and clone lifetime lock
free. Rechecked stores, locks, registry and inventories before removing each
disposable trial tree. Floor cleanup finished before Node 26 preparation.
