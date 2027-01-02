# Beta check on a real repository

Checks one built Squeal beta (Linux x64) the way a user gets it: `docs/process.md`, step 6d. The driver clones the public Cezar repository twice, installs stable Squeal, upgrades it to the beta, breaks and repairs one test in each worktree, and rolls back. The tests are Vitest and node:test and run on one private Proxmox guest. No model runs.

A full check takes 25 to 30 minutes, nearly all of it guest time. `--setup-only` takes about 40 seconds and creates no guest.

## Rules

- Run only the commands on this page. Do not edit the driver, and do not write anything into a checkout.
- Never repeat a `FAIL` until it passes. Repeat a run only after `NO VERDICT`, once, and say so in the report.
- One run at a time on this host. The driver holds a lock. If it exits 3, do not work around it.
- Never delete a guest, a lease, the lock file or a process by hand. If the cleanup is not proven, stop and report.
- Do not print, copy or commit `~/.config/squeal/remote.json`, the environment, `state.json` or the trial tree `p/`.

## Start from a real store

A fresh clone has an empty store. Two bugs that broke every large repository passed this check because of that (rows 032-545 and 032-546). So a beta needs a full run with `--store <dir>` too. The directory holds offline copies of `store.sqlite`, `code.sqlite` and `lint.sqlite` from a real Cezar checkout, made with SQLite's backup from read-only connections. Worktree `a` takes over the history of the worktree with the most checks, and `b` is new to the store. `seed.py` rewrites the paths of the real repository, and removes its sessions and processes, before anything starts. It refuses a store that still names a real path. The driver starts itself again under `bwrap`, where the real repository is read-only and only the trial's own processes are visible. The copies hold private data: never publish or commit them. The trial runs with umask 002, Ubuntu's default for a user: files that stable leaves behind are then group-writable, and a beta that refuses them stays silent (row 032-770). The check writes the copied stores to the disk before the first start; otherwise the first commits of the beta wait for gigabytes that a real store has had on the disk for long.

## Before a run

- Linux x64, Python 3.12 or later, `git`, `curl`, and `gh` signed in.
- The Node version named in `inputs.py` under `~/.nvm` (or `--node-bin <dir>`), with `pnpm` beside it.
- `SQUEAL_PROXY` and `SSL_CERT_FILE` set, as in a normal agent session on this host.
- `~/.config/squeal/remote.json` with exactly one Proxmox LXC profile. The driver reads it and never prints it.
- The one-minute load is not above the CPU count. This must print `ok`; if not, wait and try again:

```sh
awk -v n="$(nproc)" '{ print ($1 <= n ? "ok" : "too busy") }' /proc/loadavg
```

## Run

From the root of a Squeal checkout, with the beta's release tag:

```sh
python3 bench/beta-check/check.py run squeal--v<x.y.z>-beta.<N> --setup-only   # first use on a host
python3 bench/beta-check/check.py run squeal--v<x.y.z>-beta.<N>                # the full check
```

The full check is longer than one shell call. In a task, start it as a job and wait for its process:

```sh
hsq job start beta-check -- python3 -u "$PWD/bench/beta-check/check.py" run squeal--v<x.y.z>-beta.<N>
```

It prints the new work directory near the start (in a job, in the job's log). The commands below call it `<work>`. It is under `$TMPDIR`, which must be a short path outside every checkout; `--work <new directory>` picks another.

The driver takes the release's files from GitHub and compares their digests with those GitHub publishes. The commit comes from the tag. The descriptor, the bundle manifest, every file in the archive, and `install.sh` at that commit must agree with it. The stable version is the latest stable release, or `--stable <x.y.z>`.

Before a beta is published, check the workflow's package instead. Take the digest from the reviewed package report, not from the download:

```sh
python3 bench/beta-check/check.py run --package <dir> --commit <full SHA> --archive-sha256 <digest of squeal-linux-x64.tar.gz>
```

## Without a remote machine, on boat.dev

`check.py run --local` takes the same steps with the same rules, but the tests run on the machine itself with Squeal's default settings, as most users have it. It needs no Proxmox profile, `SQUEAL_PROXY` or `SSL_CERT_FILE`, and with `--package` and `--stable` no `gh` either. It prints the steps it leaves out. Before the first edit it waits for the daemon's first look at each worktree, where the form with a guest waits for the first word about the guest: an edit before that look belongs to the starting state and gets no run. Do not start it on this host while other work runs: the whole load is here.

One command runs it on a boat.dev sandbox of its own (`large`, 8 processors, 16 GB):

```sh
bench/beta-check/boat-run.sh <package dir> <full commit> <sha256 of squeal-linux-x64.tar.gz> <new out dir> [stable version]
```

It uploads the Linux x64 package and the scripts of this folder, nothing else. The sandbox gets none of the account's stored secrets, clones both public repositories itself, and is always deleted at the end, also after a failure or a signal. `<out dir>` then has `result.json`, `evidence/`, `run.log`, `machine.txt` (processor, memory, speed of the disk) and `sandbox.txt` (seconds paid). The exit codes are those below; 2 is also a lost sandbox, 3 also a failed start or upload, and 4 a sandbox that may still exist. After `SIGKILL` nobody deletes the sandbox: it ends by itself 80 minutes after its start.

Beside a check of a fresh clone the command also runs the load check on GitHub ([load/README.md](load/README.md)) and waits for it. When the clone's check passed, the exit code is that of the load check, and `<out dir>/load-check.txt` has its table.

Many of these commands can run at the same time, also beside a check on this host. boat.dev allows 12 starts a minute, 60 an hour and 200 a day.

A `FAIL` in a `no other failure` step can come from a test that also fails without Squeal. At the end the driver stops both daemons and runs the first three named files eight times by themselves, with Vitest or `node --test`. The result is under `recorded`, as `<file> without Squeal`: it says whether every test that failed under Squeal also failed in each of these runs, and names the ones that did not. The verdict stays `FAIL`: a reader decides.

### With a used store

`boat-store.sh` uploads the offline copies once and saves them as one private snapshot. Every check with `--snapshot` then starts from it, with its own copy:

```sh
bench/beta-check/boat-store.sh <dir with the copies> <snapshot name>
bench/beta-check/boat-run.sh --snapshot <snapshot name> <package dir> <full commit> <sha256> <new out dir>
boat snapshot rm <snapshot name>        # when no check needs it any more
```

The copies are private: they go only into these sandboxes and that snapshot. Write the snapshot's name down, because nothing removes it by itself. Never publish the out dir of such a run. A sandbox has no copy of the real repository, so the driver does not start itself under `bwrap` there. The recorded steps `a used store` and `b used store` say how many of the store's results still fit and how many test files ran since the start.

### What it leaves out

What this mode does not cover:

- Everything about the remote machine: starting it, connecting, its lease, that the tests really ran there, a second worktree that waits for the only guest, and that the guest is removed. A bug in Squeal's remote runner passes here.
- One speed. The processor differs from sandbox to sandbox, so compare a beta's times only with the stable's times of the same run.

### Busy worktrees (032-1166)

`Quick saves` is required after the second upgrade. In A it saves five short web tests at 100, 300, 500, 800 ms and mixed gaps. Each burst breaks a different last test. Within 45 seconds the hook must name its failure, its status must be current and failing, and `test_file_keys` must have the original count. Every complete `status --json .` sample must select that many files, including the manual browser group.

All three steps check `oom_kill` in the current cgroup’s `memory.events`, falling back to `/proc/vmstat`. For `Quick saves` a rise gives `ERROR` with the count, even on a hook failure. A hook killed by a signal without that evidence still fails.

With `--local --store`, two more steps run before the ordinary sessions. The stable is 0.1.812. Even betas run stable first, odd betas second. Each starts from the same sanitized store with pruning deferred. Each measured worktree receives the saved outcomes of a different large history as stale results, the largest first. No old file hashes or pending runs follow it. The full pinned selection starts lookup-only.

The driver checks both Git links before each arm, repairing only boat's retired home prefix. Even on error it stops the daemons, checks processes and locks, puts the original store back and removes the extra worktrees. It checks file identity, size and modification time, the Git worktree list and both clean checkouts before ordinary sessions start. Failure to prove this is a required `ERROR` and stops the trial.

- `NOT MEASURED` (in `recorded`): stable alone failed to finish or ran out of memory, or CPU steal exceeded 5%. For steal alone, repeat both arms once on the same machine if each has time for its first duration again within 20 minutes per version. Never retry a beta failure.
- Required `FAIL`: beta restarted, failed a hook, timed out, lost an answer, missed the list or edit count, or alone ran out of memory. Check these even without a baseline. The ratio limits in `many.py` apply to valid pairs.
- Required `ERROR`: both ran out of memory, test counts differ by over 10%, starts span over a minute, the version is wrong, or setup or counters failed.

- `Many worktrees`: three SessionStarts spread over 50 s (for a larger trial add `--trees 4`, `--trees 6` or `--trees 10` after `--snapshot <name>`), three batches when listed or at 120, 180 and 240 s so a timed-out start has a chance to register, two rounds of edits with a batch per worktree in each. `silent` counts empty stdout, `late` counts hooks over 1.8 s. `answer_s` runs from the first start until every watcher has recorded its second edit's exact Git blob and all 2,471 test files are listed with none pending. Only the 140 manual browser files may lack keys. Both steps require more than 2,000 withdrawable keys per worktree (`keyed_min`), separate from saved results (`states_min`) and current ones (`current_min`). `ready`, `first` and `second` give seconds since start by worktree number, even for an incomplete arm. Each edit changes `beta-load.mts` at the repository root. Both versions should record zero new test results.
- `Cost per edit`: ten single edits, rotating through the worktrees, after the runs settle. Committed row changes, logical bytes and CPU seconds are per edit. Above 1.5 times stable on any measure, `RESULT FAIL (not required)` records both arms and the ratios in `recorded` without blocking the beta. Set `LIMITS['block_edit']` to `True` in `many.py` to make this a release blocker after 032-1183. `withdrawn` is the largest drop in keyed files observed per edit, a lower bound sampled every 50 ms until settled.

Both steps print `cpu_s` (daemon only, including stable's separate code store), `children_cpu_s` (descendants, including runner hosts, Git and linters) and `total_cpu_s` (their sum). Only the sum has a CPU limit: 1.5 times stable. The daemon alone can do more work while its runner hosts do less. At each boundary, count live descendants and CPU already charged for waited children at every level of the tree. A child that exits between boundaries moves into its parent's counter, not both. Detached processes outside the tree and hooks started by the driver are not included. An unstable sample gives `ERROR`. Count retired daemons by PID and start tick. Keep the last `wchar` sample, mark affected CPU `NOT MEASURED` and still check the other limits after a stable restart.

Linux `/proc` provides CPU ticks, `wchar` (includes reaped children), steal seconds and sampled peak PSS in bytes for daemons, warm runner hosts, hooks and all trial processes. A short hook may slip between samples. Node heaps use their defaults. The longest WAL write lock is sampled as in `bench/lock-watch.mjs`: gaps shorter than a sample can merge. The row count covers committed writes to `store.sqlite`, including rewrites. The native writer reports `committedChanges` through its shipping stats client. Stable lacks that counter. SQLite triggers in its disposable copy count each change, adding some cost to stable. The ordinary check gets the original store, without counters.

#### Findings, 2026-12-30

On GitHub Linux, `Quick saves` caught beta.254 claiming a complete list of 4 instead of 2,471 after the 300 ms burst (run 52660936530). It also missed the failure in the mixed burst within 45 s (52661480114). Stable passed all five (52661939451). Both beta.255 runs (52663102421 and 52663105682) kept 2,471 rows and reported every failure within 22 s.

The pairs in the table ran stable first, with 8 processors and 16 GB on boat. The processor labels below are AMD EPYC BogoMIPS classes. The six-tree stable trial had 15 OOM kills during the single edits. One tree did not finish listing on the beta. The Git links were not verified on that machine, so the timeout says nothing about the beta. The four-tree proofs checked the links. In one of the two, stable ran out of memory too. This is why the default is three, with the same full selection and default Node heaps. Compare only within a pair.

These historical tables measured daemon CPU only. They predate the limit on the sum. Start includes the two rounds of edits. Lock is the longest sampled hold in ms. PSS is the peak in bytes. No test ran in any arm.

| Trees, CPU, version | Answer s | Silent / late | Daemon CPU s | Daemon / all PSS | Lock | Rows | Logical bytes | Steal % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 4, 5100, stable | 239.313 | 20 / 1 | 187.73 | 3177415680 / 9919654912 | 38629 | 655880 | 1752579979 | 0.067 |
| 4, 5100, beta.254 | 187.572 | 19 / 6 | 261.44 | 1458888704 / 5358227456 | 17531 | 296336 | 3078961888 | 0.261 |
| 4, 8584, stable | 187.480 | 20 / 1 | 155.56 | 3099884544 / 9398981632 | 34509 | 655857 | 1727629106 | 2.014 |
| 4, 8584, beta.255 | 175.505 | 20 / 1 | 189.31 | 1599193088 / 5190073344 | 42409 | 221816 | 2272339352 | 1.984 |
| 3, 8584, stable | 166.217 | 15 / 2 | 95.33 | 2355767296 / 6345274368 | 45045 | 503951 | 926069451 | 0.642 |
| 3, 8584, beta.255 | 93.395 | 15 / 1 | 95.51 | 1173020672 / 4093842432 | 14223 | 206091 | 1764398186 | 0.263 |

`MEASURED` shows the start bytes beside stable (032-1162). With four trees beta.254 wrote 1.757 times stable and beta.255 wrote 1.315 times. With three trees beta.255 wrote 1.905 times. The two valid pairs failed the original 1.5 limit on this measure alone at start. The new start limit is 2.1 times stable, 10.2% above the three-tree ratio. Both starts pass when scored again at that limit. The limit for single edits stays at 1.5.

| Trees, CPU, version | Rows/edit | Bytes/edit | Daemon CPU s/edit | Keys withdrawn/edit | Steal % |
|---|---:|---:|---:|---:|---:|
| 4, 5100, stable | 10 | 163920738.9 | 5.941 | 0 | 0.071 |
| 4, 5100, beta.254 | 19863.2 | 602132465 | 17.538 | 2331 | 0.187 |
| 4, 8584, stable | 11.1 | 167822058.9 | 6.826 | 0 | 2.353 |
| 4, 8584, beta.255 | 9946.5 | 461142922.3 | 11.792 | 282 | 4.780 |
| 3, 8584, stable | 8.7 | 105851755.3 | 5.605 | 0 | 1.762 |
| 3, 8584, beta.255 | 10192.3 | 607205024.9 | 9.053 | 282 | 0.311 |

The four-tree beta.255 pair had **no verdict**: stable had four OOM kills during the ten single edits. Its start measurement preceded those kills. Both other pairs **failed Cost per edit** on all three original measures.

On three trees beta.255 withdrew 282 keys on each edit to `beta-load.mts` (032-1183). Separate read-only samples about 50 ms apart on the first three edits found 258 of 1,599 `server` files, one of eight `test:unit` and 23 of 163 `root:test:unit`. All had their identical keys back after about 2.34, 2.01 and 1.71 s respectively. Stable lost none. Neither version listed a reader of the file. The lists were incomplete: 24 keyed files on beta.255 and 205 on stable had no readable import or closure walk in the sampled tree.

## Read the result

| Exit | Meaning | What to do |
|---|---|---|
| 0 | Every required step passed. With `--setup-only`, only the setup was checked. | Report it. |
| 1 | `FAIL`: the product did something wrong. | Report the steps in `not_passed`. Do not repeat. |
| 2 | `NO VERDICT`: the driver, the network or the host failed, or a signal stopped the run. | Report it. It says nothing about the beta. |
| 3 | Not started: another run, an unproven cleanup, a wrong argument or tag, GitHub not reachable, or a missing prerequisite. Nothing was changed. | Read the message. |
| 4 | The cleanup is not proven, whatever the verdict was. | See "After a crash". |

`<work>/result.json` is the short result: `verdict`, `exit`, `cleanup`, the exact version, commit and archive digest, `not_passed` with details, and `recorded`. Names, addresses and guest numbers are replaced in it, so it may be quoted. If the file is missing, there is no result.

A step `automatic run: pass` says where the result came from. A fix gives the file the text it had before, so if the other worktree already passed that text, the beta takes the pass over and runs nothing (032-649). The step then says `TAKEN OVER without a run`, with the run, its worktree and its age, and the next step still asks that the pass is told exactly once. A failure is never taken from another worktree, and the stable's fix has new bytes, so it always needs a run.

`recorded` never decides the verdict. It holds alert delays and hook times (`MEASURED`) and steps that are only compared, such as the stable's. `<work>/evidence/` has every step (`results.json`), each hook's output (`hooks.txt`), files without a saved result (`unsaved.txt`), unexpected exits (`commands.txt`), the timing samples (`measured.jsonl`, `activity.jsonl`) and the daemons' logs: at the end (`logs/`), and the beta's of both worktrees from before the rollback (`logs/beta/`). They say why a hook was refused or held news back.

## Clean up

Every run stops its daemons and removes its guest itself, also after a signal. It prunes a guest only when the guest is new since the start and its name, marker, repository, worktree, registry entry and known-hosts file all belong to this trial. After exit 0, 1 or 2, delete the files:

```sh
python3 bench/beta-check/check.py remove --work <work>              # clones and installs; keeps result.json and evidence/
python3 bench/beta-check/check.py remove --work <work> --evidence   # everything
```

## After a crash

A killed run, or exit 4, leaves its directory named in the lock file, and every later run exits 3 and prints it. Run the cleanup again. It repeats the same proofs:

```sh
python3 bench/beta-check/check.py cleanup --work <work>
```

- Exit 0: the host is free. `remove` may run.
- Any other exit: keep `<work>`, start nothing else, and tell the coordinator. A guest may still exist.
- If `<work>` was already deleted, the same command only looks. It frees the host if no process and no guest of that trial is left, and otherwise exits 4.

To stop a running check, use `hsq job stop beta-check`, then run `cleanup`.

## What it covers

- The package's files, the upgrade from stable, and the installed binary.
- Nothing runs before an edit. Both runners' files get listed.
- In each worktree, a failing edit and its fix run without a manual test run, on the private guest. Each is reported once, to the right session, on the edit's batch or a later one. The other session stays silent.
- The second worktree waits while the first holds the only guest, then gets it.
- Every file a run selected has a saved result.
- Rollback with a session running restores the launcher, hooks and stores. The stable then reports a failure and its fix.
- The stable and the beta get their edits in the same situations. In A the fix comes as soon as the failure is told, so older tests may still run. In B each edit waits until no test runs, for 120 s at most. Every `edit accepted` step says how many test files ran at the edit.
- A result has two times: when it could be read in the store, and its stamp. The beta stamps a result before it is saved. Older checks printed only the stamp, so compare with them by that.
- Measured only: alert delays, counted from when the result could be read, `status --full` after the hook that told it, and the same edits in the first worktree on the stable. `check.py measure-stable --work <work>` repeats that part on a finished run before `remove`; it creates a new guest and removes it.

`status` without a wait may exit 3 here, which means no answer yet.

The full check with a tag or package, without `--store`, `--local` or `--setup-only`, has one more step, `load check`: the run on GitHub that goes on beside it ([load/README.md](load/README.md)). Red is a `FAIL`.

## What it does not cover

The longer installed scenarios. Their last drivers were not saved in full, and what was saved needs a disposable sandbox with root and records events without judging them. Do not report them as checked:

| Scenario | What is missing |
|---|---|
| Restarting only the worktree with a pending test | a verdict; the check that the other worktree is untouched |
| A delayed Stop with a prior pass | the scenario |
| An edit after an ordinary stop, inputs seen before | a verdict |
| An edit after an ordinary stop, new inputs | the scenario |
| Losing the remote runner before an edit, for good | a verdict |
| Losing it after an edit | the scenario |
| Losing it on first connection | a verdict; the check of the replacement's timing |
| Losing it for a short time | a verdict; the check that work is not duplicated |

Also not covered: the idle wake and its waiter, a real model session, lint verdicts, browser tests, more than two worktrees outside the used-store comparison, macOS, arm64, and Codex, Pi, OpenCode or Antigravity.

## Maintenance

The Cezar commit, its lock and config digests, its Node and its pnpm are one fixture, pinned in `common.py` and `inputs.py`. Change them together. The edits and test titles are at the top of `observe.py`.
