# Beta.259: full review of the combined code

**PASS `8db3d9d9e912e7dc8e2df722c78ce2f5114bbcf5`.** No blocker, no should-fix finding, four notes.

Range `d317669293..8db3d9d9e9`: 92 files, +3584 −363. The base is the source of beta.258.
Rows 1209, 1214, 1219, 1220, 1221 and 1223. The first reviewer's provider stopped that session after step 1.
This reviewer is of the same model family as the authors, which is a weaker check than another family.
I wrote down the invariants from the code first and read the earlier reviews last. They do not contradict this record.

## Invariants, from the code

1. A worktree keeps its proof only while each of its keys and states is looked at, or has no key. A row without a key says itself that it is due.
2. A job that says "no observations" writes no key, state, result or shared input. The writers that say so were read one by one. Test builds also compare a marker around each job.
3. The clean-up of made-up names ends the proof of its own worktree. Peers lose the keys of the files concerned, and only those.
4. A commit keeps results only if git has the same files, rules and ignored set, and no link moved. A new file withdraws all.
5. A set of states without a proof gives way to a stored result only if neither side holds a failure.
6. A named wait asks one run at a key. An open request of a worktree that is gone goes to whoever has the file at that key.

## Runs

All on hosted Linux runners. Product sources were the candidate's. The packages of the candidate were built from its stamped commit `0b8c812517`,
which differs only in version stamps and the embedded bundles. Every result was read from the raw log.

| Step | Run | What | Result |
|---|---|---|---|
| 1 | 52800071724, 52801236193 | random hunt, seeds 1 to 20, 16 steps each | 20 of 20 clean, 15846 results compared, 658 cold engines, 249 settled, 111 left unsettled, no judge skipped |
| 1 | same | control: a planted fault in the readers | found: `OLD KEY p0.test.mjs`, directly after a step |
| 2 | 52806310274 | 1223: states without a proof give way, in the own and in the other worktree, with a stored failure among them | clean, 693 compared |
| 2 | 52807444371 | 1220: clean-up of 300 old names while a peer has the proof, and in the own worktree; then two edits | clean, 360 compared; the peer kept its proof and lost the one key, the own proof ended, and the second edit withdrew one file |
| 3 | 52804884707 | 1214: commit or checkout 0 to 11 turns after a new file | clean, 457 compared |
| 3 | 52804891152 | 1214: an ignored file takes over an import: alone, with a commit, after a new file, with an edit | the same on beta.258 and beta.259, 179 compared each; see N1 |
| 4 | 52804884707 | 1219 with 1214: 12 commits in one worktree beside a prompt and an edit in the other | clean, 1266 compared; the proof stayed each time, 1 to 4 files withdrawn |
| 4 | 52806315309 | the same with real packages and hooks, 5 rounds | each failure and each repair told in both worktrees; beta.258 132, beta.259 two times 132 compared, no fault |
| 5 | 52804891152 | 1223 with 1221: a file in two projects, three worktrees ask at once, by name and by a declared input, 8 rounds; then one tree differs | 99 compared on each beta, no fault |
| 6 | 52804891152 | open work, clean stop, other version: 258 and 259 by turns, stable 0.1.812 and 259 by turns | 254 compared, no fault |
| 6 | 52806875770 | open work, daemon killed, other version: 258 and 259 both ways, stable and 259 both ways, 259 and 259; control stable and 258 | 527 compared, no fault |
| control | 52804884707 | the same planted fault under the cases of steps 2 and 4 | step 4 found it, and 1223 too |

Step 1 covered each new action: 34 commits, 35 checkouts, 30 new files, 33 restarts, 58 edits, 320 rounds of prompt, stop and session end in the other worktree.
Made-up names were in every world. The hunt left out the steps shadow, deleted file, lockfile, import and foreign writer.

### Red runs that were faults of a probe

- 52798099490: both sessions had one id, and plain Vitest left a folder on the disk after the keys were saved. 52799200000 and 52802425652: the probe did not compile.
- 52804884707, names: the probe wrote to the store past the writer. 52806310274, names: it compared with a new engine, which forgets the names at its start, before the clean-up had run.
  The beta.258 job of 52804884707 did not compile. The real packages gave that comparison.
- 52804891152, "never told": the probe dropped the text of the prompt hook, which had told the failure.
- 52804891152, 52805534770 and 52806443614, "kill": the probe ended the runner hosts but not the daemon. See N3.

## Findings

No blocker. No should-fix.

## Notes

- **N1 (proven, not new, row 032-1208).** `a.test.mjs` imports `./pkg/choice`. `pkg/choice.js` passes, then an ignored `pkg/choice.mjs` appears that makes it fail.
  The pass stays current until the daemon starts anew. Beta.258 does the same in all four variants.
- **N2 (plausible, from code only, not new, row 032-1234).** The warm-up on macOS can end as abandoned while work is still owed.
  In `registration/drive/checkpoint.rs`, `check` lets a file without a proof win over files that are owed. In `checkpoint/slot.rs`, `advance` takes any error of a request, also "would block", as the end.
  Both need another edit's run to start between the admission and the request. These files did not change in the range. A change of timing by row 1219 cannot be ruled out.
  Fix: end as abandoned only if nothing is owed. On "would block" keep the asks and try again at the next tick.
- **N3 (proven, not new).** While the daemon of one version lives, another version does not start and names `squeal stop` as the way out.
  A named wait then ends with exit 3 and "no daemon", or runs to its deadline. Stable takes 60 seconds to give up. Beta.258 does the same in both directions.
- **N4 (read only).** Lint parts of row 1209 grow only for a first or a config look with a tool that starts anew and has no code of the project.
  An edit still waits for one part. A large part without any answer counts for nothing and its groups go one by one. No fault seen in the code.

## What fits

- The writers of 1220 and 1223 against the proof of 1219. The narrow commit of 1214 beside a session and an edit. The reader repair of 1221 under three waits.
- A store of beta.258 or stable in open work, forward and back, after a stop and after a kill.

## Not tested

- macOS, and Node 22. No local build, no full suite, no `rust.yml` or `rust-parity.yml`: the candidate's CI, the fresh-clone check and the used-store check are the coordinator's.
- Lint by a run of mine. pytest, Jest and node:test. Codex, Pi and OpenCode hooks.
- The hunt's left-out steps, and more than two worktrees of one store in the hunt.
- Row 1220 with a real second machine through packages. The hunt simulates the machine.
- A checkpoint that a second edit interrupts (N2). Merge conflicts, rebase and links: the review of row 1214 has them.
- Performance.
