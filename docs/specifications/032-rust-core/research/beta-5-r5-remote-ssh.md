# Beta.5 follow-up: R5 native remote over real OpenSSH

2026-12-21, 03:39 to 03:50 UTC. Brief: `tasks/beta-5-r5-verify.md`, remote
checks, SSH part: `tasks/beta-5-remote.md` for `ssh` and `command`, R4's
cases repeated on the R5 bundle. No product change. The R4 report,
`beta-5-remote-ssh.md`, is unchanged. Managed providers are in
`beta-5-r5-remote-managed.md`, not here.

## Verdict

No correctness failure. The R5 Linux x64 bundle repeated every R4 result
over a real OpenSSH connection: `ssh` with 9 and 62 readers and `command`
with 9 readers. Every failure named the remote user, and no test process ran
locally. Each run stored a cold automatic failure before any wait or run
request. Both harness hooks delivered it with a task variable that was added
after `squeal start`. A source wait returned `current` `fail` (exit 1) for
every reader, then `current` `pass` (exit 0) after the fix. No reader was
stale. Nothing was left running after `squeal stop`.

New in R5: each wait ended 0.0 to 1.1 s after its last result was stored,
and 16 of 18 waits took between 0.09 and 0.32 s more than a whole second.
That fits R5's once-a-second wait passes. One short local process seen in R5's `command`
run was traced. It is a 60 ms identity probe started by the daemon, not a
test run (see "The local process"). The limits below still apply: one
machine, a loopback sshd, not a second host.

## What was tested

| Item | Value |
| --- | --- |
| Commit | `ac1358675531409db6b34b2889a8a7c0e4ba419e`, checked with `GIT_NO_REPLACE_OBJECTS=1` |
| Bundle | `gh run download 50722575084 -n squeal-linux-x64` after `Bundle (linux-x64)` passed at 03:42:19 UTC (workflow "Rust release bundles", push, head SHA as above) |
| GitHub artifact | id 17405405929, digest `sha256:2bfd30c449bbc9fde49657f2604b91d9bfa456d1477550e81f79633ee7dcb034`, 16,177,455 bytes (the zip GitHub stores) |
| Descriptor | version `0.1.812`, `x86_64-unknown-linux-musl`, tag `squeal--v0.1.812`, commit as above |
| Archive | sha256 `abd36bc1462026fd36bd6c393e204a0c6e36b27cfa5fae2e304e9e2b5feb3eaa`, 16,213,330 bytes, equal to the descriptor on this host and again inside the sandbox |
| Binary | `bin/squeal` sha256 `c5a8929fa633c45d6b459d4d34acea56a78dfe67be61f8e4b1ba860821043c70`, equal to `binarySha256`, on both sides |
| Repository check | `pnpm exec tsx scripts/package-rust-bundle.ts --verify` and `--extract`: exit 0 |
| `squeal --version` | `0.1.812`, the candidate's root package stamp |

The tested binary is the R5 candidate built from this commit. It is not a
published `squeal--v0.2.0-beta.5` asset. The product delta from R4
(`6f326fb8652b`) is the `status --wait` pacing
(`rust/crates/squeal-cli/src/status_wait/`) and a five-line hook change. The
store, remote and provider code did not change, so R4's scenario applies
unchanged.

## Setup

Same as R4 (`beta-5-remote-ssh.md`, "Setup"), with these differences:

- **Sandbox.** One new boat.dev sandbox, `--no-env`, `default` type,
  4 vCPU, but BogoMIPS 8583.8 (the Ryzen 9 9950X class). R4 ran on the
  7100.0 Zen 5 EPYC class. Timings are therefore not comparable with R4's.
  No account secret, credential or SSH agent was forwarded. No setting on
  this host changed. The sandbox was deleted afterwards.
- **Node.** Both sides ran Node 26.13.0 from the official tarball, checked
  against `SHASUMS256.txt`. The image's own Node is now 24.22.1. The sshd
  `SetEnv PATH` put 26.13.0 first for the remote login, which reported
  `v26.13.0`.
- **Same identities and transport as R4.** The remote was a separate Unix
  user, `sqrunner`, which could not list the local home (mode 0750,
  `Permission denied`). OpenSSH 9.6p1 `sshd` ran unprivileged on loopback
  with a fresh host key, public-key login only, no PAM and no forwarding.
  The client used a pinned `known_hosts`, `IdentitiesOnly`,
  `IdentityAgent none` and `BatchMode`.
- **Scripts.** R4's four scripts were copied unchanged to a fresh scratch
  directory: `boat-setup.sh`, `make-fixture.sh`, `scenario.py` and
  `command-hooks.sh`. A diagnostic copy, `scenario-trace.py`, changes only
  the process sampler (see "The local process"). Each scenario used a newly
  built fixture with an empty store. The remote npm cache was empty before
  the first scenario only, as in R4.

## Results

One repetition each, in this order. Times are from the driver's monotonic
clock.

| | `ssh`, 9 readers | `ssh`, 62 readers | `command`, 9 readers |
| --- | --- | --- | --- |
| `squeal start` | exit 0, 235 ms | exit 0, 295 ms | exit 0, 339 ms |
| SessionStart, both harnesses | `registered at revision 0`, exit 0 | same | same |
| Edit to stored cold failure, no wait or run | 4.54 s, revision 1 | 3.52 s, revision 1 | 3.79 s, revision 1 |
| PostToolBatch / PreInvocation | `FAIL`, "ran as sqrunner@`<sandbox>`", 81 / 97 ms | `FAIL`, same, 54 / 52 ms | `FAIL`, same, 69 / 81 ms |
| Plain `status` after the cold failure | `Known failures: 1`, `not current: 9 of 10 test files (9 unknown)` | `1`, `62 of 63 (62 unknown)` | `1`, `9 of 10 (9 unknown)` |
| Cold fix wait | exit 0, 1172 ms, 1 current | exit 0, 1319 ms | exit 0, 1205 ms |
| Source wait after the break | exit 1, 3.20 s, 9 of 9 `current` `fail`, all 10 files current | exit 1, 12.70 s, 62 of 62 `current` `fail`, all 63 current | exit 1, 4.22 s, 9 of 9, all 10 current |
| Store after the break | 9 readers, all `fail` at revision 3 | 62, all `fail` at revision 3 | 9, all `fail` at revision 3 |
| Source wait after the fix | exit 0, 3.20 s, 9 of 9 `current` `pass` | exit 0, 10.82 s, 62 of 62 | exit 0, 3.22 s, 9 of 9 |
| Store after the fix | 9 `pass` at revision 4 | 62 `pass` at revision 4 | 9 `pass` at revision 4 |
| Hooks after the fix | "9 checks recovered (FAIL -> PASS)" | "62 checks recovered" | "9 checks recovered" |
| `ps` while serving | `host vitest … remote ssh … sq-remote, awake` | same | `host vitest … remote command … cmd:boat-loopback, awake` |
| `squeal stop` | exit 0, 106 ms | exit 0, 155 ms | exit 0, 111 ms |
| Peak runner processes, local / remote | 0 / 5 | 0 / 6 | 1 / 5 (the identity probe, below) |
| New SSH logins | 11 | 17 | 11 |
| Squeal or runner processes after stop, any user | none | none | none |

Each failing reader's line in the wait output ended `observed at revision 3,
current`. The pass wait said `no known failures; 9 test files, each with a
current result` (62 for the larger fixture). The cold failure's evidence line
said `recorded just now on remote sq-remote` (`cmd:boat-loopback` for
`command`). The `Remote:` line read `pool boat-ssh: ssh sq-remote: awake;
background, edit, slow and group runs of vitest, node-test, pytest, jest;
planning remote; environment remote-key (linux/x64, Node v26.13.0); proven
at …`. With `lookup-only`, the readers had no result before the source
edit, and status said they were unknown rather than passing.

How the source edits were split into runs, from the store:

| Fixture | Revision 3 (`fail`) | Revision 4 (`pass`) |
| --- | --- | --- |
| `ssh`, 9 | 4 + 5 readers, two runs 1.6 s apart | 4 + 4 + 1 |
| `ssh`, 62 | 4 + 4 + 50 + 4 | 4 + 50 + 4 + 4 |
| `command`, 9 | 4 + 4 + 1 | 4 + 5 |

Every run's readers carried the revision the wait named. No reader result
from an older revision was counted as current.

The `command` hook log showed one `acquire` with `SQUEAL_NODE_VERSION`,
`SQUEAL_REPO_KEY`, `SQUEAL_WORKTREE_ID` and `SQUEAL_WORKTREE_ROOT`. There
was one `release` at daemon exit, which also carried `SQUEAL_MACHINE_ID`,
`SQUEAL_MACHINE_STATE` (the `state` that `acquire` returned) and
`SQUEAL_RELEASE_REASON`. No `wake` or `sleep` ran. This matches R4.

### When each wait returned

The store's `recorded_at` for the last result of the wait's revision was
compared with the wait's end. The driver's clock was mapped onto it through
the cold failure's own `recorded_at`. The driver polls the store every
250 ms, so each figure is a range.

| Wait | `ssh`, 9 | `ssh`, 62 | `command`, 9 |
| --- | --- | --- | --- |
| Cold fix | 0.57 to 0.83 s | 0.40 to 0.66 s | 0.43 to 0.69 s |
| After the break | 0.83 to 1.09 s | 0.36 to 0.62 s | 0.75 to 1.01 s |
| After the fix | 0.03 to 0.29 s | 0.39 to 0.65 s | 0.26 to 0.52 s |

Every wait returned within about one second of its last stored result. No
wait returned before all of its readers were current. Across the six runs,
including the traced ones below, 16 of the 18 waits took 0.09 to 0.32 s
more than a whole second: 1.09 to 1.32 s, 2.10 to 2.11 s, 3.20 to 3.22 s,
and 4.22 s. The two 62-reader source waits, 10.82 s and 12.70 s, did not.
This fits R5's change to one pass a second with a budgeted last pass. R4's waits
took 0.37 to 8.21 s with no such clustering. The gap between the last result
and the wait's end was under 1.1 s here. In the 62-reader break the
50-reader batch was stored 8.2 s after the preceding batch. That interval
precedes the final wait check. Different machines and no internal pass
traces prevent attributing the difference from R4 to a particular cause.

### The local process

The first `command` run's sampler saw one local process:
`node … dist/cli/runner-host.mjs runner-host <runtime dir>/squeal/owners-…`.
R4's sampler, every 200 ms, had seen none. Pass results carry no user name,
so this needed ruling out as a local fallback.

`scenario-trace.py` runs the same scenario with a sampler every 50 ms. It
records pid, parent pid, first and last sighting, and every descendant of a
local `runner-host`. Three more runs on fresh fixtures, `command`, `ssh`,
`command`, all passed every step above. Their waits took 1.09 to 2.11 s.
Each showed the same single local process:

| Run | First seen | Last seen | Arguments | Children |
| --- | --- | --- | --- | --- |
| `command` | 0.449 s | 0.507 s | `runner-host <runtime dir>/owners-…/registration-… --runner node-test` | none |
| `ssh` | 0.427 s | 0.483 s | same | none |
| `command` | 0.541 s | 0.541 s | same | none |

It runs during or just after `squeal start`, 0.06 to 0.19 s before the
first edit, for about 60 ms. Its working directory is the daemon's private registration
directory, not the repository. It starts no Vitest process. The source shows
the reason: `rust/crates/squeal-engine/src/assembly/remote/mod.rs` starts a
`node-test` runner host in the daemon's temp directory only to read the local
machine (`MachineCore`) and the keying identity, then closes it. It happens
for `ssh` too. R4's coarser sampler missed it in all three runs, and R5's
caught it once. No local Vitest or other runner process appeared in any of
the 1,110 samples across the six runs.

How we know the tests ran remotely, not locally:

- Every failure text named `sqrunner`.
- No local test process appeared in any sample: 95, 170 and 96 samples at
  200 ms, then 248, 230 and 271 at 50 ms.
- The remote user's sshd accepted 11 to 17 new logins per scenario, 5 to 8
  in the traced runs.
- The remote tree and its npm install were under `sqrunner`'s home
  (`~/.squeal-remote` 46 to 47 MB, holding `squeal/0.1.812` and `trees`).

## Cleanup

- After each `squeal stop` and 3 s, no `squeal`, `runner-host` or `vitest`
  process remained for any user.
- After all six runs, nothing matching `squeal`, `runner-host`, `vitest` or
  the tested Node binary ran for any user. The fixture sshd was then stopped.
  `sqrunner` had no process left.
- The sandbox was deleted. `boat list` no longer shows it. Other sandboxes
  in the account belonged to sibling tasks and were not touched.
- On this host, only `squeal --version` ran from the unpacked bundle. No
  daemon was started, and no installed plugin or live configuration was
  read or changed.

## Limits

R4's limits all still hold:

- one machine with a loopback sshd;
- no failure paths: no lost host, so `whenLost: not-run` was configuration
  only;
- no idle sleep, `wake`, `sleep` or `prune`;
- the same Node on both sides, so `remote-key` and not `match-local`;
- synthetic hook payloads with one added task variable;
- a Vitest-only fixture whose readers fail or pass together;
- one repetition per scenario.

Also:

- **A different CPU class from R4.** Every timing comparison with R4 mixes
  the machine with the code. Only the wait-to-last-result gaps compare
  within this run.
- **The pacing reading is indirect.** The 16 waits just over a whole second
  and the under-1.1 s gaps fit one pass a second. The wait's internal pass log
  was not read.
- **Trace runs are diagnostic.** `scenario-trace.py` changes only the
  sampler. Its three runs are extra repetitions, not part of the R4 case
  list.

## Reproduce

The scripts are kept outside the repository with R4's: the four R4 scripts
unchanged, plus `scenario-trace.py`. They contain no credential. Follow the
R4 steps. Then run
`scenario.py --bin <bundle>/bin/squeal --fixture <dir> --readers N
--provider ssh|command --label <name> --work <dir>` on a fresh fixture from
`make-fixture.sh <dir> N`. Raw logs contain sandbox paths and host names, so
they stay outside the repository.

Sandbox cost: 588 s on `default`, $0.00588, before deletion.
