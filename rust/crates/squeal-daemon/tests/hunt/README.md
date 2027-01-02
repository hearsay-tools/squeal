# The random hunt

One test for every review that asks "can this change make a wrong result?". It works on two
worktrees of one repository, with real engines, real Vitest runs and one store. It takes random
steps, and compares after each of them. Please add to it. Do not write another hunt.

## What it compares

Directly after each step, as soon as the first whole look at the disk is saved, and again when all is
settled. After a step that takes all keys away it compares at each turn up to the next listing:

1. Every result that the store calls current has the key that a **cold engine** makes: a new engine
   with an empty store, on a copy of the same disk (`OLD KEY`).
2. It also has the verdict that the files give. `world.rs` works that out without Squeal, and plain
   Vitest confirms it at the start and at the end (`WRONG RESULT`, `NO ANSWER`).
3. The news that a session reads through the cache of this process is the news that the store has
   (`OLD NEWS`).

## Run it

It runs on GitHub, not on the shared machine. From a branch that has the change:

    gh workflow run random-hunt.yml --ref <branch> -f seeds=8 -f steps=40

- `seeds`: so many jobs side by side, seeds 1 to n. The same seed takes the same choices. The engine
  works in real time, so a failure can need more than one run of its seed.
- `steps`: how many steps for each seed. The first ones take each kind of step once.
- `only`: kinds of steps, with commas, to stay near one change: `folder,shadow,restart`.
- `shadow`: `true` also takes the step `shadow`, see the end of this page.
- `machine`: `true` runs the tests on "another machine", as in the load check: a stand-in for `ssh` with a
  home folder of its own. Use it for a change to what an edit does when a machine runs the tests. A
  machine gets git's list of files, so here the files under `.build/` are not ignored.
- `groups`: `true` puts the tests `p*` into two named checks of ten files. A check runs four files at a time,
  and its batches share a runner process (032-1407). It adds the step `batches`, and the counts say how many
  processes ran such tests and how many of them ran more than one batch. Use it for a change to what runs
  the files of a named check.
- `first`: `true` makes a list of more than five files a long one, so an edit lists, keys and runs its nearest tests
  first (032-560). It adds nine tests of one source and the step `burst`: edits of the source and of these
  tests one after the other, before the rest is listed (032-1356). The counts say how many first parts there
  were, and how many tests came back into one after a part without them. Without it no list here is long
  enough, and the hunt tests nothing of this.
- `lists`: `true` has the engines share import lists and remember those that they made (032-1082, 032-1413), and
  rest before they are asked to end. **Without it no hunt says anything of such a list.** Use it, with `shadow`,
  for a change to what a worktree takes over, or to what a new daemon believes. It compares nothing while an engine
  still confirms the lists that it took over. It adds the step `rest`: both engines come to rest, and go on later.
  With 64b0ac0021, where a list of a runner that had not heard of `vx.mjs` was believed after a restart, 3 of 12
  seeds found it (`only=edit,shadow,restart`, 40 steps), so take 12 or more. No step changes an ignored tsconfig,
  and an engine that leaves lists unconfirmed for good cannot be tested with it. `far.test.mjs` imports a folder
  whose manifest leads out of it, until `src/far.mjs` comes beside the folder (032-1413).
- `parallel`: how many seeds run at the same time.
- `beside`: `true` has a program write in ignored folders before, during and after an `edit`, `build`,
  `new-source`, `new-file` or `deleted-file`: the file that one test reads there, always with the same bytes,
  and folders that come and go where no test lists. Then the hunt compares what the watch's news alone led
  to, before it asks for a look at everything (032-1401). The count `git status beside a writer` says how
  often git was asked for its files there.
- `disturb`: `true` has a program write each millisecond, for about half a second, in the folder that one
  test lists, after each step that changes files. The names and the verdicts stay the same (032-1385, 032-1394).
- `faults`: `true` also builds seven known faults, and each has to be found. Do this once when you
  changed the hunt itself.

A failure prints `HUNT FOUND`, the seed and the last eight steps. A clean run prints `HUNT CLEAN` with
counts. Read them: `narrow edit: 9` says that nine edits took keys from some files only. If your
change has a path of its own and its count is 0, the hunt did not test it.

## The steps

`edit`, `build` (an ignored output, often with the same bytes), `folder` (a name in an ignored folder
that a test lists), `walk` (a test lists folders one by one, or, the next time, all of them with one
recursive listing), `walk-tree` (what is in these folders changes, or goes and comes again), `shadow` (a
name that an import takes before its present one), `commit`, `checkout`, `new-file`, `new-source` (a
file that is no test, also one that an import takes before its present one), `deleted-file`, `config`,
`lockfile`, `batches` (only with `groups`: all files of a check change, and some of them, or the config, again
 when its first runs have begun), `burst` (only with `first`), `withdrawal` (a first read here takes a key from the other worktree), `import` (results of
 another clone), `restart` (asked, or killed; three times of five a
 file that an import takes before its present one comes or goes before the next engine starts) and `foreign-writer` (another process changes the store).

One in four times the hunt goes on before a step has settled, so steps also meet running tests.

## Add a step

Write it in `extra.rs`. The example there is complete. It gets the hunt, the number of the worktree
and the random choices, changes the disk or the store, and returns what it did in words. All
comparisons follow by themselves. If the step needs a new kind of test file, add the file in
`world::create` and its verdict in `world::truth`. A step that found a fault moves to `steps.rs`.

## Add a deliberate fault

A hunt that finds nothing proves nothing until it has found a fault like the one you fear. Make the
fault in the product code, save it with `git diff > faults/<name>.patch`, undo it, and add the name to
the list in `.github/workflows/random-hunt.yml`. There are seven:

| Patch | The fault | Found as |
| --- | --- | --- |
| `readers` | an edit takes no key from the tests that import the file | `OLD KEY` |
| `epoch` | a write of this process does not end what it keeps of the store | `OLD NEWS` |
| `shadow` | a new name in a listed folder takes the key of the lister only (`3481f46177`) | `OLD KEY` |
| `name` | taking all keys away leaves out the one test that row 032-1208 can excuse, with `shadow` off | `OLD KEY` |
| `withdrawn` | a reader does not see that the store calls nothing of a worktree proven (032-1256) | `OLD KEY` |
| `machine` | as `readers`, but only where a machine runs the tests; it hunts with `machine` on | `OLD KEY` |
| `named` | a list that was made here is believed after a restart without a look near the paths that its sources name (032-1413); it hunts with `lists` on | `OLD KEY` or `WRONG RESULT` |

If a patch no longer applies, make it again from the code of today.

## The step that is off: row 032-1208

A new name in an ignored folder that an import takes before its present one (`vx.mjs` beside
`vx.js`) gives a wrong pass, in stable too: the key is taken away at once, and comes back with the next
listing until a daemon has started again and made its first inventory. The repair waits until after stable, so the hunt leaves out the
step `shadow`. With `-f shadow=true`, or `only=shadow`, it takes the step, counts that fault
(`ROW 032-1208 seen`) and goes on. It excuses one test only, only in a worktree where the step came
since the first inventory of its daemon, and only when the key is exactly what a second cold engine makes from the
same disk with the folder as it was before the step. (A run under such a key saves a result that
stays wrong; the hunt remembers those keys.) All else is found as always, also a key that stays
directly after the step. Turn it on for a change to what a new name in a listed folder does. The
repair of the row takes out `known.rs`.

## What it does not cover

Vitest only: no node:test, pytest or Jest. No lint. With `machine`, no lost or sleeping machine, no change on it that the
worktree does not make, and `import` brings results that ran here. No real daemon process, so no
hooks and no sockets. One writer for both worktrees.
