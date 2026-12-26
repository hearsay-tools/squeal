FAIL 9b9990bb612b9e2137303c09b2ac9330b767146a (row 032-987 half two): one blocker, B1

Reviewer: Claude Opus 5.6, reading Claude code. The invariants were written down before the diff was read.
Runs: real Codex 0.180.0 with a git marketplace of my own, the real stable 0.1.812 plugin and its real downloaded runtime, the published betas 190 and 197, release builds of the candidate (.903, .904) and of half one (.901, .902), a sandbox with 8 CPUs.
Not run: 0.2.0-beta.198, which was not published yet. Its files in Codex's folders are those of 197.

## B1 (blocker): a first switch that was interrupted costs stable's Codex hooks at the next rollback

1. A user of an earlier beta runs install.sh to get this one, and it ends in the middle (Ctrl-C or SIGKILL).
2. They run it, or `squeal update`, again: exit 0, Codex works.
3. Later they go back to stable: exit 0, "Activated TypeScript".
4. In Codex all ten hooks of stable now fail ("SessionStart Failed"), and nothing repairs that: `dist/runtime.mjs` of the selected runtime is still ours, and it starts a native program that is gone. Stable renews its runtime from that same file, so never again.

| interrupted at | then install.sh or squeal update | then rollback | half one, same moment |
|---|---|---|---|
| write 3 to 14 (about 35 ms) | goes on | "done", stable's Codex hooks dead | goes on, rollback right |
| between `previous.json` and `installed` (about 165 ms) | both refuse for good | both refuse for good | rollback still right in part of it |

- Seen with SIGKILL and with SIGINT, by install.sh and by `squeal update`, on real Codex.
- Cause of the first line: a runtime that equals ours and has no record is taken as `known`, and then **our own file is saved as the original** ("beta saved as original: 2" in `previous.json`). In `install.sh` it is `codexRuntimes` with `manage(path, codexRuntime, true, before)`, in Rust `CodexRuntime { known: node == native }` in `update/codex.rs`.
- Cause of the second line: `previous.json` no longer has the plugin's files while `installed` still has them, and the second loop in `originals` (`history.rs`) and its mirror accept only our bytes there, not the original's.
- The base has the same kind of fault at a first install (20 of 24 kill points stay stuck there, 10 of 14 here). But it refuses aloud; it never says "done" over a dead stable.
- Wanted: write the records before the files they describe, and never record our own runtime as an original. Then the "equals the original" rule of half one covers a repeat. A test: end the switch after the first runtime is written, repeat it, roll back, and compare the data folder with stable's.
- `~/.codex` moved away during a rollback or a switch (note 1 of half one) ends the same way, by the same rule.

## Right

"Right" means: the version asked for, real Codex turns with Squeal's text in the model's input, only that installation's daemon running, and after a rollback every file of the plugin and its data folder equal to stable's.

- Stable to C, commit, C to C, commit, rollback, by install.sh and by `squeal update`: right, **and Codex asks for no approval at any step**, not even after the rollback.
- 190 and 197 to C, also after a commit has silenced 190: right after one approval, which the installer asks for. Later commits and updates ask for none.
- C to 190 and to 197, there an approval, then rollback, or on to C again and rollback: stable whole each time.
- Newer stable in the marketplace, adapter 1.0.4 or 1.0.5, with the same or other bytes: update and rollback right. Half one still refuses on "same version, other bytes"; this half does not, unless an earlier beta's records are still there.
- `codex plugin remove`, update, add again: right. `install.sh --uninstall`: stable whole.
- Several runtimes: all get ours. One that the user edited and that is not selected stays as it is, through update and rollback; the selected one, edited, deleted or a link: refused by name, nothing changed. A plugin file that the user edited stays.
- A runtime folder that is gone: goes on, rollback right.
- Stable's background download under way during the switch: install.sh refuses until it has ended, so it cannot select stable again afterwards. Then right.

## Tests

- `install-sh-rust`, `install-sh-codex`, `install-sh-containers`, `install-sh-claude-cached`: 157 of 157 on Node 26.13.0 and on 22.19.0.
- `cargo test -p squeal-cli --test cli -- update::`: 75 of 75, run alone with four test threads. An earlier run beside the Vitest suites on the same machine had 9 failures; see the file of half one.

## Notes, not blockers

1. **Not repaired: a user whose Codex never ran stable's hooks before the beta** (`plugin add`, then install.sh, no session between). No runtime is selected, so the earlier way stays, no better and no worse than half one:
   each marketplace commit silences all ten hooks until the next beta update (3 of 3 commits). If the user approves stable's files instead, stable's daemon and the beta's run side by side in the same worktree, until the next update takes over; that one asks to end the session first, then is right.
   Decide whether that may ship. A way out: the installer publishes the plugin's seed into the data folder and selects it, as stable does, and then puts ours in.
2. A marketplace that brings a plugin with a **seed newer** than the selected runtime: from the next session, after an approval, Codex runs stable's runtime until the next beta update takes it over (then right, rollback right). The seed has been 0.1.368 through 0.1.812. It must not be raised while the betas are out.
3. After `plugin remove`, an update and `plugin add`, Codex has Squeal's hooks twice (the plugin's and `hooks.json`), as with the earlier betas.
