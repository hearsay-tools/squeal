# Beta.5 follow-up: native remote over real OpenSSH

2026-12-20, 22:47 to 22:55 UTC. Brief: `tasks/beta-5-remote.md`, SSH part,
plus the `command` provider. No product change. Managed providers are in
`beta-5-remote-managed.md`, not here.

## Verdict

On this setup the native Linux x64 bundle ran every remote step correctly
over a real OpenSSH connection: `ssh` with 9 and 62 readers and `command`
with 9 readers. Every result came from the remote identity, and no runner process
started locally. Each run recorded a cold automatic failure before any wait
or run request. Hooks registered and delivered it under a task variable
added after `squeal start`. A source wait returned `current` `fail` (exit 1)
for every reader, then `current` `pass` (exit 0) after the fix. No
correctness failure was found. The limits below matter: this was one
machine with a loopback sshd, not a second host.

## What was tested

| Item | Value |
| --- | --- |
| Commit | `6f326fb8652b40d28c030305910078032ebabfff` (`cand/032-beta5-fixes-r4`), checked with `GIT_NO_REPLACE_OBJECTS=1` |
| Bundle | `gh run download 50690513555 -n squeal-linux-x64` after `Bundle (linux-x64)` passed (workflow "Rust release bundles", push) |
| Descriptor | version `0.1.812`, `x86_64-unknown-linux-musl`, commit as above |
| Archive | sha256 `2e96513888aae0b1e225fd3932c41ef1773364f2a607348c12c2c038ab5436b3`, 16,214,119 bytes, equal to the descriptor here and again inside the sandbox |
| Binary | `bin/squeal` sha256 `a6a66b984736e0c761a396e4e2246990e49ad6c8ab7934940fdd12b6bb0c489f`, equal to `binarySha256` |
| Repository check | `pnpm exec tsx scripts/package-rust-bundle.ts --verify` and `--extract`: exit 0 |
| `squeal --version` | `0.1.812`, the candidate's root package stamp, not a `0.2.0-beta.5` stamp |

The tested binary is the R4 candidate built from this commit. It is not the
published `squeal--v0.2.0-beta.5` asset.

## Setup

- **Sandbox.** One new boat.dev sandbox created with `--no-env`:
  `default` type, 4 vCPU, BogoMIPS 7100.0 (the `f26-m2` Zen 5 EPYC class).
  No account secret, credential or SSH agent was forwarded. No setting on
  this host changed. The sandbox was deleted afterwards.
- **Identities.** The local side ran as the sandbox's `user`. Its HOME,
  `TMPDIR`, `XDG_RUNTIME_DIR`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` and
  `XDG_CONFIG_HOME` were fresh directories for each scenario, and the
  environment was built with `env -i`. The remote was a separate Unix user,
  `sqrunner`, with its own home. That user could not read the local tree,
  because the local home is mode 0750 (`sudo -u sqrunner ls` was refused).
- **Transport.** OpenSSH 9.6p1 `sshd`, started as the unprivileged
  `sqrunner` and bound to `127.0.0.1:2222`. It used a fresh host key,
  public-key login only, no PAM, and no agent, TCP or X11 forwarding. The
  client used a fresh Ed25519 key and an `ssh -F` config with
  `IdentitiesOnly`, `IdentityAgent none`, `BatchMode` and
  `StrictHostKeyChecking yes` against a pinned `known_hosts`. Squeal got
  this config through `providerConfig.args: ["-F", <config>]`.
- **Node.** Both sides ran Node 26.13.0 from one official tarball, checked
  against `SHASUMS256.txt`. The sshd `SetEnv PATH` put it first for the
  remote login. Without that, the remote login found the image's Node 20.20.2.
- **Fixture.** A synthetic repository with `vitest` 5.0.3 and a
  `package-lock.json`. `src/core.ts` exports `base() = 1`. Tests
  `test/r01..rNN.test.ts` import it, with no namesake. `test/cold.test.ts`
  is independent. Each assertion message names `os.userInfo().username`.
  Config: `{"baseline":{"onStart":"lookup-only"},"stop":{"waitMs":0}}`.
  No real repository, config or credential was copied.
- **Pools.** One pool per scenario: `lanes: "all"`, `runners: "all"`,
  `planning: "remote"`, `whenLost: "not-run"`, and a one-pool stack for the
  fixture's real path. Start was left at the default, eager for one `ssh`
  or `command` pool. `environmentMode` was left at its default and resolved
  to `remote-key (linux/x64, Node v26.13.0)`. The `command` pool's
  `acquire`, `wake`, `sleep` and `release` were one logging script. Its
  `acquire` printed
  `{"v":1,"id":"boat-loopback","destination":"sq-remote","sshArgs":["-F",<config>]}`.
- **Driver.** One Python process per scenario. It stayed alive throughout,
  so the hook owner was a persistent non-shell parent. Before each scenario
  it deleted the remote Squeal cache (`~/.squeal-remote`). The remote npm
  cache was empty before the first scenario only. A 200 ms `ps` sampler
  counted runner processes (`node` with `vitest`, `runner-host` or
  `squeal` in the arguments) per user. Hooks were called as
  `squeal hook claude-code session-start|post-tool-use` and
  `squeal hook antigravity session-start|pre-invocation`, with synthetic
  JSON on stdin.

## Steps per scenario

1. `squeal start` with the base environment.
2. SessionStart for both harnesses, with `HSQ_HANDOFF_FILE` added. That
   variable is absent from the `start` environment.
3. Edit `test/cold.test.ts` to expect 2. Then read the store read-only
   until a `fail` result appears. No status, wait or run is called.
4. Claude Code `PostToolBatch` and Antigravity `PreInvocation`. Then plain
   `status` and `ps`.
5. Restore the cold test, then `status --wait 60000 test/cold.test.ts`.
6. Make `base()` return 2, then `status --wait 60000 src/core.ts`. Read
   the store, then call both hooks.
7. Restore `base()`, then `status --wait 60000 src/core.ts`. Read the
   store, call both hooks, then `ps`.
8. `squeal stop`. Then list processes for every user, count the sshd
   `Accepted publickey` lines and stop the sampler.

## Results

Times are from the driver's monotonic clock, one repetition each.

| | `ssh`, 9 readers | `ssh`, 62 readers | `command`, 9 readers |
| --- | --- | --- | --- |
| `squeal start` | exit 0, 207 ms | exit 0, 207 ms | exit 0, 193 ms |
| SessionStart, both harnesses | `registered at revision 0`, exit 0 | same | same |
| Edit to stored cold failure, no wait or run | 3.02 s, revision 1 | 3.01 s, revision 1 | 2.26 s, revision 1 |
| PostToolBatch / PreInvocation | `FAIL`, "ran as sqrunner@`<sandbox>`", 49 / 39 ms | `FAIL`, same, 34 / 29 ms | `FAIL`, same, 29 / 28 ms |
| Cold fix wait | exit 0, 477 ms, 1 current | exit 0, 760 ms | exit 0, 365 ms |
| Source wait after the break | exit 1, 2.55 s, 9 of 9 `current` `fail`, all 10 files current | exit 1, 8.21 s, 62 of 62 `current` `fail`, all 63 current | exit 1, 2.08 s, 9 of 9, all 10 current |
| Store after the break | 9 readers, all `fail` at revision 3 | 62, all `fail` at revision 3 | 9, all `fail` at revision 3 |
| Source wait after the fix | exit 0, 2.34 s, 9 of 9 `current` `pass` | exit 0, 6.43 s, 62 of 62 | exit 0, 1.79 s, 9 of 9 |
| Store after the fix | 9 `pass` at revision 4 | 62 `pass` at revision 4 | 9 `pass` at revision 4 |
| Hooks after the fix | "9 checks recovered (FAIL -> PASS)" | "62 checks recovered" | "9 checks recovered" |
| `ps` while serving | `host vitest … remote ssh … sq-remote, awake` | same | `remote command … cmd:boat-loopback, awake` |
| `squeal stop` | exit 0, 104 ms | exit 0, 100 ms | exit 0, 107 ms |
| Peak runner processes, local / remote | 0 / 5 | 0 / 6 | 0 / 5 |
| New SSH logins | 11 | 17 | 11 |
| Squeal or runner processes after stop, any user | none | none | none |

What the stored rows show at revision 3, 9-reader `ssh`: the edit tier ran
4 readers (`runner.tierSize` defaults to 4), in run `-3`. The other 5 ran
in run `-4`, 25 ms later at the same revision, before the wait returned.
Every reader's verdict was `observed at revision 3, current`. No stale
reader appeared in any wait. Plain `status` after the cold failure said
`Known failures: 1; not current: 9 of 10 test files (9 unknown)`. With
`lookup-only`, the 9 readers were never run, and status named that rather
than calling them passing. Its `Remote:` line read `pool boat-ssh: ssh
sq-remote: awake; background, edit, slow and group runs of vitest,
node-test, pytest, jest; planning remote; environment remote-key
(linux/x64, Node v26.13.0); proven at …`. The cold failure's evidence line
said `recorded just now on remote sq-remote`.

The `command` hook log showed exactly one `acquire` with
`SQUEAL_NODE_VERSION`, `SQUEAL_REPO_KEY`, `SQUEAL_WORKTREE_ID` and
`SQUEAL_WORKTREE_ROOT`. It showed one `release` at daemon exit, which also
carried `SQUEAL_MACHINE_ID`, `SQUEAL_MACHINE_STATE` (the `state` returned
by `acquire`) and `SQUEAL_RELEASE_REASON`. No `wake` or `sleep` ran.

How we know the tests ran remotely, not locally:
- Every failure text named `sqrunner`.
- The sampler saw no runner process under the local user in 270 samples.
- The remote user's sshd accepted 11 to 17 new logins per scenario.
- The remote tree and its npm install were under `sqrunner`'s home
  (`~/.npm` 17 MB, `~/.squeal-remote/squeal/0.1.812` and `trees/`).

The local fixture had `node_modules`, so a local fallback was possible,
and `whenLost: not-run` would have shown one as not run.

## Limits

- **One machine.** The sshd listened on loopback in the same VM. The SSH
  transport, the identity, home and file permissions were real. Network
  latency, packet loss, NAT, a different kernel or CPU, and host-key
  changes were not tested. Timings carry no network cost and are not
  comparable to a LAN or cloud host.
- **No failure paths.** No connection was cut and no host was lost, so
  `whenLost: not-run` stayed configuration only. Idle sleep, `remote
  sleep`, `wake` and `prune` were not exercised.
- **Same Node on both sides.** The environments matched by construction.
  The default resolved to `remote-key`, because the stack has no `local`
  pool. `match-local` was not tested.
- **Warm npm cache after the first scenario.** Only the first `ssh`
  scenario ran with an empty remote npm cache. The other two cleared
  Squeal's remote cache only.
- **Synthetic hooks.** Hook payloads were synthetic JSON, not real Claude
  Code or Antigravity sessions. Only one task variable was added.
- **Narrow fixture.** Vitest only, one source file, readers that all fail
  or pass together.
- **Single runs.** One repetition per scenario. The 62-reader timings
  cover all readers of one source edit, not a benchmark.

## Reproduce

The scripts are kept outside the repository: `boat-setup.sh` (identity,
sshd, client config), `make-fixture.sh <dir> <readers>`, `scenario.py` and
`command-hooks.sh`. They contain no credential. Run them in a fresh
`boat new --no-env` sandbox after installing a Node tarball under
`/opt/node`. Then run `scenario.py --bin <bundle>/bin/squeal --fixture <dir>
--readers N --provider ssh|command --label <name> --work <dir>`. The parent
coordinator collects the scripts. Raw logs contain sandbox paths and host
names, so they stay outside the repository with the scripts.

Sandbox cost: 386 s on `default`, $0.00386.
