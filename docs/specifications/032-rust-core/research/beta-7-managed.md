# Beta.7 candidate 4: managed Proxmox verification (032-434)

2026-12-22. [Managed brief](../tasks/beta-7.md#434-managed-provider), decision 44164.
**Node 26.13.0 passed cold and reused. Node 22.19.0 was blocked during
remote dependency installation.** No floor test verdict. Cleanup succeeded
in both trials. These are separate runs, not evidence that Node caused the difference.

## Installed bytes

`gh run view 50920565126`: Rust release bundles, completed successfully,
four successful jobs, head `4cee5957666c2bfbbbd032e31bc1d684412871ca`.
The target was this staged commit, not the documentation worktree.
`GIT_NO_REPLACE_OBJECTS=1` throughout. SHA-256 checks:

| Input | Digest |
| --- | --- |
| GitHub artifact 17489027426 zip | `0c2bddf7c5269cc76617f72356f6583b426c130f51e8b8c300cff3398dfd418a` |
| `squeal-linux-x64.sha256.json` | `0566d7d0c5dec143291579339905557898ce099bcff03218b4027ba9f0224deb` |
| `squeal-linux-x64.tar.gz` | `fcf99999b3631aa161b3ea0158055f15ffed225330695ae2e10221ed3c4d18fb` |
| `staged-install.sh` | `634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3` |
| Installed `bin/squeal` | `7c30fccfb434d9d524edac60ab54bdb35af0911b2abce4b85e5bcf10663ee74d` |

The downloaded zip matched GitHub's digest. Both files inside matched the
staged pair byte for byte. The descriptor and manifest named the target
commit and `x86_64-unknown-linux-musl`. Archive and binary sizes and hashes
matched the descriptor. All 46 manifest entries matched size and hash, with
no extra payload. `cmp` against `git show <commit>:install.sh` succeeded.
Each disposable install ran the staged script with `--prerelease --version
0.2.0-beta.7 --release-source <assets> --claude-code --yes`, exit 0. No
daemon was named for shutdown. `squeal --version` printed `0.2.0-beta.7`.

## Fixture and ordering

- Fresh HOME, XDG directories, temp, caches, Git clone A and linked root B
  per trial. Each pair shared one Git common directory, not a result key for
  the edits. Separate sessions used the installed Claude Code hook wrapper.
- Private pool from the configured Proxmox LXC profile only. Existing SSH
  key referenced in place. Configured proxy and CA passed by environment.
  One fixture repository, one pool, `maxLeases: 1`, `keep: 1`, on demand,
  `whenFull: wait`, `whenLost: not-run`, `listWhenDormant: false`, all lanes
  and runners, remote planning and keys. No local pool. Ignored inputs refused.
- Both seeds pinned `"packageManager":"pnpm@12.30.1"` from local `pnpm
  --version`, not the product's pin. Vitest 5.0.3 and ESLint 9.39.1.
  `pnpm install --ignore-scripts --no-frozen-lockfile` created each seed lock.
  The 26 lock had `lockfileVersion: '9.0'` and pnpm specifier/version 12.30.1.
  The floor lock header was not checked separately. Both roots in both trials
  installed locally with `--ignore-scripts --offline --frozen-lockfile`, rc 0.
  Local `node -v` was `v26.13.0` and `v22.19.0` respectively. The floor PATH
  placed the 22 bin directory first and the 26 bin directory second for pnpm.
  No custom `remote.setup` or driver-provided guest cache. The successful
  guest's pnpm executable path and use of Corepack were not observed.
- Lookup-only baseline, edit tier size 2, coverage off. Five Vitest files and
  one node:test file imported `lib/title.mjs`. Each edit broke the empty-title
  fallback with a root-specific value, added an independent passing Vitest
  file and added `grade` with 24 branches and an unused variable. Every test
  checked the managed guest hostname pattern and remote Squeal tree before
  its assertion. Repair restored the fallback with distinct bytes per root,
  simplified `grade` and removed the unused variable.
- SessionStart registered A then B (rc 0). Both showed dormant, no machine.
  Read-only SQLite samples every 250 ms checked results, lint and complexity
  before PostToolBatch, a duplicate poll, then named waits and manual lint.
  No test run or named wait prompted the initial verdicts. No fault injection.

## Node 26.13.0: cold A, queued B, same guest

`status --full` showed the same awake Proxmox LXC, remote planning and Node
`v26.13.0` on both roots. Both failing run IDs in `failed-run-remotes` mapped
`test/reader0.test.ts` to the same LXC. The stored errors contained the
correct root's broken value and expected `untitled`, not a location guard failure.

| Observation | A | B |
| --- | --- | --- |
| Revision 1: seven current, one failure, six passes | 22.20 s from edit | 20.04 s from edit, 10.09 s from A stop returning |
| `status --json --wait 60000 lib/title.mjs` | rc 1, 5 pass, 1 fail | rc 1, 5 pass, 1 fail |
| Revision 2: seven current passes | 1.52 s after repair | 1.52 s after repair |
| Same source wait | rc 0, 6 pass | rc 0, 6 pass |
| `run lint --wait 60000` | rc 1 then 0 | rc 1 then 0 |
| `code lib/complex.mjs` | rc 0, CC 25 then 1 | rc 0, CC 25 then 1 |

B showed `waiting for lease` and `1/1` about 1 s and 5 s after its edit,
and still after A recovered. At the second sample B had zero runs and the
single lease named A. `stop --until-start` on A returned 0 in 1.95 s.
Without another B edit or request, B ran. Its lease named B's distinct root
and worktree ID on the same VMID. No second guest was needed.

For **each** root:

- Four completed runs per revision: three Vitest and one node:test. Revision 1
  recorded six Vitest files including the independent new pass and one
  node:test pass. Revision 2 reran only the six readers. The independent pass
  stayed current from revision 1. Final `status --json`: listed, seven current,
  zero inherited. During each repair six readers went stale. All four source
  waits had six current, zero stale, pending or unknown.
- The first PostToolBatch after failure had one `FAIL` line for the empty-title
  test. The first after repair had one `FAIL -> PASS`. All four immediate
  duplicate polls were empty. All eight hooks exited 0. This checks busy
  session delivery, not idle wake.
- The automatic lint state was fail then pass, stale 0 both times. Stored
  ESLint findings confirmed `no-unused-vars`. The code store recorded CC 25
  over 20 then CC 1. These are separate from test delivery and runner location.

## Node 22.19.0: no test verdict

The guest was provisioned. The first stored failure, 19.406 s after A's
revision 1, was **remote dependency installation**, not a full slot held by B.
The first note included Corepack's download announcement for `pnpm-12.30.1.tgz`.
Both that note and another at 87.276 s contained these details (path shortened):

```text
pnpm install --frozen-lockfile failed on the remote (exit code 1)
Error: Cannot find module '<cache>/corepack/v1/pnpm/12.30.1/bin/pnpm.cjs'
MODULE_NOT_FOUND
Node.js v22.19.0
```

The remote version above came from the error, not a runner handshake.
At the staged commit, `squeal-remote/src/connect/session.rs` opens the
channel and prepares the tree, including `Install`, before `Start` and
`HostStarted`. The failure reached the remote install step. It does not
establish a completed runner handshake or explain the missing module.

At the driver's 105 s observation limit, `status --full` exited 0 but showed
`waiting for lease` and `unreachable`. PostToolBatch was empty. Zero listed
files, checks, runs, results, lint states or complexity states. No stale or
current test evidence. The driver stopped there. No B edit, transfer, named
wait or repair on this trial. No changed manager, bypass or manual retry.

## Ownership and cleanup

The trials ran sequentially. Before each, `pools list --json` showed only
the private pool and zero machines, slots and leases. Read-only pool and
cluster inventories supplied the exclusion set. No existing guest matched
the throwaway repository's name pattern. The exit and prune paths were
checked before creation. On cleanup, the sole detached registry record,
new VMID, LXC name, repository hash and `squeal-managed` description agreed.

| Cleanup | 26 | 22 |
| --- | --- | --- |
| `stop --until-start`, both roots | 0, 0 | 0, 0 |
| Set private `keep` to 0, `pools prune --dry-run` then `pools prune` | 0, 0 | 0, 0 |
| Remaining machines / slots / leases / guest known-host files | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 |
| Task VMID absent from pool and cluster resources | yes | yes |

Both fixture daemon lifetime locks were free. Both stores had cleared the
daemon socket and heartbeat for both roots. No temp or runtime sockets
remained. Both disposable trees, including installs and settings, were removed.
