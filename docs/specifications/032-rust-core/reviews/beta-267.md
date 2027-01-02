# Combined review of beta.267

**Verdict: PASS for `8e530fd8385270c4a2a0f78a3236a0935d1b761c`.** Blockers: 0. Notes: 8 (N1 to N8).
Its stamp `42c5c4bf2f27b14638229819ff1e3c0a6238b37d` adds version strings and rebuilt bundles only.
This does not replace the separate review of 1385, which had no verdict yet when this was written.

Notes that need a row: N4 (before the stable Rust release), N1 and N7. Tests to repair:
N5, N6 and N8.

The review began at an earlier head. `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` gave
`a0e5bf3fc10b80b45aa33dfbc04213c0b07ca426`, clean. Base
`042cc93be8878074695c64b251ac18cdcd730684` (source of beta.266).
The first is unstamped. This is a review of the two sources, not of release packages.
`pnpm install --frozen-lockfile` was done at setup. `squeal checks` reported zero
listed files. Stopped until start at revision 0. No local builds or tests.

## Invariants before looking at results

- `assembly/learn/beyond.rs`: subtract imports from shared reads only for a
  confirmed walk of the actual selected key. When an import goes, an independent
  read has to be reported again. A mark alone cannot keep a path in the key.
  `own-modules.ts` requires the last preceding whole write to match every served
  transform, no competing touch and a plain leaf. `turn-imports.ts` shares a
  transform, not the disk lookup, within one project and turn.
- `listing/git.rs`: the watch, index, ignore lists, settings and HEAD must still
  support reused membership. A failed look proves nothing. `first/aside.rs`:
  the short listing cannot judge an ended run. Subsequent changes must bar it
  even while it waits. After 30 s a clean run gets a whole listing attempt,
  not a guaranteed publication time. A cut run can instead be queued again.
- `registration/shared/reuse.rs`: failed enumeration has a retry time for that
  export only. Importing rows is not evidence that a different key is current.
  Compare both content and eligibility, including after switching back.

## Evidence

- Linux 53129833436: `random-hunt.yml`, test-only overlay `46c9059317`,
  97 to 112, four orders, 24 steps each. Local and loopback, with and without
  the catch-up step. As in the previous review, this uses `HUNT_ONLY` without
  config, lockfile or shadow. Reset and refusal are followed by engine restart.
  Raw logs: 16 `HUNT CLEAN`, 384 steps, 384 peer session cycles, 16,952
  result comparisons, 15 catch-ups. All eight loopbacks recorded both injected
  errors and both `BACK ... settled true`. No red seed.
- Linux 53129896224: paired release builds, plus copies linked with a counter
  for rows returned by SQLite. Only the cost comparison uses the latter.
  `cargo build --release --locked -p squeal-cli` succeeded on both commits.
  On the initial head `pnpm install --frozen-lockfile`, `pnpm run lint`
  (5,690 files, 22 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`
  and `git diff --exit-code --stat` exited 0. No `git status --short` output.

- Delta `17d4158580045a5afe82cab2ef912fbf665a9ff1`: 1362a plus an empty
  list of names on the commit refresh. `drive/by_name.rs` requires current
  results for all projects and a disk and shared-state check. `status_wait/by_name.rs`
  matches the result and key, then checks again after reading. 53131143002
  exercises the two call orders, plus seeds 113 to 116.
- `15f02b8d1a4db3e0226c3f770f16d43ef561b1e8` changes only the test
  in `registration/moves/left.rs:232`. Five delayed calls now cost 3 s.
  A 3.5 s bound still enforces a single listing and the report assertion stays.
  The coordinator tracks the two known reds at `run/told.rs:459,553`.

### Named status and the commit look (1362a with 1376)

53131143002: 4 clean seeds (64 steps, 3,169 comparisons, both cuts and
both recoveries in each loopback). Four focused tests green. The first
attempt did not prove overlap. In one order status had already returned
before the edit. 53132016645 (`15f02b8d1a`, test overlay `d5f690cd03`)
paused the commit refresh after claiming it, or the named lookup before
confirmation, for 260 ms. Both active in each of four cases. Changed the
test itself or its imported module while waiting. Commit first: exit 1
both times. Named first: exit 3 both times. All four follow-up waits:
exit 1, fail. No old pass after the edit.

### Content and delivery

53131505479: seeds 26701 and 26702. Two worktrees with distinct bytes,
interleaved. Write a file, read it back, write a module from those bytes,
load it (Vitest computed import, node:test file read). The input is also
read and imported via a helper, then that import goes and comes back.
For node:test the read is also declared in `inputs` (1364). External
writes before and after to the generated module. Twelve edits to the
input after a body marker. Each step compared with a cold `vitest run`
or `node --test` in a separate directory and three hook reads. Vitest
local and node:test local and loopback: 84/84 final states agreed,
42 FAIL and 42 PASS notices, exactly one per step. Vitest loopback:
three runs of the first green body, but unknown, not current. Reported
inputs changing in `out/a.txt` and `out/generated.mjs`.

53132128828: another 28/28 Vitest loopback states, 14 FAIL, 14 PASS,
with the generated module and file outside the project. This variant
shares those paths with the cold run. It does not test the exclusion
of a generated file inside the project. 53132806150 repeated
with `mkdtempSync` **inside** the ignored output directory, including four
edits after the marker. 28/28, 14 FAIL, 14 PASS. Both worktrees ran on
the machine. Total 140 agreements, including 112 in-project cases.

**Proven note, not new.** For the fixed names inside the remote project
both beta.266 and head gave the same initial unknown (the two red jobs).
`listing/scratch.rs:183-195,246-253` does not extend the verified local
rewrite exception to a name that another remote run could have made.
Head on the next, red edit: one first FAIL, named exit 1 despite no saved
pass or failure. Repair: one FAIL -> UNKNOWN, named exit 3. No false
recovery. Stable on the red edit read 1 but loaded 0 and stored pass.
Stable's CLI lacks this hook subcommand. Do not copy stable's treatment
of the rewrite. A follow-up would need evidence of the bytes served
and other writers on the machine itself before accepting those results.

**Proven note, wrong pass on both betas.** Separate from the agreement
count. 53133113998, seed 26712: the test wrote `export default 1` from
the edited source. During a 350 ms gap a second process replaced the
output with `export default 0` before the computed import. On the machine
in a new directory, named status said current pass, exit 0. No failure
notice. Cold Vitest failed. 53133851319 repeated on two worktrees in
random directories. Head, beta.266 and stable each gave 2/2 wrong passes.
53133922304 used predictable `out/v2/generated.mjs` in a newly made
folder. Head and beta.266 again 2/2 each. Not evidence of an increase.
Locally, with a fixed name in an existing folder, both betas returned
unknown (exit 3) in both worktrees even after two red retries. Stable
gave 2/2 wrong passes. The initial local probe on head stayed without
a verdict through subsequent clean rewrites too.

`listing/scratch.rs:183-195,225-236,246-253` still admits `Kind::Made`
on a machine independently of the local verified-write check. A new
folder is not proof of who last wrote the bytes. Follow-up: carry a
served-versus-written mismatch from `own-modules.ts:61-65` and reject
that module as scratch even under a newly made or random directory.
Exercise with the two-process test above and a no-interference control.

### Edits under load

53131925436: Vitest named edit check, local and loopback. Edited a long
target while a sibling was still in teardown. Forced `git status` exit
128, a warning, then a 7 s delay. With another unfinished file this is
the wait case (1353). The finished sibling and target failures and both
repairs were told. Each settled without another edit. Paused loopback
replies 40 s on the next repair. Settled in 40.9 s. Then one edit every
4 s for 180 s per arm, repeating the three Git faults. Both jobs red on
a strict body count: 43 of 45. Writes 44 and 45 (both green) were
superseded during the slow Git look. All eight failures and eight repairs
per arm are in the transition rows. Both finished all current.

53132901027: this time waited for both siblings to finish and changed
the only live file during its 20 s body. All six old bodies started;
none reached the end marker. Both arms kept the finished failure and its
repair. In each, the three new target bodies started within 2.0, 1.8,
11.4 s respectively of the old body starting (same three Git faults).
The next repair waited out another 40 s pause in the connection, 40.8 s
to current. In 180 s on each side, 43 more edits, 4 s apart except 14 s
after the delayed Git call. No missing body. Slow edit to body end:
10.64 s local, 10.70 s away, before the next write. All seven failures
and seven repairs in each stream recorded. All three files ended current.

### Imports and handoffs

53132388264: eight Vitest files both reading and importing. `export` and
`ci publish` to a bare origin, two source edits (one red, one green),
remote refused, local planning, match-local, lookup-only. All four
receivers had exactly the keys of a cold run of the receiving engine.
Fresh and stable-used took the six matching files from head, none for
the two changed files. Named waits on changed and unchanged: 3 and 0.
Both took **zero** from stable. The job expected six and failed, but
none of the eight donor keys matched. Status identified the difference:
`3+observe.7` vs `4+observe.10`. Both named waits returned 3. Both used
stores retried a failed first fetch after about 2 s. No old pass.

53132566728: 32 Vitest files. `stop` during a marked 1.8 s load, eight
other clean edits in flight, one more break while down. At takeover
status initially said 32 not current. Then `failures` and the named wait
found exactly four failures (3 to 6) on each side. Head ran all 32
after stable 0.1.812, just the 12 edited files after beta.266. The four
new failures ran twice (confirmation). Of 20 unchanged files: all once
after stable, none after beta.266. No runs on second head start. Also
zero for a quiet 32-file handoff from beta.266. Repair 3, break 7, clean
stop and roll back: both previous versions reported failures 4 to 7 and
all 32 files current when settled. No conflicting current state sampled.

### Cost

53132642061: two worktrees, 200 ordinary Vitest files each, coverage on
(223 rows after the edits on base, 218 on head). Alternated worktrees:
10 source edits, 3 new tests, 5 imports added. After seeding, about 48 s
including 5 s quiet. Pairs 1 and 3 base first. Runs and files run equal.
All six arms finished at 202 and 201 current. Read rows count `SQLITE_ROW`
from wrapped `sqlite3_step`, not pages scanned. Writes are the delta in
`committedChanges` (main and code). CPU is the change in fields 14 to 17
of `/proc/PID/stat` for the daemon, divided by ticks per second. No thread
sum. Peak anonymous memory sampled from the same process every 10 ms.

| Pair | Source | Runs | All Git | status | Rows read | Written | CPU s | Peak RssAnon KiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | base | 23 | 165 | 69 | 61,541 | 6,024 | 2.85 | 21,920 |
| 1 | head | 18 | 199 | 41 | 58,265 | 5,807 | 2.62 | 21,564 |
| 2 | base | 23 | 165 | 69 | 61,499 | 6,024 | 2.70 | 21,848 |
| 2 | head | 18 | 197 | 40 | 57,816 | 5,807 | 2.17 | 21,336 |
| 3 | base | 23 | 165 | 69 | 61,673 | 6,024 | 3.39 | 21,912 |
| 3 | head | 18 | 197 | 40 | 57,756 | 5,807 | 2.93 | 21,148 |

Five fewer runs on the five import edits. CPU and sampled peak lower
in all three pairs. Fewer Git status calls, **more** total Git calls.
The settings check (`listing/git.rs:154-184`) adds 59 to 60 `config`
calls. `rev-parse` went from 21 to 34 or 35. Do not remove the settings
check on the strength of the repository config's file data: includes
can change elsewhere. This is not a measurement of Git CPU alone.

## Second reviewer, from 7be6af1ec2

Claude Opus took over here. Everything above is the first reviewer's and was
not run again.

### The short random test, 53134283803

Source `7be6af1ec2` (the job checks its parent commit and that only the hunt and
its workflow differ), overlay `2de6f28bc9`. Seeds 117 to 120, 16 steps each.
Raw logs: 4 `HUNT CLEAN`, 64 steps, 64 peer session cycles, 3,291 result
comparisons (833, 1,061, 709, 688), three catch-ups (seed 119 one, seed 120
two). 118 and 120 had the machine: each log has both `BACK ... settled true`.
No `HUNT FOUND`, no panic. 23 of 76 settlements were left open on purpose.

It proves that the listing, the keys and the shared state still agree with a cold
engine after the merges of 1362, 1333 (first part) and the new order in
`membership`. It proves **nothing** about a look with a deadline: the hunt has no
hooks, no socket and no command, so neither `Request::Look` nor the new branch of
`membership` runs in it.

### The settings of Git in a look with a deadline

Claim to test: the order before had the same hole at another moment. Confirmed.

| Run | Order | Fault moment | Mismatch |
| --- | --- | --- | --- |
| 53134644345 | new (`7be6af1ec2`) | global settings back between `git status` and the later `config` | 4 of 40 |
| 53135006821 | old (`15f02b8d1a`) | global settings A to B after `config`, back after `ls-files` | 4 of 40 |

In 53135006821 the product code is that of `15f02b8d1a` and the wrapper did both
writes (`TRIGGER ... config=true paths=true`; for `setting false` only `config`,
so that one case kept B until later). The four are `global revert` and
`setting revert`, with and without an edit: `reused=true said=false fresh=true`.
The old order needs both changes inside one look, the new one only the change
back. So the new window is a little wider, not new.

Reached in normal use: no. It needs the **global** settings of Git, or a file they
include, to change and come back, the second change inside the few milliseconds
between two calls of one look. The settings of the repository and
`info/exclude` are compared by inode and change time before and after
(`lists`), and a change there was caught in all `exclude` cases. A wrong pass
would also need a test whose declared `inputs` match a name that only one of the
two settings ignores, and a stored pass at the key without it; within about 30 s.
None was seen. Decision: a note, as the coordinator had it.

### Gap 1: looks with a deadline, compared with a cold engine

53135730899, source `7be6af1ec2`, overlay `bcef01f2e4`. The hunt now also asks
`poll_confirm_named` and `poll_confirm_inputs` before, right after and some turns
after each step, in steps left open and after settling. Each file that such a look
calls current is compared with the key of a cold engine and the verdict of the
files. Seeds 117 to 122 (even ones with the machine, from 119 on with catch-up):
6 `HUNT CLEAN`, 96 steps, 4,863 stored results and 9,818 results of looks compared,
all six `BACK ... settled true`. Of 454 named looks 194 were answered (7 of them
while the list was not ready) and 260 refused. This project is too small for a
first part, so 1362 (a) is not covered here. Gap 2 covers it.

### Gap 2: named questions while Git is disturbed and a run waits aside

Same run, `asks.py`, release build, Vitest with 1,603 test files, local and
loopback. 30 edits of one test, red and green in turn, six of them 0.9 s after the
one before. Git's next `status` fails (128), warns, takes 2 s or takes 7 s. In
every third round another source changes first; the edit comes just after the 5 s
test of that source has ended, or 0.8 s before. One thread asks `status <file>` and one
`status --wait=40000 <file>` without a pause, and hooks run beside them. An
answer is wrong if its exit code is not the one of the bytes on disk, with no edit
between its start and its end.

| | Answers | Early (`othersListed: false`) | Wrong | Waits without a verdict | Slowest wait |
| --- | ---: | ---: | ---: | ---: | ---: |
| local | 792 | 65 | 0 | 0 of 369 | 11.6 s |
| loopback | 715 | 36 | 0 | 0 of 349 | 11.6 s |

All 24 rounds settled without another edit (at most 10.5 s, with the 7 s Git). The
run beside the edits told each of its 8 failures and repairs once. No other test
file ran. By the code, a look that Git fails leaves `deferred` set, so the first part
stands `Soon` and the next look keeps the pauses of 1321 (`standing.rs:104`).

### Cost, 53135730899

One pair, `a0e5bf3fc1` against `7be6af1ec2`: 18 runs each, 197 and 199 Git calls,
**59 and 60** `config` calls, CPU 2.28 and 2.26 s, peak RssAnon 21,528 and
21,316 KiB. The calls did not fall, and cannot in this scene: it has no look with a
deadline. A second arm with three hooks in each step had none either (59 and 59).

### 1388 and 1333 (read)

1388 as merged in `d59fddaccc` changes `Live::discover` alone. 1362, 1357 and 1376
start after it. 1333's display repair (`b6c4d9d930`, not merged yet) lets a page
of an unconfirmed list out beside a run; of its two readers one waits for
`ready`, the other only marks files as pending. No fault seen in either.

### The same local scene on four versions

53137112697, source `7be6af1ec2`, the scene of gap 2 without a machine, each version on
a runner of its own. Question: a 5 s test whose run ends just before, or 0.8 s after, the
edit of another test runs a second time from its start. Is that new? No.

| | `7be6af1ec2` | `a0e5bf3fc1` | beta.266 | stable 0.1.812 |
| --- | ---: | ---: | ---: | ---: |
| Answers, plain / waiting | 420 / 378 | 401 / 417 | 387 / 323 | 157 / 98 |
| Early answers | 29 | 0 | 0 | 0 |
| Wrong answers, waits without a verdict | 0, 0 | 0, 0 | 0, 0 | 0, 0 |
| Runs of the 5 s test for 8 edits of its source | 16 | 16 | 16 | 8 |
| `git status` calls | 881 | 890 | 824 | 263 |
| `git config` calls | 182 | 972 | 0 | 224 |
| Failures and repairs of the third test told | 8 of 8 | 8 of 8 | 8 of 8 | 8 of 8 |

The job of `a0e5bf3fc1` is red for one reason only: my check that early answers are
given, and that source has no 1362 (a). The other three are green.

- **Note N1, not new, worth a row after this beta.** beta.266 and the line both run that
  5 s test twice, so all is settled 5.6 to 7.6 s after the edit; stable runs it once and
  needs up to 2.2 s in the rounds where Git is not disturbed. On loopback the line
  runs it once. No result is wrong or lost.
  - *Did the edit reach that test?* No. The edit changes `test/target.test.mjs`, which
    imports only Vitest and `node:fs`. The 5 s test imports `src/lib.mjs`. That source
    had changed once, 4.2 to 5 s before, and the first run already had its new bytes.
  - *How often:* 30 edits of the other test. 8 came while the 5 s test ran or just
    after it: 8 of 8 gave a second run, on beta.266 and on both sources of the line, 0
    of 8 on stable. The other 22 gave none.
  - *Two kinds, 4 each.* Edit about 4.2 s after the start: the run is cut, its test never
    ends, and it starts anew 4.8 to 4.9 s after its first start (beta.266 4.9 to 6.5). Stable
    lets it end and then runs the edited test. Edit within about 20 ms after the test body
    ended, with a Git that needs 2 s: the test ended, its result is not kept, and it runs
    again whole 2.5 s later. I did not look for the cause in the code.
- **The saved `config` calls are real here:** 972 before, 182 now, at the same number of
  `git status` calls. This scene asks with a deadline all the time; the cost scene
  above never does. One sample per version.

## A Git that is slow, fails or hangs (`1db33e0bf9`)

53141822591, 41 Vitest files, each version on a runner of its own, one sample per cell.
For each kind: one edit that fails its test, with plain and waiting questions, then back,
with a new test file. Seconds until the result is saved / until the way back is done.

| Git | base `25d320d5b0` | `d59fddaccc` | `1db33e0bf9` |
| --- | ---: | ---: | ---: |
| well | 0.3 / 0.3 | 0.3 / 0.4 | 0.3 / 0.4 |
| `config` fails | 0.3 / 0.3 | 0.3 / 0.4 | 0.3 / 0.4 |
| `config` takes 1 s | 0.3 / 0.3 | 2.3 / 6.4 | 2.4 / 5.4 |
| `config` takes 2 s | 0.3 / 0.3 | 9.0 / 10.4 | 9.1 / 10.4 |
| `config` takes 4 s | 0.3 / 0.3 | 17.0 / 21.6 | 17.1 / 21.5 |
| `config` hangs | 0.3 / 0.3 | 21.0 / over 25 | **never** / over 25, message below |
| each call takes 1 s | 38.3 / 14.6 | 42.3 / 16.5 | over 45 / 21.1 |
| each call takes 3 s | over 45 / 39.8 | over 45 / over 45 | over 45 / over 45 |
| each call fails | never, message | the same | the same |
| each call hangs | never, message | never, **no reason given** | never, message |

- 0 wrong answers in all 30 cells. Back at the first bytes the old result counted without
  a run wherever the way back ended, so the keys do not depend on `config`.
- The repair of `1db33e0bf9` does what it says. When all of Git hangs, `status` and the hook
  name the cause again, as on the base; `d59fddaccc` said "no reason was kept". All three
  recovered by themselves, the base and `1db33e0bf9` about 25 s after Git was well.
- **Note N2.** A Git that hangs in `config` alone now gives no result ("git config ... timed
  out after 5s"), where the base works. `git status` reads the same settings first, so I
  know no normal cause for this.
- **Note N3.** A Git whose every call takes 1 s costs the line 10 to 45 % more than the
  base, which needs 15 to 38 s there itself. One sample.

My check "ignored file" is red in all three versions, also with a healthy Git: a
new test file that `.gitignore` names is run, because Vitest lists it. Not of this beta.

## Look ahead: the open repairs, merged together

Source `76c80a9c05`, made for this probe: `d59fddaccc` + 1385 (`532c9f917e`) +
1377 and 1384's second turn (`e7d7ad7a3b`) + 1333's display (`b6c4d9d930`) + 1379's follow-up
(`1c1e5a2614`, since taken out of the beta). It is no candidate.

| Run | What | Result |
| --- | --- | --- |
| 53138102362 | hunt, seeds 117 to 128, 24 steps, half with the machine, 10 with catch-up | 12 `HUNT CLEAN`, 288 steps, 16 catch-ups, 12,492 stored results and 32,219 results of looks compared, all 12 `BACK ... settled true` |
| 53138102362 | cost, one pair | clean: 18 runs and 197 Git calls each |
| 53138102362 | the two disturbed-Git scenes | red by an error in my script; no statement |
| 53140007034 | the same scenes, 36 rounds, and a third question that waits by name for the ended run | loopback clean: 1,232 answers, 0 wrong. Local: 1,334 answers, 0 wrong, 0 waits without a verdict; red only because fewer than 5 answers were early (2) |
| 53141376673 | the local scene on the line and on each repair alone | line 78 early answers, 1385 31, 1379 29, **1377 with 1384 3**; 0 wrong in all four |

- 1377 with 1384's second turn: a 5 s test that ended just before an edit no longer
  runs again (0 of 4 rounds; the line 4 of 4). One that an edit cuts 0.4 to 0.8 s before its
  end still does (4 of 4).
- With the same repair, a local question gets its answer hardly ever from the first
  part: 2 of 38 edits against 17 of 39. The time to the first right answer did not
  change in this project (median 0.77 s both). A larger project shows the loss:

53142969145, 5,001 Vitest files, one computer each, 16 edits for each way of asking.
Both jobs are red only from a last line of my script, after all measurements.

| | Result saved, median | First right answer, plain question | Answers from the first part |
| --- | ---: | ---: | ---: |
| `d59fddaccc`, nobody asks | 0.6 s | | |
| with 1377 and 1384, nobody asks | 0.5 s | | |
| `d59fddaccc`, somebody asks for the test by name | 0.6 s | 0.7 to 0.8 s | 27 of 32 |
| with 1377 and 1384, the same | 0.8 s | 0.9 to 1.4 s | **0 of 32** |

It is a fault of 1377, and its author found the cause: a question by name raises its
file also while the first part stands, so the run becomes a requested one and comes
after the whole list. No result was wrong. The coordinator took 1377 and 1384's second turn
out of this beta.

## Second look ahead: the line with the two changes that can still come

Source `72e7653bf1`, made for this probe: `1db33e0bf9` + 1385 (`532c9f917e`) + 1390, SQLite's
allocator (`dd654f964e`). Run 53145050873, every job green, raw logs read.

| Job | Result |
| --- | --- |
| hunt, seeds 129 to 140, 24 steps, catch-up in all, the machine in six | 12 `HUNT CLEAN`, 288 steps, 21 catch-ups, 10,903 stored results and 30,014 results of looks compared, 1,164 looks answered (74 while the list was not ready), all `BACK ... settled true` |
| bundles built anew | the same bytes as the committed ones in all 12 jobs |
| disturbed Git, local | 1,221 answers, 39 early, 0 wrong; each wait ended with a verdict, slowest 13.2 s |
| disturbed Git, loopback | 1,215 answers, 37 early, 0 wrong; each wait ended with a verdict, slowest 16.0 s |
| the same, while somebody writes in a listed folder eight times a second | 488 answers, 9 early, 0 wrong; each wait ended with a verdict, slowest 31.7 s |
| cost, against `a0e5bf3fc1` | 18 runs and 197 Git calls each; CPU 2.08 and 2.02 s, with hooks 2.57 and 2.64 s; peak 21,508 and 19,344 KiB, with hooks 29,152 and 26,072 |

The third scene is new and for 1385. One test passes only while a folder holds an
even number of files, and one lists a folder in which ignored folders come and go.

Read, no fault seen: where 1385 meets 1357 (a failed look leaves the membership and the
settings as they were and asks Git again) and 1362 (a look with a deadline asks for
everything, so its repeat is a whole one). 1390 touches neither of them nor 1376.

## The last head

`f4526d207a` and `8e530fd838` (one comment in `allocator/mod.rs` and one test attribute more) have the
product code of `72e7653bf1` above. What is new against it are tests.
Run 53147042531 on `f4526d207a`, overlay `136e142c07`, every job green, raw logs read.

| Job | Result |
| --- | --- |
| hunt, seeds 117 to 122 and 141 to 146, 24 steps, catch-up from 119 on, the machine in the even ones | 12 `HUNT CLEAN`, 288 steps, 18 catch-ups, 12,840 stored results and 31,233 results of looks compared, all `BACK ... settled true` |
| bundles built anew | the same bytes as the committed ones |
| disturbed Git, local / loopback / with a folder written to all the time | 1,367 / 1,144 / 553 answers, 29 / 34 / 16 early, **0 wrong**, each wait ended with a verdict |
| a third test's 12 failures and repairs | told once each in all three scenes |
| cost against `a0e5bf3fc1` | 18 runs and 197 Git calls each, 59 of them `config`; CPU 2.09 and 2.14 s, with hooks 2.58 and 2.54 s; peak 21,272 and 19,220 KiB, with hooks 29,132 and 25,640 |

The repairs merged after `7be6af1ec2`, by their own records, and where they meet 1362, 1357 and 1376:

- **1388** (`reviews/row-1388.md`, PASS): only the search for a daemon, before any question is asked.
- **1333, display** (`reviews/row-1333-told.md`, PASS): a page of an unconfirmed list marks files
  as pending. It gives no verdict, so it cannot stand in for the early answer of 1362.
- **Three tests of 1376**: tests only.
- **1357, a Git that hangs**: measured above, right.
- **1385**: read and tried above. A look for a commit's report (1376) and one for a question
  by name (1362) ask for everything, so their repeat is a whole one as before.
- **1390**: SQLite's memory. It shares no code or state with the others.

## Somebody writes all the time in an ignored folder that a test lists

Found beside 1385, whose subject this is. 1,602 Vitest files. One test lists `scratch/`; about
eight times a second a folder comes or goes in `scratch/.tmp`, which Git ignores. Two
threads ask `status --wait=40000 <another test>` without a pause, then that test is edited
every 7 s. Runs 53148971368 and 53150994603 have a machine for each version. In
53152748266 stable, the line and the head took turns on each of six machines, in six orders.

53152748266, per machine the median / longest wait in seconds while nobody edits:

| Machine | stable 0.1.812 | line `1db33e0bf9` | with 1385 `f4526d207a` |
| --- | ---: | ---: | ---: |
| 1 | 0.5 / 0.6 | 6.8 / 17.6 | 1.1 / 14.0 |
| 2 | 0.5 / 0.6 | 0.6 / 3.4 | 0.6 / 4.8 |
| 3 | 0.6 / 0.7 | **40 / 40** | **40 / 40** |
| 4 | 0.6 / 0.6 | **40 / 40** | **40 / 40** |
| 5 | 0.5 / 0.5 | 1.0 / 5.1 | 0.8 / 7.9 |
| 6 | 0.6 / 0.7 | 1.1 / 7.2 | 38.9 / 40 |

- **Note N4, not of this beta, but it needs a row before the stable Rust release.** On some
  machines the daemon gives no verdict at all while the writing goes on. On machines 3 and
  4 it stored the first edit's result and then none of two more within 30 s each. The
  reason it tells is `unsynced`, waiting for `listing`. After the writing stops all is well in
  about a second. The base `25d320d5b0` has it too (one of two machines in 53150994603),
  stable on none of six: each of its waits ended within 1.8 s, also over edits.
- **1385 is no cause and no cure.** Without a verdict: the line on 2 of 6 machines, with 1385
  on the same 2, and on one more for about 40 s, after which 199 waits were normal. In
  53150994603 it was the other way round, the line on 1 of 2 and 1385 on neither.
- No answer was wrong on any version: a wait ends open, never with an old pass.
- The cause is not shown. Plausible: each look that succeeds finds the folder changed
  again, so the list begins anew before it is published.

## The exact last head, `8e530fd838`

Run 53154973838, with the test-only overlay `ae0b96395a`, all jobs green:

- Random test, seeds 117 to 122: 6 `HUNT CLEAN`, 144 steps, 6,792 stored
  results and 15,549 results of looks compared, every `BACK` with
  `settled true`. The bundles that the job built equal the committed ones.
- Git disturbed (slow, failing, a hanging look), 2,953 answers: local 1,306,
  loopback 1,155, with writes going on 492. Early answers 166, 40 and 17. None
  wrong, and every wait ended with a verdict (slowest 13.3, 16.3 and 32.3 s).
- A failure was told once in 12 of 12.
- Cost against `a0e5bf3fc1`, the first head of this beta, in 18 runs: 197 Git calls each, CPU 2.01 and 1.99 s
  (with hooks 2.40 and 2.35), memory peak 19,332 against 21,000 KiB (with hooks
  25,408 against 29,508).

The release program has the SHA-256 `690bb2b988a5…`, the same as the one built
from `f4526d207a`, so run 53147042531 counts for this head as well.

### The stamp, `42c5c4bf2f`

Its difference from `8e530fd838` is version strings and rebuilt bundles. One
line in the bundles is no version: a call of `enableOnlyYarn`. It comes from the
unchanged switch in `src/core/runner-host/remote/providers/bootstrap/node.ts:65`,
which leaves it out for 0.1.812 only. The stamp of beta.266 has it too.

## macOS: `pending_writes.rs:135`

The head's Rust run 53147762586 is red in one test on macOS,
`only_a_pass_of_plain_writes_names_its_files`. In its last step the worktree's folder is
renamed away, `note.txt` is written there, and the folder is renamed back. The test
expects `None`, and sometimes gets `Some(["note.txt"])`. Each number is failed of runs:

| Run | beta.266 `5b3da3f6b4` | `be3dde3c03` | `96d0351285` | `1db33e0bf9` | head `8e530fd838` |
| --- | ---: | ---: | ---: | ---: | ---: |
| 53157446208, 16 alone, 24 three at a time | 8 of 40 | no rate | no rate | no rate | 7 of 40 |
| 53158268345, two at a time | 3 of 40 | 4 of 40 | 12 of 40 | 7 of 40 | 7 of 40 |

The first run did not print the line, and its jobs ended at the first failure on the three
commits without a rate. In the second all 33 are line 135. Linux, head: 0 of 40.

**Note N5, a fault of the test, not of this beta.** The answer is used for lint only: a
finished oxlint call is kept when nothing that it reads was written. Tried with a second
file written while the folder is away:

- The same test with two files, 60 runs each (53160618183): beta.266 50 `None` and 10
  times both files, head 47 and 13, Linux 60 `None`. Never one file without the other.
- A daemon in which a running oxlint call reads the second file, early or late in the
  call. 53158268345: 21 runs on each of the five commits on macOS and on Linux.
  53160618183: 17 on beta.266, on the head and on Linux. In all of them the right result
  came, stayed, and was right again after the file had its old text back. No stale pass was
  seen on the way. The detector works: it saw the pass in 12 of 12 controls in which
  only an unrelated file was written.
- After such a move macOS sometimes needs about 27 s to notice, on every commit (beta.266
  4 of 38, head 5 of 38). The one such case with its states printed, on beta.266, told
  `unknown` and a problem for that time, not a pass.

`squeal-lint`, `assembly/in_place.rs` and the lint lane have no difference between beta.266
and the head. The test has to allow the full list of written files on macOS.

## Other red tests on the head and its stamp

CI on the stamp `42c5c4bf2f`: ci.yml 53157254693 green. Rust 53157254678 and Rust
parity 53157254650 have the red tests below. None of them shows a wrong verdict or a lost
failure.

- **Note N6, `boundary/reread.rs:384`, a fault of the test.** A peer publishes during every
  read of a session start, and the test expects the hook to give up. macOS 53162743626,
  40 runs each, with the answer printed: beta.266 gave up in 40, the head in 38. In one
  it answered, after 2 publications and 922 ms: "Recorded at revision 0; workspace not
  confirmed. Known failures: 0; 1 of 1 test file matched recorded inputs". That is true, for
  the peer changed only its own worktree. It was told once: nothing was owed after it and
  the next two batches were silent. One run did not get past its setup. The coordinator's
  16 runs each on Linux: the stamp answered in 4, each time "not confirmed", beta.266 in 0.
  So an early answer may be more frequent now. It is honest.
- **Note N7, `registration/remote.rs:399`, not new, but worth a row.** After an install
  appears, the remote run is refused ("no installed dependencies here; not planned here")
  and no other try comes before the test's limit. Linux 53163029818, failed of 80 runs:
  beta.266 4, head 9. The coordinator's 30 each: 4 and 3. Together 8 of 110 and 12 of 110,
  no difference shown. In use a remote run can come late after an install, or not
  at all. How long it stays away was not measured here. The coordinator reports the cause as
  found: a fixed pause of 30 s after a refused connection, which stable has too (row 1400).
- **Note N8, `daemon/another_ran.rs:234`, a fault of the test.** A session start said
  "Recorded at revision 1; workspace not confirmed" with the right count, where the test
  wants "current". Honest. 0 of 12 on beta.266 and on the head in 53163029818.
- **Limits of time on macOS, each seen once, not repeated here.** `jest_looks.rs:150`: an edit cut a run
  after 887 ms where the test allows 700. `discovery/edit.rs:119`: 7 runs where it allows 6.
  The coordinator knows the second as one that comes and goes.
- ci.yml 53146978896 on `f4526d207a` was red in `host-nice.test.ts:650` on Node 22. It is
  green on the stamp, and the range has no change there that explains it.

## Not tested

- macOS beyond CI and the three tests above. No random test there.
- An answer as in N6 that is not delivered, and whether it is then told once.
- The cause of N4, and how often it happens outside this scene.
- The cause of N1.
- 1377 with 1384b, and 1379b: they are not in this beta.
- An update from an older version and a used store: the release check does that.
- The Rust run of the stamp still had one macOS job going when this was written (plain-cli).
