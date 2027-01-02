# Review: a folder that somebody writes in all the time is hidden (032-1394, whole)

**FAIL** `2d98d3e1649e208b9abcf7242dcc7fc30ceada45` against `e2a53471e6a06ae42219392f7bbe75aa628aae37`. 2 January 2027. Reviewer: Claude Opus 5.6, the same model as the author, as the usual reviewer was not available. I wrote my own scenes first and did not read the author's pages for this verdict.

**No wrong pass was found, in any scene, on any head.** The change fails because tests have no result for a long time after the writing has ended, where the version before it answers within a second or a few.

Three heads were looked at: `f4c7d60fff`, `054478afc9` (a test helper only on Linux, nothing else) and `2d98d3e164` (the repair of blocker 1). "Base" is the version before the change. All scenes are real commands against a real daemon, with Vitest.

## Blockers

### 1. Many tests list one folder: no result for up to ten minutes (repaired in `2d98d3e164`)

A program already writes when the first runs begin, and 7 or more tests list the folder.

- Base, with 7, 9 and 12 tests: `status --wait` answers in 0.3 to 1.1 s after the end.
- `f4c7d60fff`: exit 3, a retry does not help, nothing after 45 s. With 12 tests it took 604 s. Each refused test doubled the pause of the one folder (`listing/restless/rests.rs`, `rounds`).
- `2d98d3e164`, with 7 and 12 tests: all there 3.3 s after the end.

### 2. Each build makes the next answer later (open)

Every 12 s one edit begins a build that writes ignored names for 4 s, one test lists that folder, then the agent asks. Eight builds, limit 9 s.

| Command | Base | `2d98d3e164` |
| --- | --- | --- |
| `status <test> --wait` | 8 of 8, 0.3 to 2.1 s | 2.1, 3.1, 4.3, 9.0 s, then 4 times exit 3 |
| `run --all --wait` | 8 of 8 | 1.5, 2.4, 4.3, 8.5 s, then 4 times exit 3 |
| `run tests <test> --wait` | 8 of 8 | 2 of 8 exit 3 |

A folder hidden again within 30 s of its release gets twice the pause. A request cuts the pause only on the way through `WorktreeEngine::reconcile`; a named look goes through `assembly/confirm.rs` and does not. With `self.listing.asks()` there as well, `status` is 8 of 8 (2.0 to 3.1 s), and both `run` commands are 7 of 8: the second build still ends with exit 3 after 1.3 s.

### 3. A wait that began while the folder was hidden is forgotten (open)

`squeal-cli/src/status_wait/ask.rs`, `decide`: `Own::of(..)` writes down once, at the first look, which named files are queued. Only those are moved up later. A file that waits for a hidden folder is left out by `named()`. When the folder is listed again, the file goes into the background queue, which waits for 120 s without an edit. The command ends with exit 3 at its limit. The same command once more answers in 0.2 to 1.2 s (4 of 4, two of them with the line of blocker 2).

- A folder renamed away and back, or a copy put in its place, with a writer before or beside it: base 24 of 24 in each of three runs. `2d98d3e164`: refused within the first rounds, in both runs.
- `.gitignore` edited while hidden: base no refusal. `2d98d3e164`: 3 refusals, in the run below 2.
- Tried fix: also give `Own::of` the named files with `Phase::Folder`. Together with the line of blocker 2: 24 of 24, and no refusal.

## One run of all scenes, base beside `2d98d3e164`

Answers and refusals (exit 3 where a result was due; limit 15 s, `cyc` 9 s). Nothing in it was wrong.

| Scene | Base | `2d98d3e164` |
| --- | --- | --- |
| 7, 12 and 12 tests list one folder, all current after the end | 25.8, 26.4, 32.0 s by themselves, a request at once | 3.7, 4.7, 3.3 s |
| build, then `status --wait` | 8 answers, 0.2 to 0.5 s | 4 answers up to 9.0 s, 4 refusals |
| build, then `run --all` | 8 answers, 0.3 to 0.4 s | 4 answers up to 8.6 s, 4 refusals |
| build, then `run tests` | 8 answers, 0.3 s | 6 answers up to 8.6 s, 2 refusals |
| asked during the build | 4 answers, 2 refusals | 4 answers, 2 refusals |
| folder renamed or replaced | 24 answers | 12 answers, 5 refusals, then my limit of 118 s |
| `.gitignore` edited while hidden | 20 answers | 16 answers, 2 refusals |
| a name at, before and after the release | 15 answers, 1 refusal | 12 answers, 4 refusals |
| a name below the hidden folder | 14 answers | 13 answers, 1 refusal |
| first test that lists while hidden | 14 answers | 12 answers, 2 refusals |
| files that git has | 15 answers | 14 answers, 1 refusal |
| linked folder | 8 answers, 4 refusals | the same |
| a test that writes where it lists | 1 answer, 8 refusals | 3 answers, 6 refusals |
| stop, kill, next daemon | 7 answers, 6 refusals | 6 answers, 6 refusals |
| a writer that pauses 1 to 3 s | 17 answers | 17 answers |

What is left over is "none": a question with a short limit while somebody writes, where no answer is due. In the scene with the killed daemon no daemon runs, so both refuse.

## The invariants

1. **Never a pass from older content while hidden, at hiding, at release: holds in all that I ran.** Names in the folder, below it, above it, a file read in it, a linked folder, a folder renamed away or replaced by a copy. My random driver (real edits and a check of each answer against the disk, 4 seeds) had no wrong answer in base or change; an older pass stayed readable for at most about 1.2 s in both.
2. **With 032-1401: holds in all that I ran** (name below at 0 to 2.1 s after the end, first test that lists while hidden, `.gitignore`, rename, link). The author's own test of this, `what_comes_below_a_folder_as_it_is_listed_again_is_seen`, **failed in the author's Rust parity run** 53222825608 on `f4c7d60fff` (Node floor; green on the newer Node). I read its output: no wrong pass. A name came 0 ms after the folder could be listed again, the test's runs were refused three times, and it rested without a result for more than 10 s. My own scene had the same on `f4c7d60fff`: 2 of 16 questions about the folder below were refused with the same text, base 0 of 16. Whether the repair ends this was not shown: check it on the next head.
3. **A file that git has, `.git`, `.gitignore`:** seen. A source that the writer also writes: right after the end once exit 3 ("inputs changed during 3 runs") where the base answered. A test that writes where it lists: same as the base.
4. **The hiding ends without an edit:** yes, also after a restart, and with a writer that pauses for 1 to 3 s (17 of 17, as the base). How late it ends is blocker 2.
5. **No cost without a writer: not measured.** Only this, test starts in 72 s, two runs: a program that writes once after each run, as something left behind would, 10 and 10 in base and change. Three writes after each run: base 54 and 596, change 54 and 150. So this differs much from run to run, and the change was never above the base. A writer that pauses for 1 to 5 s: 39 and 39. The daemon's processor time was up to twice the base's in one of the two runs (1.24 against 0.65 s, 0.9 against 0.47 s in 72 s) and equal in the other. That is with a writer; it needs a proper measurement.
6. **The commands say something true:** exit codes are right, never 0 without a proof. But the text advises `squeal retry`, which cannot help while the folder is hidden, and in one scene it no longer named the folder, as the base does. Stop hook: not tested.

## Random test on GitHub (`beside` and `disturb` on, 40 steps, my seeds)

| | Result |
| --- | --- |
| `f4c7d60fff`, run 53224130855 | 12 of 12 seeds clean |
| base, run 53224133366 | 9 of 12 clean, 3 "no answer at the end" |
| `2d98d3e164`, run 53229187556 | 12 of 12 seeds clean |
| planted fault (a hidden folder keeps its last names), run 53224136098 | found by 1 of 6 seeds |

**Would it see a wrong pass of this kind? As it is in the repository: no.** What it writes beside the tests never changes a verdict, so both of its standard seeds passed the planted fault. My harder form, where the names decide the verdict, found it in 1 of 4 seeds. So "12 of 12 clean" is weak evidence for invariants 1 and 2.

## Not tested

- Cost without a writer, at rest and over ten edits; rest of the daemon; many hidden folders at once.
- The Stop hook.
- The author's new tests on this head, and whether they are red with the base's sources.
- macOS, Node 22, pytest, Jest, containers.
- The author's full runs: Rust 53222828156 on `f4c7d60fff` was cancelled, with two macOS tests red before that (`a_listing_joined_after_a_failed_step_is_still_compared_with_disk`, `two_projects_are_told_apart_after_a_peer_wrote_their_lists`; I did not look into either). Rust parity 53222825608 is red, see invariant 2. None has run on `2d98d3e164`.

The design is being built anew. The next head gets the same scenes, and first of all the open points above.

**FAIL**
