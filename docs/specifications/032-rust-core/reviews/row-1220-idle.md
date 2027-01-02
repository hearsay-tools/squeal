# 032-1220: idle full scans on Linux

**PASS `33b838b7281962ac48bcb89e53108be067111ac3`** against `e33e32e0183bfba429ee4fe4d2be26fa885dd7e8` under process 6d. No open beta blockers. B1 on `382b81bf8469d4ff9995d94e7fa2828b8da0b99d` is fixed. B2 remains a proven, accepted limit outside normal use.

## Verification

The checkout started at `d9324486e7`. I fast-forwarded the clean review branch to each pinned commit. `git rev-parse HEAD` gave the repaired SHA above. `git status --short` and `git diff --check e33e32e018 HEAD` printed nothing. Private-material check 52923460844 passed on the first candidate. On the repair, 52926844615 was pending at inspection. `squeal status --wait 60000` for `seldom.rs`, `inotify.rs` and `mounts.rs` exited 3: no verdict, remote dependencies differ. That selection does not cover Rust.

Engine probes used `cargo test --locked -p squeal-engine --test assembly --no-run` with an added test harness. Real clones, native watches, one `node:test` file per tree. The harness acknowledged writes, read `WorktreeEngine::status` without requesting a look and compared with direct execution. Times are supplied to `step` in 30 s ticks except for the real daemon and mount cost. Results below come from the samples, not the job conclusions.

## B1. Closed: bind mount hid an edit for 300 s

Run 52924335616, `bind`: import `./src/v.mjs`, expect 1. After 15 idle ticks bind a sibling directory over `src` with `v.mjs` exporting 222. Both direct runs exited 1 with `wrong input 222`. Base reported current FAIL at 30 s. The first candidate kept the original key current PASS at revision 0 through 270 s, then FAIL at revision 1 at 300 s. The watch stayed on the hidden directory. Nothing in `assembly/seldom.rs:84-87,111-121` checked that coverage still held.

Run 52927197237 on the repair: both bind and unmount changed the verdict at 30 s. Edits in the mounted directory and after unmount took 100 ms. Binding a single file kept all 15 idle scans and caught edits within 30 s. A bind undone between ordinary ticks caused no scan. The next edit took 100 ms. A bind during watch registration that stayed mounted gave FAIL on that same tick.

Thirty sibling bind/unmount cycles gave no loss and only the expected scans at ticks 10, 20, 30, 40, 50 and 60. With 300 extra mounts the next ten ticks still gave one scan. At 324 total mounts, 500 optimized `Mounts::now` + `moved` + `none` checks on unchanged mounts took median 1.475 ms, p95 1.543 ms, max 3.583 ms. Not a whole-engine benchmark.

## B2. Proven limit: temporary mount during watch registration

Run 52927197237, `fleeting`, failed. A same-content bind over `trigger/` prompted a rebuild. A test barrier bound another directory over `src/` after the mount snapshot and removed it just after `add_tree` (`squeal-watch/src/inotify.rs:64-79`). Both snapshots matched at `107-112`, but the watch followed the temporary directory.

After scans at ticks 1, 3, 7, 15 and 25, an ordinary edit of the real `src/v.mjs` failed directly (`wrong input 222`). The engine kept the original key current PASS at revision 0 through 270 s. Only at 300 s did it report FAIL at revision 1. The coordinator accepted this timing-dependent case under 6d. For later: hold a mountinfo descriptor across registration and check `POLLPRI` for intervening changes. On change or uncertainty keep 30 s until a clean registration. Preserve the sibling churn control.

## Other comparisons on the first candidate

First sample without the old pass, **same on both sides** in 52924335616 and 52925464122:

| Change | Time |
|---|---:|
| Nested `.gitignore` | First drain |
| Ignored file, new directory filled at once, directory moved from tmpfs, rename over empty directory, committed submodule edit | 100 ms |
| Linked package, package linked from that package, external preload read by the test, new ignored name in a listed directory, checkout on main or linked worktree | 30 s |

**Also on base:** with no prior observed reads both kept the pass through 330 s for plain filesystem reads including an outside file and `.git/info/exclude`, despite direct failures. The exclude edit itself triggered full processing at 30 s on both. This does not prove key coverage. The table uses seeded observed paths or directory for ignored, missing, listed, branch and nested ignore inputs, and a real `--require` preload for the outside file.

Run 52925464122:

- Injected `ENOSPC` from the twelfth `inotify_add_watch` onward. Both changed from no limit to `Folders`, found the new file by 30 s and scanned on all 12 ticks under the limit.
- Filled the 16,384-event queue before editing an import. Both reported `watch: Dropped` and current FAIL by 500 ms. A one-hour wall-clock jump forward forced a look on the next tick. After a two-hour jump back the candidate scanned on ticks 10 and 20. Explicit reconciliation scanned immediately and again at 30 s. `assembly --ignored --test-threads=1 seldom::` gave 9 passed, 0 failed, including failure and event resets.
- In 12 idle engine minutes ticks with a revision write fell from 24 to 4 for one tree and 120 to 20 across five linked trees. Each candidate tree scanned at ticks 1, 3, 7 and 15. All retained the current pass.

## Random comparisons and controls

Seeds 912241, 912257, 912263, 912271, 912287, 912313, 912331 and 912337 shuffled tracked module replacements, package edits, ignored file edits, ignored directory entries and same-commit branch changes. Each change followed a measured ten-tick interval between scans. In 52925464122 all 72 candidate samples at 30 s matched direct execution. All eight final outcomes and keys matched a fresh engine. The run failed because disabling the snapshot comparison caught no listing fault. A directory changed within 50 ms can force a scan independently (`listing/scratch/unmoved.rs:38-43`).

Run 52926331171 separated the listed directory from the watched ignored file, waited 125 ms and put the targeted change last. Again 72/72 direct and 8/8 fresh comparisons matched. Disabling each of `seen != self.seldom.seen`, `index.switched` and `environment_moved` separately produced **8 stale passes in 8 seeds per fault** at 30 s. Each fresh engine failed with a different key.

## Real pause

`cargo build --locked -p squeal-cli`, then `squeal daemon .` in a disposable repository. After 458 s idle, stop the daemon with `SIGSTOP`, edit a linked package, confirm `wrong 222` directly and resume with `SIGCONT` after 305 s. A wrapper timestamped `git status` calls. Read stored outcomes before asking for status.

- Without a registered session, 52925231853 failed its 31 s assertion on the first candidate. In 52927528315 both base and repair went from one watch descriptor to zero and neither scanned within 31 s of resuming. Both exceeded the 600 s unused-engine threshold. The registered base scanned within 1 s. The repaired arm lost its measurement when a transient descriptor closed during the probe's enumeration.
- Run 52929970715 fixed the observer and compared registered sessions. Before the stop, base scanned 15 times after registration and repair four times. After resuming, both scanned at about **0.98 s**, still had only passes stored at 1 s and recorded FAIL by 5 s. Both retained one watch. Both then reported `Known failures: 1 (1 test); all 1 test file current`.

## Not tested

No macOS, Node floor, physical suspend, repository-wide lint, typecheck or build, full Rust or parity suite, release benchmark or release qualification. No repeat of unaffected original cases on the mount-only repair. No claim for changed global excludes, memory-mapped writes or a dangling link in a listed directory whose target becomes a directory.
