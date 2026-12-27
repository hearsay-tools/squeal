PASS f57218746b12b084b923450d724822e22f07e92b

# Review of row 714, the index commit: a start asks the small index which files are counted

No blocker was found. Range: `4d0eb9942d..f57218746b`, 1 commit.

**The commit adds no index.** It changes one query of the registration (`surfaces/code/files.rs`), which now names the index `counts_keys` of `code.sqlite`. That index is in every store that stable 0.1.542 or a later version has opened. The schema and the writes do not change. So the brief's "while the index is being made" can only happen with an older store. I made such stores by dropping the indexes.

The risk of such a query is a store without the index, because SQLite then refuses it. By reading, this cannot happen here. The first writer of a daemon makes missing indexes in one transaction (`writer/database.rs`, `complete_lazy`), and each reader compares the whole schema before it asks anything. The runs below agree.

Builds: my own release packages. `f57218746b`, `bin/squeal` sha256 `71d58cb72825...`. Base `4d0eb9942d`, sha256 `8fe3c14cb1bf...`. beta.125 from its tag, sha256 `eb8fd94b074b...`. The hash of `/proc/<daemon pid>/exe` was read in each bed. The stable is the real 0.1.812, installed as a plugin in a HOME of its own. Two sandboxes with 8 CPUs, Linux.

## Run 1: one store through several programs

After each step both worktrees got a new session, a broken source and its repair.

| chain | Node 24 | Node 22 |
| --- | --- | --- |
| 0.1.812, this commit, `--rollback`, this commit | right | right |
| beta.125, this commit, beta.125, this commit | right | right |

- "Right" is: the start message came at once, **the failure was told once and its fix once**, the store passed `integrity_check`, and at the end all results of the first worktree were equal to those of the plain runner. The only late start message was the first one of the stable, in a new repository.
- Results between beta.125 and this commit were kept: no test ran again. The stable kept its results after the rollback as well. The first step from the stable to the beta ran all tests again, and a second upgrade ran some of them. The base does the same (note 1).

**`kill -9` while the indexes are made**, on a store with 105,555 counts (585 MB): 26 kills, 0.04 to 0.77 s after the start. After 8 of them the store had none of the indexes, after 18 all of them, never a part. The next start made them, lost no count, and the first message came at once.

**Two worktrees started at once** on the store without indexes: 26 times, one daemon each time, both sessions were told at once.

## Run 2: the same answers with and without the change

Random histories in three worktrees: failures, fixes, commits, switches, a worktree removed and made again, sources that cannot be parsed or are too big, kills of the daemon. The store was then copied and base, candidate and base again answered from equal copies. Compared: the first start message, a second one after all was quiet, the stop hook, `squeal status`, `squeal code` and all states in the store.

| | |
| --- | --- |
| store copies | 62 (48 with Node 24, 14 with Node 22) |
| answers compared | 1,116 |
| **differ between this commit and the base** | **0** |
| differ, but the base differs from itself too | 12 (words about time and load, or a daemon that was a moment faster) |
| results told as current, checked against the plain runner | 18,927, **none wrong** |

The stores: as they were, some counts gone, counts of another counter version, no results, no code store, `counts_keys` dropped, all eight indexes dropped.

I also ran the old and the new query on the same stores: 81 times, 6,004 rows, 1,180 of them without a count. All equal.

## Run 3: a large store

5,567 source files in each of two worktrees, 105,555 counts, 100,072 results. "Cold" means that the memory of the machine was emptied before each start.

| | this commit | base |
| --- | --- | --- |
| **first start after an upgrade from the stable, cold** | **6 of 6 told at once, 0.37 to 0.47 s** | **0 of 6, told after 4.2 to 9.0 s** |
| the query alone, cold | 0.24 to 0.52 s | 5.5 to 6.4 s |
| later first start, cold | told at once, 0.17 to 0.23 s | told at once, 0.16 to 0.27 s |
| store without its indexes, cold | empty after 1.7 s, told after 4.1 to 8.2 s | empty after 1.7 s, told after 4.2 to 7.2 s |
| store without its indexes, not cold | told at once, 0.7 to 1.2 s | told at once, 0.8 to 1.1 s |

- Making `counts_keys` takes 0.2 s, or 6 s with a cold disk. It has 7 MB beside a table of 563 MB.
- Ordinary writes: this commit costs nothing, because the index was there before. For information, measured with SQLite alone: 5,500 counts in 55 writes took 2.9 and 6.3 s with the index, 1.8 and 3.4 s without it. One count took 0.2 to 0.6 ms and 0.1 to 0.3 ms.

## Tests

- The new unit test passes. With the old query put back it fails: SQLite then takes the primary key of the wide table.
- `squeal-daemon`: 16 library tests (`surfaces`, `writer::database`, `lifecycle`) and 21 of `store_and_engine` (`surfaces`, `code`) passed.
- There is no CI run for this commit that I could find.

## Notes, not blocking

1. **The first start of the beta on a store of the stable runs all tests again** (18 of 18 files in each worktree here), although the stable had just run them. A later upgrade of the same store ran 0 to 12 files again. The base does the same. It costs time once, nothing wrong is told.
2. A store from before 0.1.542 still starts without a message on a cold disk, because all indexes are made first. The base does the same.
3. `Data::unjudged` in the same file still reads the wide table through its primary key. It asks only for a few named files, so it is cheap.

## Not tested

- macOS.
- A real store that 0.1.541 or an older version wrote. I dropped the indexes of a new one.
- A power failure while the indexes are made. `kill -9` does not test that.
- The text "Complexity: counting, N of M" in a real session: the start message leaves out an unfinished line on purpose. The commit's own test covers it.
- A disk slower than that of the sandbox.
- Real sessions of Claude Code, Codex, Pi or OpenCode. The hooks were called as Claude Code calls them.
