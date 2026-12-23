# Beta.7 425: listing and recovery on a mixed remote workload

2026-12-21, 15:27 to 16:45 UTC (observed). Brief: `tasks/beta-7.md`, row 425. Researcher,
no product change. The report names symptoms only. This file separates what
reproduced, what recovered and what did not reproduce.

## Verdict

Neither version lost a listing. Both of the following were reproduced on the
published beta.6 and on the checkpoint, with the same results and timings,
and without any connection loss:

1. **Edits during discovery hold back the first listing (initial pending).**
   The remote Vitest config took 35 s to load. While edits arrived every
   10 s for 120 s, one worktree's remote Vitest host started at 41, 77 and
   113 s and published no list. That is a 36 s cadence: one list time, not
   the 10 s edit gap. These runs do not show what ended each attempt, or
   whether each edit restarts the list. The other worktree in the same
   clone listed at 40 s. Both versions published 29 s after the last edit,
   at revision 13, inside one list time. Discovery stalled; it was not
   lost.
2. **A quiet re-list after the idle host exit stalls lint and waits.**
   Runner hosts exit 120 s after the last run, while status still says
   `awake`. The next request starts them again, and the remote lists again
   (35 s here).
   - `squeal run lint --wait 20000` then returned exit 3 after 20.0 s with
     `No verdict: run failed for <worktree> unexpected end of file`. That is
     the EOF reported in the field.
   - The other worktree's identical command, started straight after, timed
     out instead: `the deadline passed before the daemon answered the
     request`.
   - Named waits on unchanged, already current files took 16.6 to 17.0 s,
     and timed out at 30 s on the first try.

   An expiring 20 s request during a known 35 s re-list is expected. The
   generic EOF on that expiry is poor reporting: nothing was lost and the
   socket was fine. It is distinct from a lost socket.

**After quiescence nothing stays stuck beyond its budget** in either
version:
- the list published inside one list time after the last edit;
- waits after an idle exit settled in 17 s;
- every loss recovered after one 60 s rest.

The one failure that persists after quiescence is item 3.

3. **Native `run lint --wait` has no verdict at rest.** In both native
versions, with hosts awake and a lint finding stored, `squeal run lint
--wait 20000` returned exit 3 in about 90 ms: `Group lint has no verdict:
the lint store cannot be read or the provider failed / No lint checks of
group lint to lint at revision N: none is pending`. `squeal lint` listed the
finding at the same moment. In the same run, stable 0.1.812 answered exit 1
`Group lint completed: lint findings in 1 of 6 files` in one worktree, and
exit 0 `no lint findings in 5 files` in the other. This is a regression
from stable.

Connection losses recovered in every run:
- after a killed guest (RST, ssh 255);
- after a silent blackhole, ended by the Proxmox keepalive (ssh 255 after
  45 to 61 s);
- on a fresh replacement and on the same guest once it was healthy again.

Each loss cost one 60 s pool rest (`UNAVAILABLE_RETRY_MS`) and then listed.
A named wait inside that gap returned exit 3 by design, with `tests not
listed: remote dormant, waiting for a lease (guests unreachable)`. Requests
during the outage returned at once: `daemon refused the request
(Unavailable)`. Nothing ran locally (0 local runner processes in every
sample). No restart loop appeared on a healthy replacement without edits.

## Questions

| Question | Answer | Tag |
| --- | --- | --- |
| Where does a single attempt fail first? | No hard failure. The first failing transition is initial pending: while edits continue, the remote list (35 s) never publishes, and the host restarts on a 36 s cadence. It publishes after the last edit. Separately, native `run lint --wait` has no verdict at rest. | verified by experiment, beta.6 and checkpoint |
| Lost listing, stalled publication, or lost client reply? | Stalled publication, not a lost listing. A client reply goes missing in the EOF case: the lint request expired during a quiet re-list and got EOF instead of a deadline message. | verified by experiment |
| Repeated host starts about a minute apart? | Remote Vitest host starts every 36 s (one 35 s list plus about 1 s) while edits keep coming, and once per request after each 120 s idle exit. A minute fits a list of about 60 s. No timer-driven restart on a healthy guest without edits. | verified by experiment; minute-length list inferred |
| Named waits returned 3? | Yes, in three cases: inside a loss gap (60 s rest plus listing); during initial pending; and after an idle exit when the re-list is longer than the wait. | verified by experiment |
| Manual lint EOF, test request timed out? | Reproduced with `squeal run lint --wait 20000` after an idle exit: EOF in one worktree, deadline in the other. | verified by experiment |
| Guest reuse vs fresh guest | Both recovered the same way: fresh g3 after a kill, and the same g2 after the blackhole was lifted (sticky provider). | verified by experiment |
| Single vs two worktrees | Discovery is per worktree inside one clone daemon. Each worktree had its own guest and hosts. A stall in one did not hold back the other. | verified by experiment |
| Stable 0.1.812 | See "Stable". | verified by experiment |

## Setup

- **Packages.**
  - Beta.6: the published Linux x64 archive (sha256 `8209fd…c418`), installed
    with its tagged `install.sh --prerelease --version 0.2.0-beta.6
    --release-source <dir> --yes` over a stable 0.1.812 Claude Code HOME,
    with the harness CLIs on PATH, so the plugin hooks became native.
  - Checkpoint `662076ccf4`: built in a separate disposable Boat as
    `rust-release.yml` does (musl, `crt-static`, `package-rust-bundle.ts`
    pack and `--verify`). Archive sha256 `e66ef639…95d8`, binary
    `38ec44f6…40ff`, stamp `0.1.812`. Installed with the checkpoint's
    `install.sh --native --version 0.1.812 --release-source`.
  - Stable: the 0.1.812 plugin tree as in `beta-6-package.md`.
- **Sandbox.** One `--no-env` Boat, 8 vCPU, BogoMIPS 8583.8, Node 26.13.0
  checked against `SHASUMS256.txt`. Every Squeal command ran under `env -i`
  with an isolated HOME, `TMPDIR` and XDG directories. Nothing ran on the
  operator's host and no live pool was touched.
- **Guests.** Three Unix users `sqg1..3`, each with its own unprivileged
  OpenSSH sshd on `127.0.0.1:2231..2233`. Logins used keys only, with a
  pinned host key and `BatchMode`. A `command` pool emulates a managed
  provider: each `acquire` hands out a guest no lease holds, and a lost
  guest is never handed out. In `sticky` mode it re-wakes the worktree's
  own guest. `sshArgs` add Proxmox's `ServerAliveInterval=15` and
  `ServerAliveCountMax=3`
  (`squeal-remote/src/providers/proxmox/state.rs:120`).
  - Kill: SIGKILL every process of the guest user.
  - Blackhole: an iptables DROP on that guest's loopback port only, inside
    the sandbox.
  - The pool used `lanes`/`runners: all`, `planning: remote` and
    `whenLost: not-run`, keyed by the fixture's origin URL, so both linked
    worktrees used it.
- **Workload.** One clone and two simultaneous linked worktrees:
  - Vitest 5.0.3 with 7 test files, including the empty-title test;
  - `node:test` project `unit` with 3 files;
  - ESLint 9.39.1 recommended, `lint.enabled`.

  Worktree a breaks the empty title, adds a passing `test/new.test.ts`
  and a file with an unused variable. Worktree b breaks the node:test
  helper. The slow variant makes `vitest.config.ts` wait 35 s on guest
  users only, standing in for a large project's remote Vitest start.
- **Driver.** One Python process per run.
  - A `ps` sampler (250 ms) logs every new guest process and every local
    runner.
  - `squeal status` runs every 10 s per worktree.
  - Hooks run through the installed `hooks.json` commands.
  - The store is read only.
  - The provider log records every acquire, wake and release.
  - Observation lasted 130 to 200 s after the edits, more than two 60 s
    lease heartbeats.

## Results

Times are seconds from the driver's start, one run each.

| Run | beta.6 | checkpoint |
| --- | --- | --- |
| Plain, no loss | listed, tests ran remotely, complexity reported (first fixture, before the lint file was added) | listed within 6 s; tests ran remotely; lint finding and complexity reported |
| Kill guest of worktree a at its first host | rest 60 s, acquire g3, listed at about 68 s; wait in gap exit 3 | same; wait stderr `remote wake not confirmed: daemon request refused: Unavailable` |
| Blackhole, keepalive, same guest healthy at 75 s | ssh lost at +45 s and +61 s (two runs), rest 62 s, re-acquire g2, listed at 131 s; other worktree unaffected | listed at 131 s |
| Slow guest, no edits during discovery | listed 39 s | listed 38 s |
| Slow guest, edit every 10 s for 120 s | worktree a: host starts 41.6, 77.6, 113.6 s, no list; listed 150.0 s (29 s after last edit) | host starts 41.0, 77.1, 113.1 s; listed 149.9 s |
| `run lint --wait 20000`, hosts awake | exit 3 in 89 to 98 ms, "lint store cannot be read or the provider failed" | same, 92 to 96 ms |
| `run lint --wait 20000` after idle exit | a: exit 3, 20.0 s, `unexpected end of file`; b: exit 3, 20.0 s, deadline | a and b: `unexpected end of file` (quiet run); a EOF, b deadline (storm run) |
| `status --wait` on current files after idle exit | exit 1 after 16.8 to 17.0 s (30 s budget) | exit 1 after 16.6 to 16.9 s |
| `run lint` / `run --fast --wait` during outage | exit 3 at once, `daemon refused the request (Unavailable)` | same |

Hook latency: the first PostToolBatch after an idle exit took 1.6 to 2.0 s
in both versions, at the hook's 2 s deadline. During a slow re-list it
returned empty. Other hooks took 10 to 80 ms.

## Stable

Stable 0.1.812 with the same slow guest, two worktrees and no edits during
discovery:
- **Listing:** both worktrees listed at 42 s.
- **Idle:** the runner hosts stayed up from 1.7 s to the stop at 250 s. They
  did not exit at idle, so no re-list followed.
- **Lint:** `squeal run lint --wait 20000` answered with a verdict both at
  46 s and at 248 s: exit 1 `lint findings in 1 of 6 files` and exit 0 `no
  lint findings in 5 files`, in 236 to 304 ms.
- **Waits:** waits after 200 s settled in 0.3 to 0.4 s.

Both behaviours in Verdict items 2 and 3 are therefore new in the native
builds. The stable edit-storm and blackhole runs had not finished when the
parent asked to wrap up. They are not reported.

## Code points (read in source code, `662076ccf4`; beta.6 the same unless named)

- Remote discovery submits `TestFiles` with a timeout of max(30 s, 300 s),
  then `Environment` and per-file `Closure` at 30 s
  (`squeal-engine/src/assembly/remote/discover.rs:21-30`, `:53-170`). It
  publishes only when every host's part completes
  (`assembly/drive.rs:276-283`). An error retires every host and retries
  after 1 s (`drive.rs:39-60`).
- The pool rests 60 s after a failed connect (`lease_wait.rs:15`,
  `pool_router/walk.rs:82-88`). The lane backs off 30, 60, 120, 300 and
  600 s (`lane/lifecycle.rs:257`).
- Hosts retire after `QUIET_AFTER` = 120 s
  (`squeal-daemon/src/service/mod.rs:44`, `assembly/quiet.rs`).
- `unexpected end of file` is Rust's `UnexpectedEof` from the daemon socket
  when the daemon closes without a reply (`squeal-daemon/src/socket/
  transport.rs:96`). Among the causes: the request deadline passing before
  or after handling (`socket/desk.rs:199`, `:214`). `squeal run` prints it
  as `No verdict: run failed for <root>: …` (`squeal-cli/src/run/mod.rs:
  180-200`). That matches what was seen: the reply was never sent, but no
  connection was lost.

## Regression tests to write before a repair (proposals)

1. **Initial pending.** Use a remote runner whose `TestFiles` takes longer
   than the edit gap, and edits every gap for N gaps. Record what ends each
   attempt: an edit, the call's own deadline, or a stale result discarded
   at the end. After the last edit, expect publication within one list
   time plus 2 s. Then decide whether an unfinished initial `TestFiles`
   should survive edits.
2. **Deadline, not EOF.** Use a host closed by quiet and a `TestFiles` slower
   than the request. `squeal run lint --wait 20000` must name the deadline
   (or the re-list), not `unexpected end of file`, and exit 3.
3. **Lint group verdict.** With a stored lint finding at the current
   revision and an awake host, `squeal run lint --wait 20000` must exit 1
   with the finding, as stable 0.1.812 does. It must not say "lint store
   cannot be read".

## Limits

- Loopback guests on one machine. No network latency, provider API or real
  Proxmox guest.
- The slow list was a delay injected into the Vitest config on the guests
  only, not a real large project. The 60 s field cadence is inferred from
  the 36 s cadence with a 35 s list, not measured.
- One run per cell. No Node 22.19 runs: the questions are protocol timing,
  and both sides ran Node 26.13.0.
- Stale stable daemons pruning other machines (worker .102) were not
  tested here.
- The checkpoint carries stamp 0.1.812, the same as stable. Its remote
  cache `~/.squeal-remote/squeal/0.1.812` would share a name with a stable
  TypeScript host on the same guest. Guests were wiped before every run, so
  this was not exercised.

## Reproduce

The scripts live outside the repository in the researcher's scratch
directory (`squeal-beta7-listing-99b7d27a/scripts`) and are published as task
artifact `fec6337a` (`beta7-425-harness.tgz`, sha256 `b2f542b8…d3f9`, with a
path-free `summaries.txt` of all 15 runs). They are `boat-setup.sh`, `guestctl.sh`, `guests.sh`,
`make-fixture.sh` (`SLOWCFG_MS`), `iso-install.sh`, `scenario-mixed.py`,
`run.sh`, `chain2.sh` and `summarize.py`. In a fresh `boat new --no-env`
sandbox:

1. Run `boat-setup.sh`.
2. Run `iso-install.sh <iso> beta6|<installer> [<release dir>] [<version>]`.
3. Run `SLOWCFG_MS=35000 bash scripts/run.sh <label> <iso> --lose none
   --storm 10 --storm-for 120 --observe 200 --list-wait 240`, or
   `--lose host --loss-kind down|drop --early --mode fresh|sticky
   --recover-after 75`.
4. Run `summarize.py <logs> <label>` for a path-free digest.

Raw logs contain sandbox paths and stay with the scripts.
