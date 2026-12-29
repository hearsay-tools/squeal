# Review of row 032-1110, part 2: an unchanged folder is not read again in each look

**PASS 262cbcae773bc0c2a5a4bf92eb2710cce2394199.** 0 blockers, 0 should-fix, 2 notes.
Base `1a69a352a854d66f8b000a59c2f5f444b361c2e6`. The hint cut (`ddfc00df23`) is not part of this review.
Reviewers: GPT-6.1 Sol began (model, Vitest rounds, mutations, exact clock rollback) and was stopped by its provider's filter. Claude Opus 5.6 finished (read the probes and the diff, ran the clock jumps and the content side, gave the verdict). Author: GPT-6.3 Astra.

## Not tested

- Run B does not show that a folder was reused: it has no counter, and in every round the listed folder had just changed. It proves that the real program gives right results around changes. That reused digests are right rests on run A and the clock jumps.
- XFS, a kernel other than the runners' one, a real suspend or VM snapshot restore. The jumps set the realtime clock instead.
- macOS, Docker overlay and network disks: by reading only (the file system check answers no; its "always yes" mutation is red).
- Memory and the time of the first look: by reading only.
- No full suite was run for this review. CI on the head: `Rust parity` (52410599275) and `Private material` green, `Rust` (52410596220) **cancelled**, so it has no result. The release commit still needs its own green CI.

## Notes (not blocking)

1. **Proven, outside normal use.** The realtime clock is set back to exactly the old ctime of a settled folder and a name is added in that tick: all six stamp fields are equal, the head keeps the old digest, the base reads the folder (run 52412210759, ext4 and tmpfs). The coordinator ruled it a note on two conditions, and both hold:
   - *The base has the same limit for file content.* On the base, a settled file overwritten with the same size by the same trick kept its old hash in 12 of 12 attempts on ext4 and 12 of 12 on tmpfs, also when the path was named as a hint. `revision/observe.rs`, `observe`: an equal stat returns `Reused` before any read.
   - *Jumps that are not aimed never hid a change.* See "Clock jumps" below.
2. The table of run A counts few successful plain removals (74) and renames (84), because the random name often did not exist. Names also go in the steps for transient, ignored, kind and link changes, and the clock jumps remove and rename too, so this is no gap in the verdict.

## Runs

All on GitHub's Linux machines, product code exactly at the base or head named.

**A. Model against the disk** (run 52412665075, head). 20,000 random steps per file system: names added, removed, renamed, file to folder, links, ignored names, a name that comes and goes, folder replaced, moved away and back, `.git` appears, unreadable and back, bind mount and tmpfs over it, watch loss, passes stamped 5 s early and late. After each accepted look all 16 digests were compared with a full read.

| File system | Looks | Folders reused | Folders read | Compared | Refused looks | Mounts | Differences |
|---|---|---|---|---|---|---|---|
| ext4 | 6,977 | 2,137 | 109,495 | 111,632 | 1,170 | 16 | 0 |
| tmpfs | 6,977 | 2,137 | 109,495 | 111,632 | 1,170 | 16 | 0 |

The refused looks match the 1,170 steps that made a folder unreadable; the printed ones say `Permission denied` from git. The run before it (52412210829) had 2,147 reused and no difference on both.

**Clock jumps** (run 52413514475, head). 2,500 random steps per file system, real `clock_settime`, 1 ms to 2 h, both directions, not aimed at a stamp, before, between and during looks, with changes during looks. After each step a quiet look was compared with a full read of all 16 folders.

| File system | Quiet looks | Folders reused | Compared | Jumps back / forward | Looks disturbed (refused) | Differences |
|---|---|---|---|---|---|---|
| ext4 | 2,500 | 16,069 | 40,000 | 1,267 / 1,259 | 635 (441) | 0 |
| tmpfs | 2,500 | 17,249 | 40,000 | 1,002 / 1,020 | 635 (270) | 0 |

Control: with the stamp comparison removed, the same probe is red at step 4 on both file systems.

**B. Real program against plain Vitest** (run 52412665075). 200 rounds for each of base and head on Node 22.19.0 and 26.13.0: ignored name, empty folder, normal name, added and removed 0 / 10 / 100 / 1,900 / 2,100 ms after a saved result, tests with `readdirSync`, a recursive read and `import.meta.glob`. All four: 200 finished, 0 unfinished, 0 different. In 100 of the 200 rounds plain Vitest had a failing file. The same four were also 200 of 200 in run 52412210829.

**C. Mutations** (runs 52411572078, 52412665075). Five guard tests green on the head. Six mutations, each red in a named test: no settled check, margin 0, only mtime, no `verify`, file system check always yes, loss ignored.

The model and Vitest jobs of 52411572078 are red through faults of the probe, corrected afterwards: a settings key the program does not know (base and head alike), and a `Permission denied` refusal the model did not expect.

**Build** (run 52411702794, first reviewer): lint, typecheck, build and the affected listing tests green.

## What fits, by invariant

1. Names: run A. A repository that appears in a child folder does not change the digest on the base either; one in the folder itself moves its times.
2. The proof: `accept` sets `views_at` together with the views, from the pass's own `created_at`, a value handed to the look before it reads anything. A digest read in an unsettled pass is read again in the next one, because the check uses the earlier of the two times. A refused pass changes neither. A new registration starts at 0, so nothing is reused.
3. `Walk::parent` answers from `closed`, which holds only folders this walk opened, on the worktree's device. In `stage` every way to a `Pass` goes through `walk.verify`; an error before it returns no pass, a moving pass gets no shortcut (`trusts_times`), and `spill` only moves stats that `verify` then checks. A folder opened twice must have the same stat.
4. No shortcut on loss, rearm or a moving pass (`pinned` is None). A recursive read always reads, and its result wins over a kept digest. macOS, overlay and network disks answer no.
5. Per folder the stamp has the same six numbers as the old identity; the listing gains one number. The first look reuses nothing and pays one `fstatfs`.

The probes are on `cez/60735288-rev-looks-probes` (`f42c564975`) and `cez/60735288-rev-looks-jumps` (`1448258b23`).
