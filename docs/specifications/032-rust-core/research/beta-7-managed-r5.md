# Beta.7 candidate 5: managed Proxmox verification (032-434)

2026-12-22. [Managed brief](../tasks/beta-7.md#434-managed-provider),
[Candidate 5 checks](../tasks/beta-7.md#candidate-5-checks), decision 44164.
**Blocked on lint on Node 22.19.0.** The cold guest ran both test runners
with the unchanged `pnpm@12.30.1` pin. The [candidate 4](beta-7-managed.md)
remote install error did not recur. No reuse or Node 26 trial. The one
new guest was removed and its absence verified.

## Installed bytes

`gh run view 50940606851`: Rust release bundles, completed successfully,
four successful jobs, head `af03e530a81309ec097472d2398f80ad228f7e0d`.
This staged commit, not the documentation worktree, was the target.
`GIT_NO_REPLACE_OBJECTS=1` throughout. SHA-256:

| Input | Digest |
| --- | --- |
| GitHub artifact 17497362922 zip | `5911721da8e393c619d01d6802e06e219508cb9bb37d7d277eb1ff5a75eb21a9` |
| `squeal-linux-x64.sha256.json` | `1c51d30c0ad406ccad9c2f49ce6f413a8cdcc4d2d13c295750dc7c383a0caf4e` |
| `squeal-linux-x64.tar.gz` | `c9b5c029870a7c0e4b076c354fff2b5528c364532a8f5f821d5663244b92228c` |
| `staged-install.sh` | `634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3` |
| Installed `bin/squeal` | `edd26f0fab1a35fafb600ca00d0d09eaa27cd64254b5ab539e850b206a9bedb7` |

The downloaded zip matched GitHub's digest. Both files matched the staged
pair byte for byte. The descriptor and manifest named the target commit,
`0.2.0-beta.7` and `x86_64-unknown-linux-musl`. Archive and binary sizes
and hashes matched. All 46 manifest files matched size and hash, with no
extra entries. The installer matched `git show <commit>:install.sh`.
`sh staged-install.sh --prerelease --version 0.2.0-beta.7 --release-source
<assets> --claude-code --yes` returned 0. `squeal --version` returned 0
and printed `0.2.0-beta.7`.

## Preflight and isolation

- Fresh HOME, XDG directories, temp, settings, state, caches, Git clone A
  and linked detached worktree B. The private pool used the configured
  Proxmox LXC profile, existing SSH key in place, proxy and CA by environment.
  One repository, one pool, all runners and lanes, remote planning and keys,
  `maxLeases: 1`, `keep: 1`, on demand, `listWhenDormant: false`,
  `whenFull: wait`, `whenLost: not-run`, ignored inputs refused. No local pool.
- Checked acquisition, cancellation, release and prune paths before creation.
  `pools list --json` showed only the private pool, zero machines, slots
  and leases. `pools prune --dry-run` returned 0. Read-only pool and cluster
  inventories established the VMID exclusion set and no matching guest name.
- **Driver error before the trial.** The first preflight required a non-null
  `worktrees.daemon_socket`. That TypeScript signal is not the native root
  lock (032-436, `squeal-daemon/src/registration/root_lock.rs`). A registered
  and stored a dormant summary. The driver stopped before edits, runs or
  guest creation. Both stops returned 0. Registry, inventories and daemon
  cleanup checked clean. Removed this fixture. This was not a test verdict.
- Repeated installation in fresh disposable directories. Installed Claude Code
  `session-start` returned 0 for A then B (114 and 69 ms). Both showed dormant
  in `status --full` and the stored remote summary, with empty registry,
  distinct worktree IDs, the same Git common directory and exclusive root
  locks held. Both TypeScript socket fields were null.

## Node 22.19.0: cold A

The seed pinned `pnpm@12.30.1`, Vitest 5.0.3 and ESLint 9.39.1. Local PATH
had Node 22.19.0 first, then the 26.13.0 bin directory for pnpm. `pnpm
install --ignore-scripts --no-frozen-lockfile` returned 0. Lock version
`9.0`, pnpm specifier and version `12.30.1`. Both local roots installed with
`--ignore-scripts --offline --frozen-lockfile`, exit 0. No `remote.setup`
or guest cache preseed. The guest's exact manager executable was not observed.

Lookup-only baseline, tier size 2, coverage off. Five Vitest readers and one
node:test reader imported `lib/title.mjs`. Each test checked a managed guest
hostname pattern, the remote Squeal tree and `process.version` before its
assertion. A added untracked `test/independent.test.ts`, added untracked
`lib/complex.mjs` with 24 branches and an unused variable, then changed the
tracked title fallback from `untitled` to `broken-a`. Read-only SQLite
samples every 250 ms, without a test request or named wait:

| Revision 1 evidence | Observation |
| --- | --- |
| Runs | Four completed, three Vitest and one node:test. Last result recorded 25.878 s after revision creation. |
| Tests | Seven current, zero stale. Six passes including the independent new test and node:test. One failure, `test/reader0.test.ts`, `broken-a` vs `untitled`, not a location guard failure. |
| Remote | The failing run ID in `failed-run-remotes` mapped that file to the same Proxmox LXC as the awake remote summary, remote planning, remote key, Node `v22.19.0`. |
| Complexity | `grade` CC 25, threshold 20, fail. |
| Lint | No verdict at the 105 s observation limit. Zero checks, states and results in `lint.sqlite`. No lint stale count to report. |

`lint.sqlite` meta `lint-failed:<A-id>` recorded:

```text
eslint.config.mjs does not load: Cannot convert undefined or null to object
```

The tracked `eslint.config.mjs` was:

```js
export default [{files:['lib/**/*.mjs'], rules:{'no-unused-vars':'error'}}];
```

`lint` was `{"enabled":true,"tools":["eslint"],"include":["lib/**"]}`.
`squeal checks` listed ESLint after edits. The message does not establish
whether the config itself is invalid. No stack trace captured. The exact
14 tracked files, three edits, modes and hook order were handed to the
coordinator separately for diagnosis. Sanitized tar SHA-256:
`008ceb3ec90b91c58eb3adbca6d54046aad8472bb13c765e89b7786598ecdd3b`.

Stopped at this blocker. No PostToolBatch or duplicate poll, source wait,
manual lint, repair, B edit, queue, transfer, reuse or Node 26.13.0 result.

## Cleanup

`stop --until-start` returned 0 for A and B (1.975 s and 0.112 s).
One detached machine, zero slots and leases. Before release, verified its
VMID was new, the name matched both inventories and the guest config,
and the `squeal-managed` description, repository hash, machine ID, root,
private registry and known-hosts location agreed. Set only the private
pool's `keep` to 0. `pools prune --dry-run` selected only that machine.
`pools prune` released it. Both returned 0. Verified VMID absent in both
inventories, no matching name, zero machines, slots, leases and guest
known-host files. Both root locks and the daemon lifetime lock were free.
No runtime or temp sockets remained. Removed the disposable tree.
