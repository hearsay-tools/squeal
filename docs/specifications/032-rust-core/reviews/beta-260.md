# Beta.260: combined review

PASS `e33e32e0183bfba429ee4fe4d2be26fa885dd7e8`. Zero blockers, one proven
pre-existing note, no nits. Not a release clearance.

Base `8db3d9d9e912e7dc8e2df722c78ce2f5114bbcf5`.
`git fetch origin`, fast-forward of the prepared checkout, `git rev-parse HEAD`:
`ca526cef50ff725628b199ab30352de741711572`, then
`e33e32e0183bfba429ee4fe4d2be26fa885dd7e8` (review target). `git diff --stat` from base:
224 files, +18165 -7164. The second head only reorders two fields in synthetic hook input
(`foreign_reader.rs:88`). This was the private-material check failure on the first head,
run 52847772089. No product delta. Linux probes only. Gates per D15 and process 6d.

`squeal status --wait 60000` on the review file: `Named test files have no verdict`
(remote refused: installed dependencies differ). This does not cover the Rust
source. Verification of the product is on the runners below. `git diff --check`
on the record produced no output.

## Invariants checked

- A whole list covers unchanged keys. An earlier row does not make a result stale. A
  newer revision does not make a withdrawn key current. Pending writes must still
  settle. A cached hook read has to say what a read of the same transaction would say.
- The writer of a list can be a peer. Its list at a different key is not evidence
  for this test. Names without a file still matter to selection and to later creations.
- A running claim is not a pass. A waiter must survive loss of the owner, and an
  outstanding failure needs local confirmation. One transition per consumer.
- Reusing hashes must give the key of a fresh computation with these inputs. Old
  readers must be able to resume the same store with no new schema or key format.

## 1. Random hunt

Run 52848173019, probe `a73c984823` over `ca526cef50`. `random-hunt.yml`, test-only
extensions, `cargo test --locked -p squeal-daemon --features dev-harness --lib --no-run`,
then `hunt::random_steps --exact --ignored --nocapture`. Four initial orders (seeds 1-4),
then 16 seeds with matching edits to 20 modules in both trees, one odd. One test makes
and removes new names. Each step cycles the other session through prompt, end of turn,
acceptance and reopening. Read the raw logs: 20 `HUNT CLEAN`, 20 `1 passed; 0 failed`,
320 steps and peer cycles, 35 commits, 25 new files, 27 engine restarts (9 abrupt),
31 shared edits, 28 narrow edits, 140 steps left in flight, 220 successful settlements.
13,351 results compared, 681 cold engines. No discrepancy. The hunt compares keys,
verdicts and cached versus uncached news. It does not drive real sockets or prove
that the scheduler waited on a claim.

## 2. Readers across a listing (1233, 1235/1245, 1221)

Run 52850076256, `e33e32e018`. `pnpm install --frozen-lockfile` on the runner,
`cargo build --locked -p squeal-cli` (dev), `pnpm run lint` (`Checked 5680 files in 7s.
No fixes applied.`), `pnpm run typecheck`, `pnpm run build`, `git diff --exit-code`:
all completed, no tracked drift. Further CLI probes use the same stripped executable
(`71e616b031a9` digest prefix) and the checkout's runner host unless noted.

- `squeal-store/src/repos/test_files.rs:90` takes the larger of the physical revision
  and the last whole listing for this worktree, bounded on the marker side by the newest
  revision. This feeds status (including queue classification), `status_wait/selection.rs:247`
  and the phase and proof checks downstream, `why/mod.rs:57` and impact. `why` also
  reads results by key. Their run revisions stay the observation revisions.
- `hook_read/owner/durable.rs:121`, `own_proof.rs:212`, `test_news/told.rs:167` and both
  witness reads in `results/history.rs:393,428` use the same expression. A peer list at
  another key cannot prove a local change. `journal/batch.rs:211` marks partial files,
  not a whole revision. `test_news/budget.rs:191` replays the larger revision for an
  unchanged witness. Changed files are read again. `images.rs` expires unused images
  on commits; one image larger than 100,000 checks may stay alone.
- Physical revision comparisons remain in membership and in the two conditional
  writes (`results/mod.rs:246`, `results/dormant.rs:140`). `inventory/mod.rs:213`
  rewrites waiting, keyless and partial rows even without a key change. A claim is
  for the exact key. No stale-revision verdict reader found.

Two node:test worktrees, 49 test files each, 4,804,647 bytes of lists (over the hook
budget). A failed, then B failed at the same input. B alone repaired it. After separate
unrelated saves, the list was B's, A's physical/listed revisions were 1/2, B's 2/3.
On the hot read, after 64 seconds and after stopping and starting both, pathless
status reported 1 vs 0 failures, named status and the 15 s named wait exited 1 vs 0.
A still said `observed at revision 1, current`. Each prompt got the failure once,
only B got `FAIL -> PASS`. No Stop or tool batch repeated it. `why` by file matched
both a test and its file check, so did not select one.

`why red260` on the hot and 64 s reads (52850880916), then across SIGKILL of the
one fixture daemon (52851308999): FAIL current at 1 vs PASS current at 2. A's
`why` identified the replaced result at its key as B's, not A's. A consumer that
had not pulled the failure got it once at Stop after idle, or once at prompt after
restart. No replay to B. The first follow-up stopped before SIGKILL (probe could
not read an unrelated process link); the second skipped inaccessible processes.

## 3. Shared lists, superseded and missing imports (1220, 1221, 1227, 1244)

Run 52851602030. Two Vitest worktrees, internal pnpm layout. B took 12 of A's
16 walks and made 4 locally. Confirmation: `12 the same, 0 not`. Two readers each:

- A only: added `choice.mjs`, taking precedence over `choice.js` for `./src/choice`.
- B only: filled absent `~/later`, `ui?local/query` and `./src/gone.mjs`. Each reader
  dynamically imports the name, catches absence as 0 and expects 0. New files export 1.
- Then both: each tree got the remaining files.

Before asking for waits, current failures were 2 in A vs 6 in B, then 8 vs 8.
All 12 named source waits exited 1 and included both readers. Compared full keys,
validity and outcomes with `run --all --force --wait 55000` on four independent
fresh fixture stores. 64 comparisons, four empty diffs. The logs show two walks
refused on each first edit and full takeover on convergence. They count adoptions,
not per-file identities. No evidence that confirmation corrected a bad adoption.

## 4. Owner changes its mind (1230)

`squeal-scheduler/src/claims.rs:23,70` ties a wait to the queued key, not the peer's
next key. The writer checks for a result or running owner under the dispatch lock
(`registration/drive/claims.rs:86`); release is only a wakeup, not a result.

Run 52851918832. Three Vitest trees, 12 files each, same committed edit to a
transitive input. Held B inside the last test. All three keys agreed (`c605d8cb68`),
starts A/B/C were 0/1/0, and A and C each had four claim waits. B committed a
passing change before release. A was already running again at release. Both waiters
settled without a pull. `RED 31`, current, named wait exit 1 in A and C. Two starts
in A (includes the single-file confirmation), one in C. B's new key was stale then
its named wait returned current, exit 0. Next, all three committed the same repair.
A and C got one `PASS -> FAIL` and one `FAIL -> PASS` each, in both the SQL ledger
and the tool batches. C identified its inherited recovery. B got neither. Five reads
and Stop per round, no repeats. All 72 checks current and passing at the end.

## 5. Kept inputs and repository facts (1247, 1021)

Run 52852341669. Added a test beside `reads/differential/segments.rs` only on the
runner. Seed 260, change one shared or private input, test, HEAD or config, rotate
the test set, omit and reintroduce members, and vary which input one test names.
`cargo test --locked -p squeal-engine --lib keying::reads::differential::segments -- --nocapture`:
`2 passed; 0 failed`. 800 passes, 214 partial, 206 reduced whole, 1,101 memo hits.
4,143 full key comparisons against new `Keying::default()` instances. No missing or
different key. `reads/memo.rs:134` excludes repository reads from direct file reuse.
The node:test CLI probe in this run does not exercise that boundary: it tracks module
loads, not these arbitrary `fs` reads. Its passes survived a switch. Its key comparator
also omitted an imported file for three readers. I used Vitest to check the recorder.

Run 52853180122, `e33e32e018` (52852933798 first stopped in the probe's output
parser). Two branches at one commit, two values of `test.mode`, a common import
restored to earlier bytes, 11 states. With `statSync('.git')` before reading HEAD or
config, both readers got the right key and verdict throughout. Named waits failed
on the right branch or setting and the hooks reported those transitions.

### N1. Proven wrong pass for a direct read below `.git` (032-872)

`src/runners/observe/inputs.ts:83,117-119` only carries the repository evidence if
the test also asked for `.git` itself. The same test without that stat has neither
HEAD nor config in its stored list. Probe `e123217164`, `review/case.py`:

1. Start green. Test r4 throws if `readFileSync('.git/HEAD','utf8')` includes
   `other`; r5 if `.git/config` includes `red`. Both import `both.mjs`.
2. `git switch other`, then `git config test.mode red`. Plain Vitest failed r4,
   then r4 and r5. `status --wait 18000` over the test files and the hook reported
   only the controls with the stat. Both direct readers were still current passes.
3. Change `both.mjs` from 0 to 1. Both failures appear. Switch back to main, leave
   the setting red, restore 0. The hook sends `FAIL -> PASS` for r5 at revision 2.
   The test still throws on red. A pass at the old import key was reused.

Repair: carry the recorded Git look even without a separate `.git` access or other
file read. Key the supported inputs, withhold unsupported ones, invalidate results
saved without the evidence. Cover both a same-commit switch and an import restore.

Base control 52853569726 compiled `8db3d9d9e9`, same script and inputs without the
two stat controls. Same keys `68a13c5f` and `ae0b11ea`, same wrong passes, wait
exit 0 vs plain Vitest exit 1, same false recovery at revision 2. Not introduced
by this range. Reported immediately. The coordinator explicitly kept this as a
note for 260 if it reproduced at base. Row 032-872 remains open. Stable's direct
read also produced both wrong passes and the same false recovery in 52854643020.

## 6. Open work in both directions

Run 52854233774. Linux x64 package `0.2.0-beta.259`, stable plugin at `ace84ed8f3`
(`0.1.812`), candidate dev binary as in step 2 (unstamped, also prints `0.1.812`).
Two independent stores. Two Vitest worktrees in each, nine tests each. Started old,
opened a failure in A, advanced each tree separately, then interrupted all fixture
processes with one running row in **each** tree. Edited B again while offline.
Started the candidate on the same store. Repeated with repairs in flight, back
to the original version. Four handoffs. Import lists shared, not separate stores:
the candidate took six walks on the first store, four on the second.

- Before both rollbacks, the untouched failure and pass rows had physical revision
  3 and listed revision 5. The old readers read raw revisions. After startup and
  `status --wait 40000` by test name, both rewrote them to 5 in A, 6 in B. Same
  failure in A at each version's original key, no failure for that file in B.
- Both cycles: failed files (A / B) went from r0 / none to r0+r1 / r2 on takeover,
  r0 / r3 on return, none / none after final repairs. All 144 file checks across
  those four samples per cycle agreed with input bytes, current and no pending rows.
  Wait exit codes agreed. The beta round trip also delivered each change once.
  Stable has no `hook` subcommand (exit 2 in this probe). Its own hook is a script.

Repeated the stable round trip in 52854643020 with the stable plugin's `hooks/run`
and `dist` scripts. Same verdicts. Stable delivered r0 on the first prompt. On
entry to the candidate, prompts were quiet; Stop registered the sessions and
listed r1 and r0 in A, r2 in B. This is a new registration snapshot, not another
r0 transition. On return, stable's prompts delivered both recoveries and B's new
failure, then both final repairs. Stops on stable did not repeat the prompts.

## Cross-check and limits

Checked the individual review records last, from `origin/main` at `c488d05e32`.
The fixes for the missing reader, multi-project writer, waiting row and speculative
decode are in the range, as are the alias query guard and the revised Git check.
The failed follow-ups for kept lists after an add (`34eed37c65`, `dd36ba9738`)
and lint (`4c353be3e5`, `393145f2a5`) are not ancestors.
`git diff 5fedcceba4 e33e32e018 -- rust/crates/squeal-lint` was empty. This review does not clear
those follow-ups. For the next change, keep the whole-list marker scoped to its
worktree, write pending rows before matching completion, and compare the selected
reader set as well as result keys. A fresh key cannot correct an omitted input.

CI snapshot (`gh run list --commit`): source 52849064573 private check passed.
Separate stamp `91d03d17b594a58028c4d8b05e7c2563efad7d98`: CI 52849103794,
bundles 52849103869 and private check 52849103777 passed. Rust 52849103894 and
parity 52849103773 in progress at inspection. Load 52849127427 **RED**. Three
runs each for stable 0.1.812, beta.259 and the stamp. The verdict cites child
counts and lint rows, including 58,414 to 58,581 lint rows vs 1,774 to 2,367 on
stable. No independent benchmark or release decision here.

**Not tested:** no full suites or release installation, fresh-clone or large used-store
gates, production projects, non-Linux platforms, test machines, alternate Node floor,
Jest or pytest in the combined probes. No reproduction of every isolated row test,
pressure at the image cap, interrupted installer, parallel mixed-version writers,
async wake, or forced peer death in step 4. Idle expiry was by elapsed time, not
an instrumented count of deallocations. Store round trips checked startup, waits,
current results and hook output, not whether an old version did extra runs.
