PASS b69a31ba49014d320703456cbe05a13dc4e357b6

No proven blocker against D15 or the brief. One wording nit. The old mount
regression did not recur. For both external Git settings a named wait found
the new failure. **Plain status alone can still count the previous pass as
current until a real look.** I saw that on both versions, not just head.

Base `a8816c8a51afe3cd74ef82b6224b98c2809de717`.
`GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` gave the SHA above on a clean tree.
`git log a8816c8a51..HEAD`: six commits, from `53eabb21bd` through `b69a31ba49`.

## Verification and A. Shared random test

`git diff --check a8816c8a51..b69a31ba49` was empty. GitHub run 53030777173
(probe `ac33dc65bf`) checked out each pinned SHA separately. Both ran
`pnpm install --frozen-lockfile && pnpm run build && git status --short`, exit 0,
clean. Head `pnpm run lint && pnpm run typecheck && git status --short`:
5,682 files, 16 warnings, 2 infos, `tsrs --fast --noEmit` exited 0, clean.
Both built `cargo build --locked -p squeal-cli` and the test executable from
`cargo test --locked -p squeal-daemon --features dev-harness --lib --no-run --message-format=json`
(dev, no debug info or incremental compilation). Private material 53030383129
passed on head. No full-suite or release benchmark claim.
`squeal status --wait 60000` on the changed paths and review at revision 3:
partial list, no verdict after 60 s (remote dormant). The review path alone at
revision 5 timed out too, exit 3. That is not Rust evidence.

`HUNT_STEPS=28 HUNT_SHADOW=1 HUNT_SEED=<1..8>` with
`hunt::random_steps --exact --ignored --nocapture`: all 16 rows `HUNT CLEAN`.
Results compared by seed:

| |1|2|3|4|5|6|7|8|total|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|base|1443|1107|1620|1583|1453|1397|1463|1563|11629|
|head|1419|1107|1620|1583|1454|1398|1463|1563|11607|

224 steps, 500 cold engines, 185 settled and 55 intentionally left unsettled
per side. Checks before a listing: 1,118 base, 1,131 head. Both took 19 folder,
17 walk, 12 walk-tree, 10 foreign-writer and 11 shadow steps. Both counted
`ROW 032-1208 seen` 47 times. That known shadow case is excused by the harness,
not a passing comparison.

## B. End of a real run

Linux 53033458347, probe `77de822953`, `python3 -u "$TMPDIR/study.py" B`
with A's binaries, Vitest and Node 26.13.0. Two trials in parallel, disposable
Git repositories, one test reading a file, a flat folder and a recursive tree
together for the first time. External barrier files before and after the reads.
For tighter placements GDB paused the unmodified daemon at function entry.
Changed `aux/**` membership was a declared input, not a condition of the
assertion. File and directory contents, glob expansion and names could flip it.

For up to 8 s I sampled the keys, known states, results, auxiliary file names
and test execution log before any CLI query. Then `status --json`,
`status --json --wait=10000 a.test.mjs`, plain status again and another store
read. Controls: stop, set the store aside, run Vitest directly, start again with
an empty store at the same paths, compare the CLI and SQLite rows. Samples
about 15 ms apart can miss a shorter state. The history check also looked for
a wrong outcome stored at the final key.

|Placement|Completed per side|Examples|
|---|---:|---|
|Before read / after read|6 / 13|delete file or child, add name, rename directory or subtree, ignored child, glob, bind mount, external rules, unchanged|
|After run at `foresee`|20|root ignore both ways, nested ignore added, `info/exclude`, default and configured external lists, common and worktree settings, force-add, `update-index --force-remove`, `add -N`, commit, branch switch, new nested repo, glob, unchanged|
|First `key` / `full_pass` after run|5 / 8|file, flat, recursive, ignore changes, commit|
|First `foresee` at startup|2|flat and recursive additions|
|Overflow at `foresee`|4|new nested `.gitignore`, edit root `.gitignore`, empty commit, recursive addition|
|Warm mount|3|bind unchanged bytes during a second run, change another input, then edit under mount|
|Peer after read / `grow_files`|3 / 3|other worktree learns reads while this one changes selector and file, flat or recursive contents|

**67 completed per side, 65 changes and two unchanged controls.** 40 direct failures
and 27 direct passes. All 67 named answers, post-wait plain counts, final
keys, outcomes, result pairs and auxiliary names matched fresh on each side.
All 32 pairs with keys printed in both logs also matched across versions.
No wrong outcome at a final key found. 174 executions of the local test per
side before cold controls, including named waits and failure confirmations.
Both unchanged cases ran once. The peer passed in all six placements per
version while the edited tree failed. In 43 pairs stable before the query
on both sides, the largest added delay on head to the last observed change
was 47 ms (file after read). The two startup additions failed as expected,
with the final change at 192 / 218 ms on head vs 208 / 233 on base.

- **Shared limitation, proven.** In the same 21 cases per side the first plain
  status differed from fresh. After a declared membership change, the correct
  new key and names were there within 727 ms, but no current test result at
  8 s. Plain status counted zero current, not a pass. The named wait obtained
  a pass and the following plain status counted one current. This includes
  both ignore changes with loss. In a separate startup placement per side,
  unignoring through the external list at the very first `foresee` published
  key `5306a061` and the new name but never reached the test's first barrier
  within 15 s. Both probes timed out. These are **not** counted in 67.
  The 8 s observation cannot distinguish the catch-up delay of row 032-1286
  from a longer stall. No head-only delay was demonstrated.
- **External settings.** Clear the contents of `core.excludesFile` outside
  the tree or set `git config --worktree core.excludesFile /dev/null` with
  `extensions.worktreeConfig`. At `foresee`, head reused membership, then
  asked Git at 17 / 15 ms from release, before `full_pass` at 72 / 85 ms.
  The name appeared at 34 / 34 ms (17 / 17 base); the final key was present
  by 83 ms on head. At entry to the judging `full_pass` itself, head asked
  Git at 3 / 2 ms and the name appeared at 17 / 18 ms. No pass was stored
  in the gap. With no change, head took one `key` and first asked for Git
  status in `full_pass`; base took two `key` steps.
- **At rest.** No CLI requests until the new name appeared. From an edit
  400 ms after initial settlement, head asked for Git status at 29.564 /
  29.543 s respectively (base 29.562 / 29.562). Membership appeared by
  29.672 / 29.584 s (base 29.586 / 29.673). Even at that sample the stored
  result still said current at the **old** key on both. Plain status then
  counted zero current and the named wait produced the new key `d1ab45bb`
  instead of `c5d92c3c`. A periodic look finds the change, not instantaneously.
- **Watcher loss.** Alternating renames exceeded the 16,384-event queue while
  the daemon was paused. All eight traces showed loss, fresh Git status,
  then attachment. Head saw loss at 40 to 44 ms from release. The recursive
  change failed and the commit passed. Neither ignore case published a stale
  pass. `squeal-watch/src/native.rs:139-148` now checks live mounts too.
  On all three warm bind mounts, head stored the failure before the first
  status (last sample change at 396, 463, 485 ms). On base all three first
  plain statuses still counted one current and zero failures around 0.5 s;
  the named wait found the failure. No such delay with a first-run mount.

Setup: smoke 53032817534 failed before testing (optional debug package 404).
With only required packages, 53033045822 reached both gates on head. Deleting
the file at `foresee` and a peer child at `grow_files` both agreed with cold.

**Partial watch.** Run 53034891228, `c037e92ed3`, injected `ENOSPC` on the
second and later `inotify_add_watch` calls via `strace`. Three refusals per
trial. A flat addition, a recursive addition and a deletion after the read
all produced the right failure, key and counts before and after the wait on
both versions. Last changes in 471 / 471 / 525 ms on head vs 1,592 / 473 /
455 ms on base. That job failed a separate fixture precondition: its external
list trials assumed `aux/visible` absent from `file_hashes`, but it was there
before mutation on both sides. No conclusion from those trials.

**The interval before the next look, proven on both.** In 53035260469
(`4f1294db2e`) the test itself now fails when `git ls-files --others --exclude-standard`
lists `aux/visible`. I put that assertion in the original commit, created the
ignored file afterwards and checked Git's answers before and after the edit.
Four trials per side: the same external file and worktree changes, each
with an early named wait and separately with only a pathless read until
the regular look. Results:

- At 218 to 227 ms after the change, **4/4 on each side**: plain status counted
  one current and zero failures. The store still held `4efce13` pass, though
  Git now listed the file. The early named waits gave failure (exit 1), with
  even the following plain status and store read done in 765 to 781 ms on
  head and 695 to 789 ms on base, measured from the change.
- Edit 34 s after settlement instead. Plain status did not cause an early
  comparison. The first regular Git status was 55.932 / 55.954 s after the
  edit on head, 55.956 / 55.957 s on base. At the sample 300 ms later, the
  old pass was stale, the new key `fcccd35` present, and plain status counted
  zero current. All eight named waits and final stores agreed with direct
  Vitest and the empty-store controls: failure at `fcccd35`, no pass there.
- `listing/git.rs:146-153` and `assembly/seldom.rs:176-192` check the common
  config and `info/exclude`, not these two sources of change. The quick
  answer is not proof of freshness. Keep the separate judging and comparison
  passes. For follow-up, use this assertion to test the interval if changing
  the plain snapshot contract or adding watches for external Git settings.

## C. Paired CPU and edit to answer

Linux 53033245744, probe `6fde98fa4c`, `python3 -u "$TMPDIR/study.py" C`.
Same runner and A's CLI binaries, fresh repository each time, 204 Vitest files,
one `readdirSync` each. After all 204 passed, edit 12 different tests one by
one to list a new folder. Time from just before writing through return of
`status --wait=15000 --json <file>`. All 72 waits returned pass. Each trial
ended at 204 current, 216 executions, no further execution in 2 s.

|Pair, in order|Total CPU s|Startup s (CPU)|Changes s (CPU)|Wait median ms|Slowest ms|
|---|---:|---:|---:|---:|---:|
|1 base|42.82|37.11|5.71|506.5|511|
|1 head|41.84|36.78|5.06|452|459|
|2 head|41.83|36.80|5.03|453|472|
|2 base|42.51|36.92|5.59|487|512|
|3 base|42.61|36.92|5.69|504|526|
|3 head|41.70|36.83|4.87|442|471|

CPU from `/proc` user and system ticks, including reaped children and live
descendants of the daemon, not the CLI caller. Snapshots at first settlement
and 600 ms after the last wait, not atomic. Steal 0 of 22,820 ticks base,
0 of 21,869 head. Across 36 edits each, median / slowest 503.5 / 526 ms base,
451 / 472 ms head. Changes cost 16.99 vs 14.96 CPU seconds in total, 12% less
on head. Including startup: 127.94 vs 125.37, 2% less. These are dev builds
and requested answers, not a release benchmark or push latency.

After measurement on head: `cargo test --locked -p squeal-engine --lib a_look_takes_the_known`
1 passed, 0 failed. `cargo test --locked -p squeal-engine --test assembly -- --include-ignored --test-threads=2 --nocapture known_files:: seldom:: rests::peer:: a_comparison_before_the_closing_look`
reported 27 passed, 0 failed. **Two did not exercise mounts**: `not tested: this host allows no user namespace`.
The 25 exercised included the comparison before closure and two
`seldom::latest` clock cases. The simulated times to detect a silent edit
were 298475, 291475, 299500, 299500 and 299500 ms. At seven and nine ticks
from the previous look the listing took one and two looks respectively.

## Independent checks

- A saved result must describe the test's read, not just the next inventory. Look for an old pass at the new key, also transiently, before a named wait can force a comparison.
- Treat a new directory as only a first look if no earlier walk, glob, environment or previously followed tree already counted it. Test file, directory and recursive inputs together.
- A peer can extend a read set, not attest this worktree's disk. Its own edits must survive withdrawal, regrowth and publication.
- Check the watcher at subscription replacement as well as drain. A partial pump, pending hint, loss, coverage gap or new mount is not evidence that the file list stands.
- An unreported exclusion change can invalidate membership without changing any prior file's bytes. Separate the closing look from judgment, waits, hooks, and reads of the stored inventory. Check both clocks on the five-minute limit.

## What fits by inspection

I read `row-1220-run-looks.md` from `a7cb9a8c95` after making the list above. The review and the board row are not in the pinned tree.

- `assembly/writer.rs:361-365` now scopes reuse to the staged look. `confirm.rs:290-301` observes directly. `complete.rs:439,466` takes a separate full pass. `complete.rs:372-399` allows a shared proof only after another judgment, at the same epoch and withdrawal counter. The earlier stale hook confirmation took the shortcut inside that direct observation.
- `keying/mod.rs:108-122,207-220` checks the runner's file lists, closure paths and glob directories before registering new directory reads. The plan still sets `answered` on an unseen environment or walk name. `listing/trees.rs:300-337` distinguishes a first observation from a moved one. `writer.rs:694-705` still strikes moved views from launch evidence. `outcomes/mod.rs:346-391` requires new inputs to have stood through the run. `scan/cache.rs:146-167` retains walks other than the extended or withdrawn files' walks.
- `seldom.rs:106-112,156-172` uses the longer elapsed time on the two clocks. Reuse needs at least one tick of room. The timestamp is retained, not renewed, when the Git counter stands. A changed pass can instead return to the first, short interval.

**Proven nit.** `listing/NOTES.md:87` says the closing look asks Git nothing. `listing/git.rs:171-173` calls `head_is`, which executes `rev-parse --verify HEAD` (`squeal-wire/src/tree/mod.rs:150-152`). Say it can skip the membership query. `git_looks` counts fresh membership requests, not all Git processes.

## Limits

No macOS, physical second machine, Node floor, release build, full suite,
`bench/`, formatter or clippy run. No independent live environment-only
folder marker, real harness hook in the short window, full five-minute
wall-clock pause, or proof about every interleaving. The glob tests cover
walks. The environment-only guard was checked by reading. The long pause
and hook comparison have the targeted engine tests above. The live daemon
checks compare selected JSON fields and exit codes, not all protocol bytes.
