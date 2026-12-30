FAIL 1574c2349f940b3b3b931e29c288e9dd6b90ea69

# 032-1170 part 2: Rust as the default in stable 0.2

Range `9cbea4dc3b..1574c2349f`, reviewed 2026-12-30 by @6524.213. **3 blockers, 6 notes.**

## Not tested

- A real agent session. Hooks were run with the real installed plugin files and recorded payload shapes. Codex's own approval prompt was not seen; only the files it covers were compared.
- GitHub's real download addresses and redirects. A local mirror served the packages.
- Intel macOS, Linux arm64, a full disk on macOS, the network faults on macOS.
- The 28 container tests (no `NODE_IMAGE` in my job). Pi, OpenCode and Antigravity in my routes.
- The cause of the `update::` reds under Tests, which are the same at the base. Run 52754798602 repeats them with CI's own command; it had not ended at this commit.
- A store of a real user's size. Mine had 2 test files and up to 29 runs.

## Blockers (all proven at this SHA; I have not checked the repair `d48333f652`)

**1. A Claude Code session that is open and idle stops the update, and nobody is told why.** `install.sh:1883-1896`, `src/harness/native.ts:172`.
0.1.812 keeps `dist/waiter.mjs` alive for up to 59 minutes in each attended Claude Code session. The installer waits 5 s for every 0.1 process, then exits 1. The hook starts it with `stdio:"ignore"`, so its reason is lost.
Shown: two sessions with an idle waiter, plugin refreshed, new session. Not switched after 77 s, nor by a second new session. By hand the same installer says `Squeal 0.1 processes are still running ... Squeal 0.1 idle waiter ... Nothing changed.` New sessions only read `Installing Squeal 0.2.0 in the background. Not watching tests yet. If offline, reconnect`. Without the waiters the same user switches in 1.8 s.
Breaks "a user left without a working Squeal": each new session has none while an older one is open. Linux and macOS.
Fix: let the switch pass a waiter that cannot write after it, or end it; and show the last refusal in the next notice and in `squeal status`.

**2. An interrupted switch does not recover.** `plugins/claude-code/bin/squeal-launcher:35-41`, `install.sh:3132-3138`.
Once `pending.json` exists the launcher answers every call itself, so neither `dist/native.mjs` nor `squeal update` can start the repair. `install.sh` repairs it only when a person runs it.
Shown: SIGKILL of the background installer, and Ctrl-C or SIGTERM during the first `squeal status`. After that new sessions, `squeal status` and `squeal update` all answer `Native Squeal is unavailable or the switch is incomplete ... rerun the same install.sh command`. A user who updated through the marketplace never ran that command. Running `install.sh` by hand repairs it in 2 s.
After Ctrl-C or SIGTERM the old daemons still serve the old sessions; after SIGKILL of everything none runs. Linux and macOS (Ctrl-C on Linux only).
Fix: on a dead owner of `pending.json`, let SessionStart and the first command start the plugin's own `install.sh --recover`, then continue. Make Ctrl-C undo the switch.

**3. `install.sh --uninstall` leaves the plugin, which installs Squeal again.** `install.sh:3163-3169`.
A 0.2 install records `native`, so `--uninstall` takes only the native branch and never calls `uninstall()`.
Shown: plain `install.sh` in a clean home, then `--uninstall`, exit 0. `claude plugin list` still shows `squeal@hearsay` 0.2.0 enabled and the record still holds `claude` and `codex`. The next SessionStart installs 0.2.0 again in 1.1 s. A second `--uninstall` ends the same way. Linux and macOS.
Breaks spec 005 line 94 ("removes the launcher and uninstalls the plugin through each harness") and line 228 ("`--uninstall` leaving nothing"), and README "To uninstall what `install.sh` created".
Fix: after the native removal, continue with `uninstall()` when the record holds a harness that 0.2's `install.sh` added.

## Notes (not blocking)

1. After the switch an old session registers again and lists existing failures, one it had just been told included. It is marked `stale` and is not told as a new change.
2. The first command can be silent for long: up to 120 s for the download and 120 s for a running test group.
3. With a test that runs longer than 120 s the first attempt gives up unseen; the next session installs. The visible reason from blocker 1 would cover it.
4. On a full data folder the old daemons are stopped before the copy fails. The next hook of an old session starts one again.
5. Until a session registers with the new core, `squeal status --wait` in that worktree ends with `Returned without a daemon`. The next hook starts it.
6. `squeal update --rollback` while already on 0.1.812 answers `declined; use --yes`, not that there is nothing to go back to. 0.1.812 keeps working.

## What was run

Real 0.1.812 from its tag, real Claude Code and Codex plugin installs, 0.2.0 packages built from the head, two worktrees of one clone, GitHub runners. Runs 52740922887 and 52745139464. Each daemon owner was read from its open lock files.

| Route | Linux x64 | macOS arm64 |
|---|---|---|
| Update, sessions open, no idle waiter | pass, 3.2 s | pass, 3.3 s |
| Update, idle waiters | **blocker 1** | **blocker 1** |
| `squeal update` typed on 0.1.812 | pass | pass |
| Missing file, cut, wrong checksum, no answer, 1 and 5 Mbit/s | pass | not run |
| Proxy; read-only folder; two sessions at once | pass | pass |
| Full data folder, full temporary folder | pass | not run |
| Killed in the download | pass | not run |
| Killed after `pending.json` | **blocker 2** | **blocker 2** |
| Killed after 0.2.0 is active | recovers through an old session's hook or `squeal update`; a new session only reads blocker 2's text | not run |
| Unsupported platform (simulated) | pass, keeps 0.1.812 | not run |
| No `@parcel/watcher` | not needed | pass |
| Rollback offline and forward, twice, store used by Rust | pass | pass |
| Next plugin refresh after a rollback | pass, keeps 0.1.812 | pass |
| beta.256 to the default and back | pass | pass |
| Uninstall | **blocker 3** | **blocker 3** |

- **One owner:** always one Rust daemon per clone after a switch, and one 0.1.812 daemon per worktree after a rollback. Never both.
- **Messages:** a new failure and its recovery were each told once to every open session, Codex included, after each switch and each way back.
- **Hooks:** slowest 619 ms on Linux and 473 ms on macOS; none timed out.
- **Way back:** 0.2 to 1.3 s offline, history readable, `integrity_check` ok. Forward needs the download; without it 0.1.812 stays and works.
- **Codex approval:** `plugins/codex`, its seed and Claude's `hooks.json` have the same Git hashes in `squeal--v0.1.812` and the head. The installed Codex hook files did not change in the update.
- **Deliberate fault:** the rollback pin check switched off in `dist/native.mjs`. Caught by "the next plugin refresh keeps 0.1.812".
- **Reds that were my own:** round 1 had faults in my probe (a slow macOS mirror, a side-thread Codex payload, an owner count of one for 0.1.812). All were repeated in round 2.

## Tests

No test is red at the head that is green at the base.

- **Lint, typecheck, build without drift** (52741000174): pass on Node 26 and 22.19.0.
- **Installer, plugin and key-format tests** (52741000174): 254 passed, 1 failed, 105 skipped at the head; 245, 1, 105 at the base. The red is `work-per-call.test.ts` at both, fixed on main by `9eab9188f7`.
- **`test/cli/install` with the binary** (52745148797): pass on Node 26. On 22.19.0 one test hits its 300 s limit at both: `install-sh-rust.test.ts:679`, "are whole again after an update, a rollback or an uninstall that was killed".
- **`update::` and `lifecycle::`** (52745148797): head 187 passed, 6 failed on Node 26 and 188, 5 on 22.19.0; base 184, 6 and 183, 7. Red at both: the two `live::cached` drain tests, `live::one_execution_through_both_switches`, `live::waiting::a_rollback_waits_for_the_stable_daemons_that_wait_for_the_lock` and the two `stopped::` held-stop tests.
- All of these passed in main's CI at `b0dffda493` (52690943959) and `1c40343430` (52726051577). I started the test binary directly, with a stripped `squeal` and an installed `node_modules`; that is the likely cause, not a shown one.

## For the re-review

Branch `probe/review-1170-default-6524-213`, `scripts/r1170/routes.py <route>...`, run by its `rust.yml`. Must turn green: `work-waiters`, `kill-pending`, `kill-fg-int`, `kill-fg-term`, `uninstall`. Repeat `work`, `rollback`, `beta` and `mutant` on the same head. Tests: branch `probe/review-1170-default-tests-6524-213`.
