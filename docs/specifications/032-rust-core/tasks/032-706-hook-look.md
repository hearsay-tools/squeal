# After stable: a hook that does not look at every file

A proposal, not built. Decided on 2027-01-01: not before the stable Rust release, because the same
short way has already let a wrong pass through once (032-1220 part B).

## What it costs today

Before a prompt or a Stop answers, the engine compares the worktree with what it knows: `git status`
and the date and size of every file. Stable's hooks never look at the disk; they trust its watcher.

One GitHub runner, 30,681 files, one run with 12 calls for each cell (53173132266), 706 / stable, ms:

| | prompt | Stop |
| --- | --- | --- |
| results from CI | 248 / 57 | 313 / 77 |
| and 5,000 runs with 274,000 results | 248 / 74 | 308 / 127 |
| and three more worktrees, just started | 380 / 86 | 466 / 134 |

The wait for the engine is 191 to 232 ms of it, 301 to 346 ms beside the three new worktrees. Each
hook costs about 300 ms of processor time: 133 Git, 105 the engine's thread, 57 its helpers. It
grows with the number of files, not with the stored results.

Estimated, not measured: without the look a prompt takes about 60 ms and a Stop about 125 ms.

## Proposal

A hook takes the last whole look as its comparison when all of this holds:

1. The watcher has told everything up to now (`watch.is_quiet()`, `told_all()`), and nothing it
   told is still waiting.
2. Git's side is the same: index, `HEAD`, ignore lists and settings, **with the contents of an
   external `core.excludesFile` and of `config.worktree`** (`listing.known()`).
3. The environment and the other producers of inputs are the same.
4. The last whole look is not older than a limit. Otherwise the hook looks, as today.

Limit, two options:

- **(a) 30 seconds.** Most prompts come later than that after the last look, so most still pay.
- **(b) the pause of the regular looks, up to 5 minutes** (`seldom.rs`). Recommended. A change that
  the watcher never tells is then seen by a prompt or a Stop up to 5 minutes late; today each of
  them sees it at once. That is what (b) gives up.

Today each look for a hook also sets the pause of the regular looks back to 30 seconds. With the
proposal a hook that does not look must leave that pause alone, or the saving comes back as
regular looks.

It gives nothing on macOS: there the watcher cannot say that it has told everything
(`tells_all()` is false), so the hook looks as today.

## Red tests first

Both cases are proven on 032-1220's step 2 (`reviews/row-1220-run-looks.md` in `e7ada275f9`): a
comparison answered "confirmed" from the old list of files and a test stood as a current pass that
fails. A fix must refuse the comparison, or look, in both. No event of the worktree tells of either.

1. `data/x.extra` is ignored through an external `core.excludesFile`. Empty that file, then ask as
   a hook does.
2. The same file, with `extensions.worktreeConfig` on. Run
   `git config --worktree core.excludesFile /dev/null`, then ask.

The control is the same with `.git/info/exclude`, which is refused today. Each case is needed twice:
on a calm worktree, and while a run has just ended and its results are being taken in. In the second
the review found the wrong pass. The short way must never be open there.

Also needed: a lost event (overflow) just before the hook, a change told between the check and the
answer, and an index written by another process.

## Before it is built

- Paired numbers for prompt and Stop on a small project too. With few files the look is cheap, and
  the short way may not be worth its risk there.
- How old the last look usually is when a hook comes, from a used store. It decides between (a)
  and (b).
- A review by a model of another family, with the two cases as required runs.
