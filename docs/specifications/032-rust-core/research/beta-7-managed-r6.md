# Beta.7 candidate 6: managed Proxmox verification (032-434)

2026-12-22. **PASS with ESLint 9.39.5** on Node 22.19.0, then 26.13.0.
Both cold and reused LXC runs delivered the expected failure and recovery.
Both guests were removed. [Managed limits](../tasks/beta-7.md#434-managed-provider)
(44164), [separate control](../tasks/beta-7.md#candidate-6-checks) (54157).

**The [9.39.1 floor trial](beta-7-managed-r5.md) remains failed.** On
22.19.0 the shared provider can report a config-load error and give no lint
verdict. [479](beta-7-floor-lint.md) reproduced it on stable too. This run
changed a disposable dependency, not the loader, provider, keys or user project.

## Installed bytes

`gh run view 51008485918`: Rust release bundles, completed successfully,
four successful jobs, head `14073f2a774674e88078ece649fa5de3106d4b91`.
This staged commit, not the documentation checkout, was the target.
`GIT_NO_REPLACE_OBJECTS=1` throughout. SHA-256:

| Input | Digest |
| --- | --- |
| GitHub artifact 17524684001 zip | `4452b62b9119d23e39bc39f83aee69d7146aeacec1ff9fb053148795a115a7c9` |
| `squeal-linux-x64.sha256.json` | `4c63e962e933e7f8c6886e243e8d691add193a7ff8750be35a662a08cb92ff7d` |
| `squeal-linux-x64.tar.gz` | `aec667894fad1dde8b934a0a4b424391a0b89fd17dce81d8d81a03ffb4851ae3` |
| `staged-install.sh` | `634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3` |
| Installed `bin/squeal` | `edd26f0fab1a35fafb600ca00d0d09eaa27cd64254b5ab539e850b206a9bedb7` |

The downloaded zip matched GitHub's digest. Both files matched the staged
pair byte for byte. Descriptor and manifest matched the commit, version and
`x86_64-unknown-linux-musl` target. Archive and binary sizes and hashes
matched. All 46 payload files matched mode, size and digest, no extras.
`cmp` against `git show <commit>:install.sh` succeeded. Per fresh home,
`sh staged-install.sh --prerelease --version 0.2.0-beta.7 --release-source
<assets> --claude-code --yes` returned 0. The installed launcher reported
`0.2.0-beta.7` and the installed binary matched the descriptor.

## Dependency control

- Verified R5 fixture tar SHA-256 `008ceb3ec90b91c58eb3adbca6d54046aad8472bb13c765e89b7786598ecdd3b`.
  Original lock `b895a11f62039eda9a2226a3e05bcabb7e263fbb76b79af3ad07555f8877bcee`.
  Started from its 14 tracked files. Changed only the exact ESLint pin and
  lock closure on the floor. `pnpm install --ignore-scripts --no-frozen-lockfile`
  returned 0. Lock SHA-256 `975e2bed5ca4ffcd77cce33c1d50c0da015fd35372dc104a1b5fb80328408a15`.
- Lock diff: importer, packages and snapshots for `eslint` and `@eslint/js`
  from 9.39.1 to 9.39.5, including both integrity values. The peer context
  of `@eslint-community/eslint-utils` 4.10.1 now names 9.39.5. No other
  dependency moved. `pnpm@12.30.1`, lock version 9.0, Vitest 5.0.3 unchanged.
- Node 26 used that same lock frozen. Only `guard.mjs`'s expected runtime
  literal changed from `v22.19.0` to `v26.13.0`. Both seeds used local
  pnpm 12.30.1, with the selected Node first and the Node 26 bin available
  for pnpm. Fresh `git clone --no-local` A and detached linked B each ran
  `pnpm install --ignore-scripts --offline --frozen-lockfile`, rc 0.
  Compared every tracked file to the input plus the stated delta.
- All four roots reported 9.39.5 from both `require('eslint/package.json').version`
  and `require('eslint').ESLint.version`. Each automatic judged key joined
  to `lint.sqlite` results with `tool_version` 9.39.5 for both source files.
  This is the local lint provider. Neither guest had a fixture setup command
  or driver cache preseed. The guest pnpm executable was not measured.

## Cold A and queued B

Fresh HOME, XDG, temp, state, caches, settings, clone and distinct installed
Claude hook sessions per Node. Private pool using only the configured Proxmox
LXC profile, existing SSH key in place, configured proxy and CA by environment.
Only the main fixture root was mapped. All lanes and runners, remote planning,
remote keys, on demand, `listWhenDormant: false`, `maxLeases: 1`, `keep: 1`,
`whenFull: wait`, `whenLost: not-run`, ignored inputs refused. No local pool.

`session-start` returned 0 for A then B. Both registered dormant, with distinct
held native root locks, one clone lifetime lock, no machines or runs. Lookup-only
baseline, tier size 2, coverage off. Applied R5's A edit in order: new independent
Vitest pass, new `grade` with 24 branches and an unused variable, tracked title
fallback broken. B used its own label, comment and fallback. Repairs restored
`untitled` and simplified `grade` with distinct bytes per root.

Read-only SQLite samples every 250 ms observed all automatic verdicts before
PostToolBatch, named waits or manual lint. Times in seconds from edit through
observed tests, lint and complexity. B's first time includes the queue.

| Node | Root | Registration | Revision 1: 6 pass, 1 fail | Revision 2: 7 pass | Stop |
| --- | --- | ---: | ---: | ---: | ---: |
| 22.19.0 | Cold A | 0.139 | 28.241 | 1.516 | 2.003 |
| 22.19.0 | Reused B | 0.097 | 23.075 | 1.766 | 2.023 |
| 26.13.0 | Cold A | 0.143 | 31.770 | 1.766 | 1.988 |
| 26.13.0 | Reused B | 0.101 | 22.050 | 1.766 | 1.971 |

After B's edit, `status --full` showed `waiting for lease` and `1/1` at
1.210, 5.326 and 7.360 s on 22 and 1.209, 5.318 and 7.606 s on 26.
Each time B had zero runs and A held the only slot and machine lease. The
last sample followed A's recovery. After `stop --until-start` on A, B ran
without another edit or run request. B's root and worktree ID held the slot
and lease on the same VMID and guest name. B's first verdict and producer
checks finished 13.728 s (22) and 12.469 s (26) after A's stop returned.

For **each** root on both Nodes:

- `status --full` showed that awake LXC, remote planning, remote key and
  exact Node. Every test checked the managed hostname pattern, remote tree
  path and runtime before its assertion. `failed-run-remotes` mapped the
  failing run and `test/reader0.test.ts` to that LXC. Its error was the
  root's `broken-a` or `broken-b` versus `untitled`, not a guard failure.
- Each revision had four completed runs, three Vitest and one node:test.
  Result group sizes were 2/2/2/1 then 2/2/1/1. The independent pass ran
  only in revision 1. All six readers ran again after repair. Six test
  states were stale during repair, zero at both verdicts. Final `status
  --json`: listed, seven current, zero inherited, pending, stale or unknown.
- Test transitions: one `first-seen-fail`, then one `fail-to-pass`.
  First `post-tool-batch` produced one failure line, then after repair one
  `FAIL -> PASS`. All immediate duplicates were empty. All 16 batch hooks
  exited 0. This checked active delivery, not idle wake.
- `status --json --wait 60000 lib/title.mjs`: rc 1, five pass and one fail,
  then rc 0, six pass. Six current and zero stale at every source wait.
- Automatic ESLint: one `no-unused-vars` at `lib/complex.mjs:1:32`, then
  zero findings and `fail-to-pass` at revision 2. Title clean throughout.
  Zero stale lint states sampled. `run lint --wait 60000` returned 1 then 0.
  `code lib/complex.mjs` returned 0 both times. Stored CC 25 over 20 then 1.

## Cleanup

Before creation, checked the staged acquisition, cancellation, exit and prune
paths. `pools list --json` showed only the private pool with zero machines,
slots and leases. `pools prune --dry-run` returned 0. Read-only pool and
cluster inventories supplied the excluded VMIDs and showed no matching name.

Both trials ran cleanup on exit. Both roots' `stop --until-start` returned 0.
One detached machine, zero slots and leases. Verified new VMID, matching name
in both inventories and guest config, `squeal-managed` marker, repository hash,
root, worktree ID, machine ID and private known-hosts location. Changed only
private `keep` to 0. `pools prune --dry-run` selected only that machine.
Rechecked ownership, then `pools prune` released it. Both commands returned 0.

Verified VMID and matching name absent from both inventories, empty registry,
no guest known-host files or runtime or temp sockets, and both root locks and
clone lifetime lock free. Removed each private trial tree. Floor cleanup
completed before creating the Node 26 fixture. No managed retries or fault
injection. One fresh guest per Node, one reuse each.
