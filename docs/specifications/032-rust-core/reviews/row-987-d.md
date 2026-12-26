PASS f03ba00004bfa7922117e1536e9094cf39282992 (row 032-987 half two): B1, B2 and B3 are repaired, no blocker is open

## Last look: d231e31554 (B2) and f03ba00004 (B3), on release builds of the head with real Codex

- **B2, right.** Stable from `install.sh`, then the beta. `--uninstall` killed at write 2, 12 and 40, then given again: only the native version goes, every file of stable equal, its hooks approved and answering. After the finished ones the output says that stable stays and how to remove it; a further `--uninstall` then does so.
- **B3, right.** From beta.198, `install.sh` killed at 11 points (3 to 13), then beta.198's own `squeal update`, then rollback: stable's files equal at all 11. Real Codex turns at point 5, rollback by `install.sh` and by `squeal update`: after one approval stable's hooks answer. No `.squeal-*` folder stays.
- One unbroken `--uninstall`, one unbroken switch, commit, update and rollback: stable whole, no approval needed. The B1 case once more: right.
- Not run on this head: the test suites (their author runs them) and the other runs below, which are from 3002caad42.
- Note: beta.198's **own rollback** straight after such a kill still leaves our `runtime.mjs` under stable (points 4 to 13), since that program knows nothing of the record. Our next `install.sh --rollback` now heals it, which it did not before.
- Note: after B3 the version that was killed cannot be installed by `install.sh` ("unowned directory"). Another version can.

The rest of this file is the second look, on 3002caad42. It ended with FAIL, for B2 and B3.

Reviewer: Claude Opus 5.6, reading Claude code. Range 9b9990bb61..3002caad42. The invariants were written down before the diff was read.
Runs: real Codex 0.180.0 with a git marketplace of my own, the real stable 0.1.812 plugin, the published 0.2.0-beta.198, release builds of the head (.903, .904), a sandbox with 8 CPUs. Some early runs used fb1b33f04f; each says so below.

## B2 (blocker on 3002caad42, repaired): an uninstall that was killed and is given again removes stable too

1. Stable came from `install.sh`, then a native beta. `install.sh --uninstall` is killed after `current` is gone (write 12 or 40, so for most of its run).
2. The same command again: "Repaired an installation of Squeal that was interrupted", and then stable's plugin, its hooks and its launcher are removed as well. Exit 0.

- One unbroken `--uninstall` leaves stable whole and working. 9b9990bb61, killed at the same two points and repeated, does too. So this comes with the repair. Measured on fb1b33f04f; that code is the same in 3002caad42.
- Cause: `main()` runs `native --recover`, which finishes the uninstall and empties the native records. The test after it then finds none and calls stable's own `uninstall`.
- Only with `--uninstall` alone, as documented. `--uninstall --yes` always goes to the native part, so a test with `--yes` does not see it.
- Wanted: when the recovery has finished an uninstall, stop there.

## B3 (blocker on 3002caad42, repaired): killed on the way from beta.198, continued with `squeal update`, rolled back: stable's Codex hooks are dead

1. On beta.198, `install.sh` of the new beta is killed after it has begun the `runtime.mjs` files and before `current` moves.
2. `squeal update` is still beta.198's own program. It does not know `pending.json`, goes to the next beta, exit 0.
3. Rollback: "Repaired an installation ...", exit 0. Our `runtime.mjs` stays under stable, and "SessionStart Failed" comes in every session, also after the hooks are approved.

- Seen at 9 kill points (4 to 12). Real Codex turns at points 4 and 5: dead at 5; at 4 only the runtime that is not selected was hit, and stable worked.
- Beta.198's own rollback at step 2 ends the same way, and our next installer does not heal it.
- Cause: in `recover()` neither record is known any more, so nothing is repaired, and `pending.json` is deleted. It held the bytes that stable needs.
- Wanted: in that branch too, put `before` back for each data-folder `runtime.mjs` that holds our bytes and has no record in the current history, and clear the `.squeal-*` folders. One of them stayed in Codex's plugin folder, which Codex hashes.

## Run 1, the case of B1: right

- First switch by `install.sh`, killed with SIGKILL before each of its renames (1 to 16 on 3002caad42, 17 on fb1b33f04f), then `install.sh` of the same or the next version, then rollback, or rollback at once: every plugin and data file equal to stable's at every point. (Rollback after a kill before `pending.json` says that there is nothing to restore, which is right.)
- The same with a kill at the deletes (18 points) and at every third of the other steps (mkdir, chmod, symlink).
- Real Codex turns after kills at 4, 6 (SIGINT) and 8: Squeal's text in the model's input, stable whole and working after the rollback, never our file as the original (fb1b33f04f).
- A recovery that is itself killed, twice: the third run is right.

## Run 2, one kill, then one of our installers: right

- From beta.198 by `install.sh`; `squeal update`, both rollbacks and `--uninstall --yes` from this beta: killed at every rename (uninstall: 1 to 12 and 40 to 42), then each installer, each rollback: stable whole in the end every time.
- Kill, then a Codex session, a marketplace commit, stable's own `install.sh` or a newer stable plugin, then our installer and rollback: right.
- Kill, then the user edits the files: the edit stays, and the installer refuses by name.
- A killed installer that stays as a zombie in a container without an init: the next `install.sh` and the next `squeal update` both repair and go on.

## Run 3, no runtime selected: right

- Hooks never ran, no data folder. Switch by `install.sh` or `squeal update`, a real session, rollback by either: no approval, the plugin folder unchanged, and every file and byte in the data folder as stable's adapter makes them at its first hook. Its next session works.
- Differences: `versions/0.1.368` has mode 755, the adapter's has the umask's (775 here); `runtime/current.json.sqlite` is missing until stable's first hook, which makes it.
- With commits and updates in between: no approval, hooks alive at every step.

## The normal path without a kill: right

- Stable to beta, commit, update, commit, rollback, commit: no approval at any step.
- From beta.198 by `install.sh`, with and without a commit that silenced it, and by its own `squeal update`: one approval, then none. Rollback and uninstall: stable whole.

## Two installers at the same moment

Nothing reserves `pending.json`: the second one overwrites the record of the first if both pass the check. In 5 runs (0 to 120 ms apart, `install.sh` with `install.sh`, with `squeal update`, with a rollback) one ended right, the other refused or took its own part back, and a rollback then gave stable's files.

## Tests

- `install-sh-rust`, `install-sh-codex`, `install-sh-containers`, `install-sh-claude-cached`: 165 of 165 on Node 26.13.0.
- The same on 22.19.0: 163 of 165 beside the Node 26 run on the same machine; both failures are `squeal update: No such file or directory (os error 2)` in `install-sh-rust`. That file alone: 122 of 122. The cause of the error was not looked for; it also came at the first look when suites ran side by side.
- `cargo test -p squeal-cli --test cli -- update::`: 75 of 75, run alone. The new unit test of `pending.rs`: 1 of 1.

## Notes, not blockers

1. A cut or empty `pending.json` stops both installers for good with a bare JSON error that does not name the file. It is written by a rename without fsync, so only a power loss can do it.
2. `squeal update` of beta.198 itself, killed and repeated, still saves its own files as originals. Only that old program is at fault.
3. While a first switch is half done, `squeal` says "The native program is missing. Mount ...". Running `install.sh` again is right, but the text does not say so.
4. A `ps` without `-p` (busybox) counts a zombie as running in `install.sh`.
5. After `squeal update` has installed a version, `install.sh` of the same version says "unowned directory", as before.
