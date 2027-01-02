# Proposal: three full checks for one edit (follows from 032-1356)

Nothing here is built. Numbers with a run are measured, the others are marked as estimates.

A **full check** is a look at every file and folder of the worktree and one `git status`. It costs about 0.45 s of the
daemon's time and 0.2 s of Git's in this repository. Of the daemon's own time 56 % goes there (profile, run
53253016609, one machine, 12 edits).

## How many there are

Edits every 10 s, 30 edits, four machines (run 53277148815):

| | stable | line | with 1356 |
| --- | --- | --- | --- |
| full checks | 30 | 62 to 64, 90 on one machine | 83 to 92 |
| processor time of the daemon, stable = 1 | 1 | 0.83 to 1.25 | 1.15 to 1.40 |
| near answers in time, of 360 | 259 | 10 | 353 |

What each check is for:

1. at the edit: what changed, and the list of the edit's first tests;
2. after the first run: is its result for the files as they are, and the list of the next tests;
3. after the next run: the same again, and the list of the next tests or of the whole project.

So 2 and 3 already do two jobs at once. Stable compares after a run too, but only the files that the run read.

**What would bring us to stable's time.** 1356 uses 11 to 18 s more than stable in the 310 s of the scene. That is 24 to
41 checks at 0.45 s, so about one check for each edit, or checks that cost a third to a half less (estimate).

## Ways

| | saves | what gets worse | what could go wrong |
| --- | --- | --- | --- |
| A. One check for two runs that end close together | almost nothing here: an edit's runs go one after the other, and the rest ends 3 to 4 s apart | first answers up to 4 s later | nothing new |
| B. Near tests in the own test's run | nothing: 86 to 93 checks | 332 near answers of 360 in time, where the same build without it had 359 | built, measured and rejected (`7476a7a291`) |
| C. The next edit's check judges the near tests | up to one for each edit | the near answers: the next edit changes what they read. 0 to 5 of 90 where a build lost them like that | built for another reason and rejected (`b12ffbcc43`) |
| D. Checks 2 and 3 without `git status` while the file watch has reported nothing | up to 0.4 s of Git for each edit (estimate) | nothing | the watch can lose a name. A new file is then seen one whole check later |
| E. Checks 2 and 3 look only at what the run read, as stable does | most of 0.9 s for each edit (estimate) | nothing | a change elsewhere is found one check later. 032-1401 refused it: this check is the guard against a wrong pass |
| F. The same check, cheaper | see below | nothing | nothing new, as long as the same is asked |
| G. Near tests start only when no edit comes for a moment | the third check and the near run of an edit that is overtaken | near answers come later by that moment | with an edit every 10 s the moment has to be short, or they never come in time |

**To F.** About a third of a check is asking each file for its state, about a fifth is opening folders. Rows
032-1397 (looks for an edit) and 032-1413 (walks) are on this.

**To G.** With 1356 the own test is back after about 6 s (5.2 to 6.2), and the next edit comes at 10 s. So about 4 s are
left for the near tests, and a wait of more than 1 or 2 s would lose them (estimate). It saves something only where edits come faster than that. How often a near run is begun and then overtaken in
real work is not known.

## What I propose

1. **Nothing for the beta of today.** No way is both safe and large.
2. **F first**, in the rows that have it. It alone costs nobody an answer, and it helps the line and the edits after a
   pause as well. Aim: a check at two thirds of its cost.
3. **Then measure G**, without building: in the daemon's log of a working day, count the near runs that an edit
   overtook, and how long after their start. Build it only if those are a good part of all near runs.
4. **D only with a scene for lost names**, in which the watch drops one on purpose. Without it, no.
5. **Not A, B, C and E.**

## Beside it: the edit's own test does not run first

In a probe with 36 edits (three near tests shorter than the edited file's own test) the three short ones ran before the
own test in all 36, and it was back about 2 s later. The order puts the shortest first, and stable does the
same. To put the own test first costs no check. The three short ones then come later by the own test's time. I would
take this as a row of its own, because the own test is the answer that somebody waits for.
