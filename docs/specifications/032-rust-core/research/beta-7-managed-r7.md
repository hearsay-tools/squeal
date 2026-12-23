# Beta.7 candidate 7: managed Proxmox verification (032-434)

2026-12-22. **PASS with ESLint 9.39.5** on Node 22.19.0, then 26.13.0.
On each Node, a cold Proxmox LXC ran both test runners. A second root
queued for the only slot and reused that guest after release. Both roots
reported failure and recovery once. Both guests were removed. Scope:
[434](../tasks/beta-7.md#434-managed-provider), [candidate 7](../tasks/beta-7.md#candidate-7-checks),
decisions 44164, 54157 and 57743.

**The [9.39.1 floor result](beta-7-managed-r5.md) remains failed.** The
shared provider can fail to load the config and give no lint verdict on
Node 22.19.0. [479](beta-7-floor-lint.md) reproduced this on stable too.
The separate pin tests a disposable fixture, not a fix. No provider,
loader, key, TypeScript or user dependency change.

## Installed candidate

`gh run view 51032180966` reported Rust release bundles completed successfully,
all four jobs successful, head `a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515`.
This staged commit, not the documentation checkout, was the target.
`GIT_NO_REPLACE_OBJECTS=1` throughout. SHA-256:

| Input | Digest |
| --- | --- |
| GitHub artifact 17536436176 zip | `6627082a8611a519e883b751269dc0fdddd97ae949a140cd3a51800c0eac2d24` |
| `squeal-linux-x64.sha256.json` | `fb6cde4ff01405f266bc5cfe9941bf4e5d0d16df32ceacc3173a7f13bc37d9ca` |
| `squeal-linux-x64.tar.gz` | `9307f8a4aed019074bd0d285ca907c700e633aa3daa01a13d8511d28b464b5a1` |
| `staged-install.sh` | `634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3` |
| Installed `bin/squeal` | `716f13e379588ad102bbff3f198a8bdc1a21396f28b81093a772735f9568c9bf` |

The independently downloaded zip matched the artifact API digest. Both files
inside matched the staged pair byte for byte. Descriptor and manifest matched
the commit, version, platform and `x86_64-unknown-linux-musl` target. Archive
and binary sizes and hashes matched. All 46 payload files matched mode, size
and digest, with no extras. `sh -n` and `cmp` against `git show <commit>:install.sh`
passed. In each private home, `sh staged-install.sh --prerelease --version
0.2.0-beta.7 --release-source <assets> --claude-code --yes` returned 0.
The installed launcher reported `0.2.0-beta.7` and the binary matched the descriptor.

## Frozen fixture

Verified the R5 fixture tar (`008ceb3ec90b91c58eb3adbca6d54046aad8472bb13c765e89b7786598ecdd3b`)
and reviewed the [R6](beta-7-managed-r6.md) driver tar
(`8b89726a6ddbaf2d9d42c808ff6807f32a2ff8a79201a74d528d5feccd2c0411`).
Used a private driver copy with R7 identities, a new pool name, fresh
exclusions and the supplied lock frozen on both Nodes. No R6 rerun.

- Started each seed from the 14 tracked R5 files. Original lock SHA-256
  `b895a11f62039eda9a2226a3e05bcabb7e263fbb76b79af3ad07555f8877bcee`.
  Changed the exact ESLint pin and used lock
  `975e2bed5ca4ffcd77cce33c1d50c0da015fd35372dc104a1b5fb80328408a15`.
  On 26 only, also changed the expected runtime literal in `guard.mjs`.
- Compared the lock diff and parsed contents. Only `eslint` and `@eslint/js`
  moved from 9.39.1 to 9.39.5, including integrity values, importer and
  snapshots. The `@eslint-community/eslint-utils` 4.10.1 peer context followed
  ESLint. Lock version 9.0, pnpm 12.30.1 and Vitest 5.0.3 unchanged.
- The selected Node came first on PATH, with the Node 26 bin available for
  pnpm. `pnpm --version` printed `12.30.1`. `pnpm install --ignore-scripts
  --frozen-lockfile` returned 0 on each seed. Fresh `git clone --no-local`
  A and detached linked B installed with `--offline` added, all rc 0.
  Compared every tracked file in both roots against the expected bytes.
- All four roots returned 9.39.5 from `require('eslint/package.json').version`
  and `require('eslint').ESLint.version`. In `lint.sqlite`, results joined
  to the automatic judged keys recorded `tool_version` 9.39.5 for both files.
  Lint used the local provider. No `remote.setup` or guest cache preseed.
  The [earlier install failure](beta-7-remote-pnpm.md) did not recur. The
  guest's pnpm executable was not measured.

## Cold A and queued B

Each trial had a new HOME, XDG directories, temp, settings, state, caches,
clone and two distinct installed Claude hook sessions. Private pool using only
configured Proxmox LXC access, SSH key referenced in place, proxy and CA by
environment. One fixture repository, remote planning and keys, all lanes and
runners, on demand, `listWhenDormant: false`, `maxLeases: 1`, `keep: 1`,
`whenFull: wait`, `whenLost: not-run`, ignored inputs refused. No local pool.

`session-start` registered A then B (rc 0). Both were dormant with distinct
held root locks, one clone lifetime lock, no machines or runs. Lookup-only
baseline, tier size 2, coverage off. Applied R5's A edit in order: added an
independent passing Vitest file, added `grade` with 24 branches and an unused
variable, then broke the title fallback. B used a different label, comment
and broken value. Repairs simplified `grade` and restored `untitled` with
root-specific bytes.

Read-only SQLite samples every 250 ms observed automatic tests, lint and
complexity before PostToolBatch, named waits or manual lint. Seconds from
edit to observation for each revision. B's first time includes queueing.

| Node | Root | Registration | Revision 1: 6 pass, 1 fail | Revision 2: 7 pass | Stop |
| --- | --- | ---: | ---: | ---: | ---: |
| 22.19.0 | Cold A | 0.229 | 30.304 | 1.515 | 1.984 |
| 22.19.0 | Reused B | 0.088 | 23.891 | 1.771 | 1.968 |
| 26.13.0 | Cold A | 0.143 | 25.685 | 1.772 | 2.001 |
| 26.13.0 | Reused B | 0.090 | 23.784 | 1.776 | 2.038 |

B's `status --full` showed `waiting for lease` and `1/1` at 1.210, 5.316
and 7.341 s on 22 and 1.213, 5.343 and 7.746 s on 26. At all three samples,
including after A recovered, B had zero runs and A held the only slot and
machine lease. After `stop --until-start` on A, B took both under its own
root and worktree ID on the same VMID and guest name. No further edit or
run request. B's first verdict and producer checks finished 14.596 s (22)
and 14.050 s (26) after A's stop returned.

For **each** root on both Nodes:

- Every test guarded the managed hostname pattern, remote tree path and
  exact runtime before its assertion. `status --full` showed that awake LXC,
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
  the four roots. All 16 batch hooks exited 0. Active delivery only, not idle wake.
- `status --json --wait 60000 lib/title.mjs`: rc 1, five pass and one fail,
  then rc 0, six pass. Six current and zero stale at every source wait.
- Automatic ESLint: one `no-unused-vars` at `lib/complex.mjs:1:32`, then
  zero findings and `fail-to-pass` at revision 2. Title clean throughout.
  Zero stale lint states sampled. `run lint --wait 60000` returned 1 then 0.
  `code lib/complex.mjs` returned 0 both times. Stored CC 25 over 20 then 1.

## Ownership and cleanup

Checked staged acquisition, cancellation, release and prune paths before
creation. Each private `pools list --json` showed just the new pool and no
machines, slots or leases. `pools prune --dry-run` returned 0. Read-only
pool and cluster inventories established the VMID exclusion set and no
matching guest name. One fresh guest at a time, no managed retry or fault injection.

Both trials ran cleanup on exit. Both roots' `stop --until-start` returned 0.
One detached machine, zero slots and leases. Verified new VMID, matching name
in both inventories and guest config, `squeal-managed` marker, repository hash,
root, worktree ID, machine ID and private known-hosts location. Set only the
private `keep` to 0. `pools prune --dry-run` selected only that machine.
Rechecked ownership, then `pools prune` released it. Both returned 0.

Confirmed VMID and matching name absent from both inventories, empty registry,
no guest known-host files or sockets, both root locks and clone lifetime lock
free. Rechecked the stores, locks, registry and inventories before removing
each disposable trial tree. Floor cleanup finished before Node 26 preparation.
