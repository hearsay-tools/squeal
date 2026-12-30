# S1: from 0.1.812 to 0.2.0-beta.255 and back

**Use the tagged 255 installer to leave 812 and start fresh sessions after each switch.** No new stable blocker proved on the documented path. Do not promise zero reruns, instant readiness or an uninstall. Keep the missed JavaScript reuse for after stable (032 D14, D18). The rollback instruction belongs at the command too (032-1168).

| Question | Verdict, verified by experiment on 812 and 255 unless noted |
| --- | --- |
| 1. Closed sessions, Linux and macOS | The literal update command **fails** on 812. **Works with a step**: use the installer. Both switches and both rollbacks work. |
| 2. Open or interrupted | **Works with a step**: close and reopen. A cached session can miss both messages. After interruption rerun the installer. |
| 3. Older Linux betas | **Works**: all five routes restore 812 after writes. |
| 4. Used store | **Works** through rollback and re-upgrade in the extended trial. First trial **failed** at the readiness deadline. |
| 5. Codex | **Works** with existing trust for runtime changes. **Works with a step** for changed plugin content: approve again. |

## 1. Closed sessions

**Verified by experiment, 812 and 255.** `squeal update --prerelease --version 0.2.0-beta.255` on 812 exited 2, `usage: squeal update`, on both machines. This is the old CLI, not a Rust regression. Close sessions. With [255's install.sh](https://github.com/hearsay-tools/squeal/blob/cd67d09146/install.sh), the Claude Code route was:

```sh
sh install.sh --prerelease --version 0.2.0-beta.255 --claude-code --yes
# Start a new session. Close it before going back.
squeal update --rollback --yes
# Start a new session on 0.1.812.
```

The probe supplied the downloaded archive directory via `--release-source` and used `--yes` for unattended confirmation. It installed the tagged Claude plugin, registry entry and launcher, not a working branch's bundle. Three `node:test` files a/b/c passed on 812. Change a single assertion in a to fail, then fix with a fresh comment. The installed synchronous hooks delivered **one FAIL, one PASS** on 255, restored 812 and 255 again on each OS. `status a.test.mjs` without waiting returned 1 then 0. No demand run triggered the messages. New failure ran twice and fix once, just as on 812 alone.

- Linux: 255 showed three stale passes on entry, zero automatic baseline runs. After edits `run --all --wait 30000` reused a and ran b/c. In a separate unchanged `fill` case, the first checkpoint ran 3, the repeat 0. Restarting 812 alone ran 0 at the checkpoint. Stable key prefixes a/b/c `60ce6bf/ecb5268/dd6da51` became `03f95e5/ebba781/2ebb911`. On rollback, 3/3 original test results remained (key, outcome, run ID fragments). Only changed a was stale and needed a run. Back on 255, b/c ran again at the same native keys.
- macOS: 255 ran all three once before edits on **each** entry (revisions 1 and 6). Later checkpoints ran 0. Again 3/3 old rows retained, b/c current on return. The Mac fixture included a watcher dependency. This comparison does not isolate the OS. One extra run per unchanged file per switch to Rust, **not** one across two round trips.
- After rollback: 0 matching processes, 0 sockets in the fixture, lock files unheld, all five SQLite integrity checks `ok` (three stores and two lock databases). `fill` and Mac restored 7/7 paths with identical bytes and modes, including settings, registry, hooks and launchers. No added Claude settings line. The inactive native directory remained (50,506,301 bytes Linux, 43,839,683 macOS), with an ownership record for 47 files in `~/.local/state/squeal/installed`.

## 2. Open sessions and interrupted installation

**Verified by experiment, Linux 812 and 255.** Rollback works with a step by the user, which the command does not name yet. The [beta notes](https://github.com/hearsay-tools/squeal/releases/tag/squeal--v0.2.0-beta.255) call for closing sessions and restarting. In `open-new`, start on 255 and keep those hook commands through rollback. Each edit saw 12 batches, 0 runs, 0 messages, status exit 3 (no daemon). Reopen on 812: one FAIL and one PASS, exits 1/0. Keeping the original 812 session instead, or rereading hook commands on each event, gave both messages on upgrade but neither on rollback (status 3 then 0). These are simulated sessions, not observations of Claude's cache policy.

**Verified by experiment, Linux 812 → 255.** In separate installs, kill the installer process after each named operation. `squeal --version` immediately after:

| Last operation | Result |
| --- | --- |
| Archive copy, old writer SIGTERM, pending record, staged binary, version directory | 5 × 812 |
| User launcher, either plugin launcher, Claude wrapper, hooks/run, hooks.json, previous.json | 7 × exit 1, native program missing |
| Current link, ownership record, pending unlink | 3 × 255 |

Repeat the **same installer**, not the broken launcher. It reported repair in the 12 cases with pending state. 15/15 then upgraded, reported failure and recovery, rolled back, retained three seed results and reported both messages again. One temporary installer directory remained per kill. Not a test of every syscall or interruption during rollback.

**Read in source code.** [812 update.ts:93](https://github.com/hearsay-tools/squeal/blob/ace84ed8f3/src/cli/update.ts#L93) rejects arguments. In 255 `install.sh:1857-1926` recovers pending state; `:2677-2678` makes cached batch commands exit 0 when their wrapper is gone. Only SessionStart gets the warning.

## 3. Rollback target

**Verified by experiment, Linux 812, betas 249, 250, 254, 255.** 812 → {249, 250, 254} → 812 and 812 → {249, 250} → 255 → 812. Each version after leaving 812 wrote a failure and fix before the next switch. The intermediate command was `squeal update --prerelease --version 0.2.0-beta.255 --yes --source <archive-directory>`. All five rollbacks went straight to 812, not the preceding beta. Three original rows retained each time. Across all legs 12/12 FAIL/PASS pairs and status exits 1/0.

## 4. Long-used store

**Verified by experiment, Linux 812 → 255.** The private copy started with 89 worktrees, 22,458 runs and 45,819 checks. Main/code/lint SQLite lengths 5,460,328,448 + 2,367,074,304 + 156,258,304 = 7,983,661,056 bytes. WAL 0. These are file lengths, not allocated blocks.

| Trial | 100 × 4 KiB dsync | Open stores / answer, daemon log | First nonempty hook | A ready |
| --- | ---: | ---: | ---: | ---: |
| Stock driver | 0.68943 s | 22.894 / 22.895 s | 7 at 23.8 s | not by 72.543 s |
| Same snapshot, coordinator control | 0.222057 s | 13.463 / 13.464 s | 5 at 16.0 s | 22.80 s |
| Extended budget | 1.76028 s | 20.061 / 20.062 s | 7 at 22.6 s | 30.15 s |

Worktree A took the existing identity with the most checks. B was new. Same large class (8 vCPU, 16 GB, AMD EPYC), different machines (8,583.76 / 6,290.54 / 8,583.87 BogoMIPS). CPU steal not recorded on the first or the control. `check.py:register` needs hook text, worktree ID, held SQLite lock and first local ledger stamp. A reply is not readiness. First trial: 1.2 s upgrade, SessionStart returned empty in 1.656 s, first reply had unconfirmed state. The driver's 240 sleeps of 250 ms plus calls expired before edits. It **failed** (exit 4): cleanup still saw a lock after 20.152 s. At the last sample, result rows 3,678,705 → 3,649,954 (last used over seven days ago 3,522,108 → 3,493,369), free pages 2,037 → 3,700. Database lengths unchanged, WAL +9,434,832 bytes. The control rolled back in 0.6 s, but the overall check failed (67 required steps passed, two reported 69 other failures each).

Second authorized machine: raised only the registration limit to 960 sleeps. It did not need the extra time. CPU steal 2.89% over the first 30 s of native activation, 3.60% across the samples. No evidence that timeout alone, CPU or disk explains the first failure. Upgrade 1.4 s, empty SessionStart 1.661 s. A reported failure at 8.1 s and recovery at 2.4 s from the respective edits (restored 812: 64.5 s and 15.6 s). After three hooks, `status --full` on the fix took 33.7 s (812: 13.3 s). The [driver](https://github.com/hearsay-tools/squeal/blob/aa3f354956/bench/beta-check/check.py#L82) used `sh install.sh --rollback --yes` with B serving: exit 0 in 0.7 s, 93.08 s including integrity checks. B registered on 812 in 0.48 s. Re-upgrade and both messages worked. Required steps 69 passed, 0 failed, cleanup clean. The optional 812 A fix had 82 other failures. Both S1 machines were deleted after 305 s and 1,023 s respectively. Driver and independent label lists each found zero left.

Second trial, sampled about every two seconds: **disk grew**. Peak including WAL 8,572,517,056 bytes (547,515,072 WAL). At rollback 8,025,001,984 with zero WAL, 3,436,203 results, 3,278,405 older than seven days, 23,806 free main pages. End after both versions wrote: 8,026,030,080 (+42,369,024), zero WAL, 3,441,964 results, 3,239,137 older, 23,341 free pages. WAL shrank. The database files did not shrink in the samples, even as the old row count fell.

**Read in source code, 255.** `rust/crates/squeal-daemon/src/service/cleaner/aging.rs:85` calls vacuum after aging. `aging/size.rs:163` tries incremental vacuum eight pages at a time and stops on no progress. Fewer rows do not prove fewer bytes.

## 5. Codex trust

**Verified by experiment, codex-cli 0.179.0, adapter 1.0.4, 812 and 255.** Private `CODEX_HOME`, no login. Codex `hooks/list` returned 10 untrusted hooks, then 10 trusted after one `squeal init --harness codex --trust --yes` in that fixture. All ten stayed trusted on 255, rollback and 255 again. Runtime SHA-256 prefix `434b4fb732e3` → `89f50d635c78` → original. Zero extra approvals.

Simulate later plugin content by appending one README line, leaving commands unchanged: 10 modified. Approve once: 10 trusted. Roll back only the runtime: still 10 trusted. Restore the original plugin bytes too: 10 modified. Thus one extra approval for changed content and another if returning to old content after approving the change. Not a later published package or a count of interactive prompts. **Read in source code, 255:** `rust/crates/squeal-cli/src/update/codex.rs` switches `dist/runtime.mjs` outside the hashed plugin. `git diff ace84ed8f3 cd67d09146 -- plugins/codex` was empty.

## Evidence and open questions

[Throwaway probes](probes/stable-02-update-path/README.md), Node 26.13.0, Ubuntu 24.04 x64 and macOS 26 arm64. `path.py` checks tag commits and archive digests, including [812](https://github.com/hearsay-tools/squeal/tree/ace84ed8f3/plugins/claude-code) and [255](https://github.com/hearsay-tools/squeal/tree/cd67d09146). Raw job logs: [smoke](https://github.com/hearsay-tools/squeal/actions/runs/52675275235), [23 Linux cases](https://github.com/hearsay-tools/squeal/actions/runs/52675798749), [five more Linux cases](https://github.com/hearsay-tools/squeal/actions/runs/52677052951) (Mac setup failed before testing: `ERR_PNPM_IGNORED_BUILDS`), [Mac closed case](https://github.com/hearsay-tools/squeal/actions/runs/52677330285) with prebuilt watcher 2.6.0. [Used-store driver](https://github.com/hearsay-tools/squeal/tree/aa3f354956/bench/beta-check): `boat-run.sh --snapshot`, `check.py`, `scenario.py` and separate read-only `size.py` samples. No private logs included.

**Not determined:** which input changed the JavaScript keys, actual interactive harness caching, or steady-state disk size after all aging completes.
