# Combined review of beta.268

**PASS.** 0 blockers, 1 timing note, 1 documentation nit.

`GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` gave
`11feca8f070a2c3bf547d218b6aaa466f64eb065`. Clean. Base source
`8e530fd8385270c4a2a0f78a3236a0935d1b761c`. The paired control is the
published tag at `42c5c4bf2f27b14638229819ff1e3c0a6238b37d`, not the source
before its stamp. This reviews the combined source, not a release package.
Setup ran `pnpm install --frozen-lockfile`. `squeal checks` listed 0 files,
stopped until start at revision 0. `squeal status --wait 60000` for this
report returned 3: no daemon, no verdict. No local builds or tests. Hosted run
53231158796 builds both with `cargo build --release --locked -p squeal-cli`.

## What the status reader can claim

`15ae0de91f`: `squeal-states/src/lib.rs` gets the legacy start only from a
live worktree's daemon record. `waits_since` (formerly `pool_since`) is set
for either live implementation. `Reads::native` therefore needs it set and
no legacy start. In `pending_file.rs` only then can a queued file with no
open run take `runningNow` from running keys of its own lane. This changes
neither a test's own pending state nor the decision of a named wait.

53231158796: both release builds finished (4m35s and 4m38s). On the candidate
`pnpm run lint` checked 5,691 files (22 warnings, 2 infos), `pnpm run typecheck`,
`pnpm run build`, `git status --short` and `git diff --exit-code --stat` exited
0, no drift. Liveness setup failed: the copied executable had no adjacent
runner bundle. Run 53231839226 set `SQUEAL_RUNNER_HOST` to the matching
bundle and used those same binaries (digest prefixes `1a1aa06e`, `73fadc31`).

Held `a.test.mjs` in node:test, edited `own.test.mjs`, then `status --json`
and `status`. Twice live: queued behind `a.test.mjs`, `others: 0`. After
`stop`: down, 2 queued. After SIGKILL: down, one stored running mark still
counted and shown in the existing Running line, no `runningNow` in either
case. On the same store after native stop, 0.1.812 started, ran both edits,
returned 0 for both named files, then stopped. Native status during that run
showed the actual start in `behind`, not `runningNow`. Three store integrity
checks returned `ok`. No package installer or live store involved.

## The named waits

53232248753, harness `0a0fab87b2`. In each pair, the same runner machine,
matching committed bundles and fresh stores. Four commands together:
`status --wait 15000 --json` for a test, a source, a folder, and both tests
plus the source. Then `run tests lib.mjs --wait 15000`. Expected the first
test to fail in one round and pass in the other, the second always to pass.

- 48/48 candidate waits: correct exit (24 each of 0 and 1), result, complete
  current file set and identical `selection` and `wait`. All 12 follow-up
  runs matched. 60 candidate hooks (session start and tool batches), maximum
  80 ms. Each of six failures appeared in one batch, none twice.
- Recreated node:test after the source selected only its remaining reader.
  The control missed the returning reader once (green source in 48 ms).
  The candidate took 659 ms and named both. The new reader sleeps 350 ms.
- With a throwing Vitest config and a healthy node:test reader, twice the
  control passed the source in 10 to 12 ms, twice the candidate gave exit 3,
  `runner-failed` in 1.016 s. The retry before refusing a partial pass is
  intentional (1416). `run tests` also gave 3. Restoring the config gave
  all eight right verdicts, within 3 ms of control.
- An ignored directory listed by Vitest: changing only its names changed the
  result even at revision 0. Another case checked existence only, with 25
  ignored writes beside an imported source edit. For a removed import, the
  source lost one reader, the folder and combined selection kept both.
- Another worktree entered the body first and wrote the same key. Two rows,
  one distinct key per path. Both worktrees ran the test on both builds;
  this does not demonstrate avoiding duplicate execution.

**Timing note (proven exceptions, not a proven regression).**
The harness was red on three jobs. Besides the omitted
reader above, three correct pairs exceeded +500 ms: dropping an import, red
source +698 ms and green multiple +668 ms; ignored writes, red source +801 ms.
For the same edits another concurrent command gained 591, 773 and 730 ms
respectively. Follow-up 53232568733 separates the calls and compares the
four-way race with alternating build order. The first observations stand.

53232568733: all 100 comparisons agreed on files and verdict. Of the 20
isolated commands, the largest increase was 18 ms. The 20 groups of
four raced for the first answer: 16 individual waits lost
more than 500 ms, 15 gained more than 500 ms. For each group the last answer
was at most 6 ms later than the control's last. Both builds put three waits
near the ordinary one-second period (`status_wait/pace.rs:39`). The strict
per-command target was missed. I found no clear new delay for normal use.
Keep both isolated and four-way measurements. Compare the last answers too,
so changing which waiter finishes first is visible apart from a slowdown.

## Random comparison

53232840746, `random-hunt.yml` with a test-only overlay `d970faa156`.
The workflow checks its parent and excludes only itself and `tests/hunt`
from the clean diff. One launch, 18 steps per seed, groups on. Added the
paired catch-up edit and loopback cuts of the previous review. Raw counts:

| Seed | Place | Results compared | Catch-ups | Edits between batches | Processes with multiple batches |
|---|---|---:|---:|---:|---:|
| 123 | local | 1,029 | 1 | 2 | 9 |
| 124 | loopback | 1,075 | 2 | 1 | 2 |
| 125 | local | 836 | 1 | 1 | 9 |
| 126 | loopback | 1,080 | 2 | 2 | 2 |
| 127 | local | 993 | 1 | 2 | 11 |
| 128 | loopback | 1,083 | 1 | 1 | 2 |

All six printed `HUNT CLEAN` and then `1 passed; 0 failed`. 108 steps,
6,096 results. Each loopback logged both reset and refusal in the substitute
transport and `settled true` after each restart. No real network loss,
config, lockfile, shadow or deliberate fault patches in these six seeds.

## Hung teardown and a session ending without Stop

53233629974, harness `b68179ea87`. Manual Vitest check with nine files.
`run suite t0.test.mjs --wait 25000`, wait for global teardown to begin a
45 s sleep, edit an unrelated file, then `run suite --wait 25000`. Both
exits 0 on both builds. Control: 0.830 s, 1.307 s. Each batch of four got a
new process and both setups found the previous process alive. Candidate:
0.799 s, 5.884 s. One process ran the remaining eight. Its setup started
5.324 s after teardown began and found the old process gone. The extra
4.577 s separated the two processes in a forced hang. The wait did not
reach the 10 s limit in `assembly/run/kept.rs:12`. Process exit does not
prove graceful teardown or release of persistent locks.

Two sessions registered. One read the failure and sent SessionEnd without
Stop. A third opened and ended before the survivor read the third edit.
Across three PostToolBatch calls per edit the survivor saw FAIL, PASS, FAIL,
PASS once each on both builds. The 21 candidate hooks exited 0 in at most
30 ms, including SessionEnd in 8 to 10 ms. With the named waits that is 81
candidate hook calls, none near 1.8 s.

## What fits and what to keep

- The daemon uses the checkpoint reader selection plus paths below a
  folder. Waits check the exact count, project, path, key and failure state.
  A changed revision before the last question is allowed. Keep the final
  checks against the daemon's observation, disk, holds and stored rows.
  A priority hint alone cannot prove a source has no other readers.
  Keep failed-runner and setup checks even if all known readers passed.
- Listing a directory and observing its existence remain distinct. A new
  name in a listed directory can matter even if no tracked file changed.
  The faster drain above three quarters of a batch changes when names go
  out, not which observations count.
- Reusing a process needs the same check, runner part, host identity and
  edit generation. A retired process can hold up the next group. Ending
  one hook session must not discard the unread results of another.

**Documentation nit (proven).** `rust/crates/squeal-cli/src/status_wait/NOTES.md:37`
says “Sources and folders have no such proof”. Since 032-1396,
`by_name::asked` accepts both, `registration/analysis/selected.rs` supplies
what they select and `own_proof::Look::told` compares the set. Update that
paragraph to describe the last question and the checks above. Distinguish
its 500 ms cumulative comparison budget from up to 2 s for listing. The
question including listing gets at most half the remaining wait.

## Not tested or not verified here

No package install or upgrade, large existing store, memory measurement,
real SSH loss, macOS probe or standard benchmark (beta rule 6d). No repeat
of full CI. At the single read for this SHA, `ci.yml` 53229342642 had passed;
`rust-parity.yml` 53229337369 and `rust.yml` 53229339946 were still running.
The latter had a failed macOS daemon-registration job. Final results and
cause are not established here. This verdict is for the source review only.
