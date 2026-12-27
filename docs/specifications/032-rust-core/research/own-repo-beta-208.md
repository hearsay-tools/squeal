# Beta.208 against stable 0.1.812 in Squeal's own repository

Measured on 2026-12-26. The question: can this repository switch to the beta?

**Answer so far: not with beta.208.** Its first full run takes about 1.28 times
the time and processor work of stable, and one test file never gets a saved
result, so the beta runs it again by itself. No wrong result was seen. Edits were
not measured on the beta, and the build with the two repairs (rows 1013 and
957 b) was not measured at all: the rented machines were given up early to save
money.

## Full first run

Four machines, A to D. Beta: C and D, each first on its machine. Stable: A and B
first on their machine, C and D after the beta.

| | stable (A / B / C / D) | beta.208 (C / D) | factor of the means |
|---|---|---|---|
| seconds from `squeal start` to the end of the last run | 2,561 / 2,505 / 2,643 / 2,798 | 3,306 / 3,427 | 1.28 |
| processor seconds, whole machine | 12,959 / 12,382 / 13,401 / 14,900 | 16,722 / 17,493 | 1.28 |
| highest memory, whole machine, MB | 9,304 / 10,711 / 9,236 / 9,334 | 9,789 / 10,059 | 1.03 |
| runs | 16 / 16 / 16 / 16 | 18 / 18 | |
| test files started, of 2,933 | 3,098 / 3,095 / 3,099 / 3,098 | 3,418 / 3,420 | 1.10 |
| files started more than once | 164 / 161 / 165 / 164 | 477 / 479 | 2.9 |
| files without a result at the end | 1 / 1 / 1 / 1 | 1 / 1 | |

- On the same machine the beta took 1.25 (C) and 1.22 (D) times as long as
  stable. Between machines, each side first on its own, it was 1.33 times. The
  second place seems slower: stable needed 2,643 and 2,798 s there. So 1.28 is
  a middle value of a range from 1.22 to 1.33, from two beta passes.
- The stable pass on D was cut off 182 s after its last run. All its 16 runs had
  ended, so its row counts, but it has no rest or later steps.
- Earlier numbers, other machines: stable 2,064 and 1,703 s, beta.127 2,292 and
  2,536 s. The absolute values cannot be compared with these.

### Files without a result

- **Beta: `test/harness/codex/adapter/in-process.test.ts`**, on both machines, 7
  runs in the full pass and one more during the rest. Reason given: "7 runs in a
  row read paths no earlier run had read (tmp/squeal-vitest-...)". The test
  imports a module from its own folder below the temp folder. The names recorded
  are that path below the repository's root, probably because Vite tries an
  absolute path there first. They hold a random part, so each run has new ones.
  Stable saves this file. Row 957 b is the repair.
- **Stable: `test/checkout/left-under.test.ts`**, on all four machines, 3 runs. A
  command argument with a random folder name counts as a path. The beta saves it.
- `test/harness/codex/adapter/selection.test.ts` had no saved result before. On
  beta.208 it has one, after 3 runs.

### Why the beta runs 460 files twice

460 files repeat on both beta machines. Another 17 and 19 repeat on one only; not
sorted singly.

| reason | files | stable repeats them too |
|---|---|---|
| looked for a name in a shared `.tmp` folder that is not there | 443 | 94 |
| other first reads | 14 | 13 |
| a second look at a failure (`test/bench/used-store.test.ts`, time limit) | 1 | 1 |
| the two adapter files above | 2 | 0 |

The engine stores no reason for a single refusal. The table comes from the stored
inputs of each file and the rule in the code. Of the 444 files that read names in
such a `.tmp`, 443 repeat.

**The cause.** Tests of this repository make their own projects in
`test/fixtures/<area>/.tmp` and remove them. Vite looks upwards from there for its
configuration files and finds none in `.tmp`. The beta accepts a missing name that
is new for this test file only if the folder did not change during the run. Other
tests change `.tmp` all the time, so the first result is refused and the file runs
again. Stable refuses a missing name only if no test file had read it before, or
if it saw it change.

**The cost.** The repeats are three runs at the end, 945 and 896 s together.
Stable's last run, with 98 repeats or fewer, took 240 and 280 s on A and B. That
is most of the difference between the sides.

**The smallest case**, run with both published versions: `.tmp` is ignored by git,
`fix/.tmp` exists, and one test has already looked for `fix/.tmp/cfg.json`. Add two
tests at once. Each makes a folder in `fix/.tmp`, checks that `fix/.tmp/cfg.json`
does not exist and removes its folder. Stable runs each once, the beta runs both
twice. With one such test alone the beta runs it once. Row 1013 is the repair.

## Rest after the full run, 10 minutes without an edit

| | stable (A / B) | beta.208 (C / D) |
|---|---|---|
| runs | 0 / 0 | 1 / 1, `in-process.test.ts` |
| processor seconds, whole machine, with the measuring script | 27 / 30 | 72 / 70 |

Stable rests. The beta does not: it runs that one file again after a waiting time.

## Results compared

Compared by test name after the full pass, C and D:

- No test passes on one side and fails on the other.
- 10 tests have a result only on the beta (`left-under`), 4 only on stable
  (`in-process`). Six names differ only because they hold the folder of the clone.
- At the end of the pass one failure was left, on stable (A): `used-store.test.ts`,
  a 5 s time limit under full load. The other passes ended with no failure.
- The plain Vitest run was cancelled. So this compares the two versions with each
  other, not with the truth: a fault that both share would not show.

## Edits

**Not measured on beta.208.** My script started the hook command without a shell.
The beta's command begins with `if`, so the script stopped at the first hook. This
is a fault of the script, not of the beta.

Stable alone (A / B), real hook commands, seconds from the edit:

| edit | result saved | message to the agent |
|---|---|---|
| test file, break | 2.9 / 3.0 | 2.8 / 3.0 |
| test file, fix | 4.7 / 5.4 | 4.7 / 5.4 |
| node:test runtime, break | 7.1 / 7.1 | 7.1 / 7.1 |
| node:test runtime, fix | 4.7 / 3.0 | 4.7 / 3.0 |
| break one second after a start | 52.1 / 29.7 | 53.0 / 29.7 |
| its fix, one second after a start | 25.8 / 50.8 | 25.8 / 50.8 |
| widely used file, break | 33.2 / 41.5 | 33.2 / 41.5 |
| widely used file, fix | 26.9 / 27.3 | 28.2 / 28.6 |

Tests of earlier edits were still waiting when most of these edits came. The leaf
file and the pytest runtime are left out: the break did not make the chosen test
fail within 600 s, so those pairs say nothing.

## What differs from ordinary use

- The clones had `baseline.onStart` set to `lookup-then-run-missing`. With the
  repository's own `lookup-only`, neither version runs a test in a fresh clone
  without an edit.
- A fresh clone with an empty store, one worktree, no agent session during the
  full pass, nothing else on the machine.
- OpenCode, Codex and Pi were not on the `PATH`.
- Side by side: published packages through their `install.sh`, commit
  `eff97e5be1` of `main`, Node 26.13.0, 8 virtual processors and 16 GB. All four
  machines had the same processor class (AMD family 26 model 68, BogoMIPS 8583.8).

## Not measured

- The build with rows 1013 and 957 b (`20ebf4a225`): time, repeats, rest.
- Edits with beta.208, and a break one second after its start.
- One plain Vitest run as the reference for wrong results.
- `lookup-only` in daily work, several worktrees, a used store, Node 22.

Before a switch, the first three are needed.
