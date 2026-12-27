# A session start that runs out of time leaves the worktree unregistered (spec 032 research)

2026-12-27. Read at `c08baf0cbe` (beta.238 without its version stamp) and compared with
`e836c846a5` (beta.237). All rounds ran on GitHub's `ubuntu-24.04` runners with 4 processors.

## Answer

An old gap of the product, not a fault of beta.238. The tests of
`squeal-cli/tests/startup/first_edit.rs` assumed that it cannot happen. It was seen once in CI
(run 52143065515): three tests red in the first group of four, with "the intent never started the
root" and "ran false, told []".

## Cause

1. A session-start hook has 1.8 s from its entry (`hook::budget`).
2. While the clone's daemon is still Starting, the hook waits, and hands its start over only in the
   last 150 ms (`HANDOFF`, `hook/provider.rs`).
3. When the machine stalls, the 1.8 s end before that. The hook leaves without a word.
4. The daemon never receives the start. At Ready it has no entry, so no engine starts.

Seen in the timelines of the red rounds: no `admit` in the daemon, then "ready, entries 0". The CI
log has no such lines. That it has the same cause is inferred from the same tests, the same messages
and the same group. What the hook waits for during the stall was not measured.

## How often

Rounds with the two messages above. One round is the whole `startup` binary, 4 tests at once, both
versions in turn on one machine (run 52149978808).

| Load | beta.237 | beta.238 |
|---|---|---|
| none | 0/16 | 0/16 |
| 4 busy processors | 0/16 | 0/16 |
| a program that writes to the disk | 1/16 | 1/16 |
| cold disk cache | 3/16 | 1/16 |
| cold disk cache and the writer | 12/16 | 11/16 |
| **total** | **16/80** | **13/80** |

The hand-over did not arrive in 80 of 800 session starts of beta.237 and in 65 of 800 of beta.238.
The load is artificial, so these are not rates for users. The rounds are too few to exclude a small
difference between the versions. The code of the hook's start and of the handed-over start is the
same in both.

## What a user sees

- At the session start: nothing.
- The next tool call registers the worktree and says "registered at revision 0 ... no results yet",
  then "0 of 1 test file is current".
- An edit made before that call counts as the starting state. Its test does not run and its failure
  is not told. No pass is claimed.
- The next edit puts it right: it ran and its failure was told in 32 of 32 red cases.
- Not tested: whether a prompt alone puts it right.

## The tests

A set-up whose session start used up its 1.8 s is made again in a fresh clone, at most three times,
and says so in the output. Run 52151879268, same product, old and new test in turn:

| Load | before | after |
|---|---|---|
| cold disk cache | 0/24 | 0/24 |
| a program that writes to the disk | 0/24 | 0/24 |
| both | 26/32 | 2/32 |
| **total red rounds** | **26/80** | **2/80** |

In both red rounds after the change, each red test had used up its time in all three clones. Two
faults made on purpose stay red: a hook that drops the hand-over with time left (at once, no second
set-up), and a hook that always uses up its time (after three).

## Proposal B, for after the stable release

Hand the start over as soon as the daemon greets as Starting, then go on waiting for Ready as now.
Half of the lost starts reached the lookup of the daemon within 0.16 s, so most should have had the
time. That is not proven.

**The refusal must be repaired in the same row.** With an early hand-over, the hook and its own
handed-over start can reach the daemon at the same moment. That is the case that worker @6524.37
found (row 032-1069): when a session start runs out of time, the daemon goes on and registers the
worktree, and a session that arrives then is refused with "registration or validation settings
conflict" and gives up silently. The second one should wait for the first within its own deadline.
Different settings must stay a conflict.

The refusal is not the cause here: outside the test that sends two different starts on purpose, it
did not occur in 1600 session starts.

Two more points for that row:

- The daemon tries a handed-over start once, for at most 2 s, and ignores the outcome, although the
  start stays valid for 30 s. The longest of the successful tries took 1.1 s. None failed.
- First red test: hold the daemon Starting, end the hook before its last 150 ms, release the daemon.
  The worktree must be registered, and the first edit must run and be told once.
