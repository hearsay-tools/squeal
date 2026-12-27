PASS 89c87f677c989153546292aa415c1aedd7243ab6

# Row 032-714: several threads read ahead what a first registration needs

**No blocker was found.** Range: `d964cad597..89c87f677c`. One disk gets slower with it, see note 1.

The runs were made on `390160b2a6` with its base `1b1a087f45`. The commit was then moved to a line without rows 767, 785 and 874. I compared both: the same patch id, and no difference at all in `lifecycle/beside.rs`, `writer/` and `squeal-store`. A short last look with the build of `89c87f677c` gave the same picture on the scattered store: told after 1.4 s with 4 of 4 at once (base 3.3 s and 0 of 4); with 1 ms for a read 5.7 s (base 9.1 s, 2 rounds each). With a stopped disk and with `kill -9` no reader was left and the store was intact.

| build | `bin/squeal` (sha256) |
| --- | --- |
| `390160b2a6` | `a4ab51b2067491e78041825559fb0b856ad25eb240e32c8e1cae9695a5bb1e46` |
| base `1b1a087f45` | `1c79aef7b0b18e6537479e19eab2a3093599a61e9951f483eb423f39b82c2ca8` |
| `89c87f677c` | `580e5676c92c7f5bd0b83b565535c1c063d7ca1f31ad17a60f0aefb8cefc63ab` |

The store of runs 1 and 3: two worktrees with 50,860 recorded checks each, made by 412 real test files, 6,920 source files and 100,000 results. "In order" is the store as Squeal wrote it. "Scattered" has the same rows, written again in random order, like a store after a long life. "Cold" means that the memory of the machine was emptied before each start.

## Run 1: the threads

Each case began when the reading threads were seen in the process, on a disk with 5 ms for each read.

| case | this commit | base |
| --- | --- | --- |
| the disk stops answering | hooks end after 1.8 s, as the base; all threads gone 6 s after the disk answers again | the same |
| `kill -9` of the daemon, also with a stopped disk | process gone after 0.02 s | the same |
| store files removed, or replaced by another copy | no thread left, the next session is told after 0.2 and 1.0 s | 1.9 and 3.1 s |
| `squeal stop` at that moment | "No daemon running", the daemon goes on | the same (note 3) |
| the store afterwards | intact in all cases | intact in all cases |

**32 worktrees ask for the first time at once**, in one new daemon with the usual limit of 1,024 descriptors:

| | this commit | base |
| --- | --- | --- |
| told after, median, three disks | **3.1 to 5.3 s** | 5.6 to 16.5 s |
| slowest | 4.4 to 7.1 s | 7.6 to 23.0 s |
| longest hook | 1.8 s | 1.8 s |
| threads, most / after | 107 / 12 | 31 / 12 |
| descriptors, most / after | **199 / 98** | 77 / 28 |
| memory of the daemon, most / after | 78 / 26 MB | 75 / 36 MB |

- No error, no session without a message.
- The descriptors do not all come back while the daemon lives: 35 against 21 after 45 s with one worktree. SQLite keeps a file open that was closed while another connection of the process holds a lock, and uses it again. The number is bounded by the most readers at one time, and the daemon keeps at most 32 worktrees. So it stays far below the limit.

## Run 2: the same answers, and the writes of tests

**The same histories with and without it.** Random edits, failures, fixes and commits in three worktrees, also on stores with an index dropped, with counts gone, with old counts, without results and without the code store. After each history the same store was asked three times, each time by a new daemon: first start, second start, stop, status, code and states in each worktree.

| order of the three builds | cases | answers compared | current results checked against the plain runner | wrong | answers that differ | the base also differs from itself |
| --- | --- | --- | --- | --- | --- | --- |
| base, this commit, base | 181 | 3,258 | 54,720 | **0** | 15 | 31 |
| this commit, base, this commit (control) | 80 | 1,440 | 27,051 | **0** | 3 | 16 |

- In the control the last column counts answers where this commit differs from itself.
- **One history on a busy machine gave 7 of the 15**, and there not only words differed. Tests that a killed daemon had left in its queue were still finishing while the builds were compared. In one worktree this commit had 11 of 14 test files current and told 5 failures; the base had 10 of 14 and told 4. The base differed from itself 9 times in the same history, also in its states. I made the same history again on a quiet machine, in both orders: **no answer differed**, and each current result was right.
- The other 11 (8 and 3) differ in words that depend on the moment: "workspace not confirmed" against "current", files not judged yet, the retry advice that names the load, functions counted since a session started. No failure, count of failures or state differed in them.
- With the order turned round, "not confirmed" is again said by the build in the middle, now the base. So it comes from the order of the runs, not from the read-ahead.
- One early run that I stopped is left out of the table. It had 2 differences, both in the words about complexity "since the oldest registered session started".

**Tests that write meanwhile.** The first session of the second worktree began while a failure and its fix were made again and again in the first one. 8 rounds for each version, disks with 0, 1 and 5 ms.

| | this commit | base |
| --- | --- | --- |
| edit to told, median of the rounds | 0.66 to 1.9 s | 0.63 to 5.3 s |
| longest wait for the write lock | 0.73 to 1.23 s | 0.53 to 1.23 s |
| largest write-ahead log | 6.9 to 19 MB | 6.8 to 35 MB |

**From version to version**, on Node 24 and 22: stable, this commit, base, this commit, rollback. Each failure and each fix was told once in each worktree, and between the betas no test ran again.

## Run 3: the cost and the gain

First session of a new daemon, versions in turn, 3 to 5 rounds each. "At once" means that the start message itself told the record.

| store | disk | this commit: told after | at once | base: told after | at once |
| --- | --- | --- | --- | --- | --- |
| scattered | the machine's own, cold | **1.4 s** | **4 of 4** | 3.3 s | 2 of 4 |
| scattered | the same, 2 processors | **1.4 s** | **4 of 4** | 3.2 s | 1 of 4 |
| scattered | the same, 2 GB of memory | **1.3 s** | 3 of 3 | 1.5 s | 3 of 3 |
| scattered | 1 ms for a read | **3.4 s** | 0 of 3 | 9.1 s | 0 of 3 |
| scattered | 1 ms for a read, 2 GB of memory | **1.4 s** | **3 of 3** | 7.0 s | 0 of 3 |
| scattered | 5 ms for a read | **5.5 s** | 0 of 3 | 33.8 s | 0 of 3 |
| scattered | 2,500 reads a second | 3.6 s | 0 of 3 | 3.7 s | 0 of 3 |
| scattered | 500 reads a second | 18.2 s | 0 of 3 | 16.4 s | 0 of 3 |
| in order | the machine's own, cold | 1.5 s | 4 of 4 | 1.7 s | 4 of 4 |
| in order | 1 ms for a read | 1.5 s | 3 of 3 | 1.5 s | 3 of 3 |
| in order | 5 ms for a read | **3.2 s** | **0 of 3** | 1.4 s | 3 of 3 |
| in order | 2,500 reads a second | **3.3 s** | **0 of 3** | 1.6 s | 3 of 3 |
| in order | 500 reads a second | 10.5 s | 0 of 3 | 8.7 s | 0 of 3 |
| scattered | everything in memory | 0.94 s | 5 of 5 | 0.90 s | 5 of 5 |
| scattered | in memory, 2 processors | 0.88 s | 4 of 4 | 0.90 s | 4 of 4 |

- Processor time of the daemon until the message: in memory 1.07 s against 0.83 s, cold between 0.7 and 1.7 s for both. With a store in order it is about twice the base (1.3 against 0.6 s).
- Threads 30 against 14 to 16 for one worktree. Memory is the same, at most 0.17 GB. With a limit of 2 GB nothing changed.

## Tests

- `cargo test -p squeal-daemon --lib` for `beside`, `ahead`, `writer` and `lifecycle`: 40 passed, 31 ignored as marked.
- There is no CI run for this commit that I could find.

## Notes, not blocking

1. **A disk with a limit on reads per second gains nothing, and loses with a store in order.** That is a usual cloud disk (3,000 reads a second). Eight readers jump from part to part, so the kernel does not read ahead for them, and each page is a read of its own. The base reads the same rows in large pieces. The start is then silent and the next hook tells the record, so nothing wrong is told. A way out to try: larger parts that follow each other for one reader, or `posix_fadvise(WILLNEED)` over the store file when it is small. Row 871 will use the same code for hooks: measure it there on such a disk too.
2. The read begins with the first question of any hook. In a daemon that is only asked and never registers, it reads once for nothing.
3. `squeal stop` in the first second of a daemon says "No daemon running" and leaves it running. The base does the same, but a user who stops a busy machine will meet it.

## Not tested

- macOS, and a real network or rotating disk. The slow disks were made with device-mapper delays and limits of the kernel.
- A store of a real project after months. "Scattered" is the worst order, "in order" the best; a real one lies between.
- Row 871, which is to use `writer/ahead.rs` for hooks.
- Real sessions of Claude Code, Codex, Pi or OpenCode. The hooks were called as Claude Code calls them.
