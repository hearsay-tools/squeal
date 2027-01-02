# 032-1261: code analysis

**FAIL db98b8a07cea8b159499f55748e12e464d38bb7d**. One proven regression (B1), one shared omission (S1), no nits.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD`: `db98b8a07cea8b159499f55748e12e464d38bb7d` in a clean isolated checkout. The supplied branch started at `d9324486e7` (beta.10), not this candidate. No local builds or tests. Its `squeal checks` listed no Rust test suite. `squeal status --wait 60000` on the five changed Rust paths timed out at revision 0 with the remote dormant. Not candidate evidence.
- GitHub Actions on Ubuntu x64. `cargo build --locked -p squeal-cli` from clean checkouts: `e6b193722b` (base source, version string 0.1.812), `4d97584036` (stamped beta.261), `db98b8a07c` (candidate, also stamped beta.261). The product diff after the stamp is confined to three daemon analysis files and two test files. Each probe used the corresponding committed host bundle, synthetic git repositories, private homes and node:test in lookup-only mode.
- Run 52939504428: at the candidate, `pnpm install --frozen-lockfile` completed in 2.7 s, `pnpm run lint` checked 5,680 files, 16 warnings and 2 infos, `pnpm run typecheck` and `pnpm run build` exited 0; `git status --short` empty. The probe stopped on my diagnostic's missing log file after a detached launch. Not product evidence.
- Candidate CI: private material 52938599475 passed. Rust 52938620361 and parity 52938624321 still running at the last read. No full-suite request or boat benchmark. The measurements below are a focused GitHub probe, not the step 6c scorecard.

## Paired observations

Run 52940456188 (probe `55a27b56e6`) was red. It caught the session omission below, the base's different history, JSON ordering differences against a cold tree and my invalid measurement arrangement (both versions rejected extra SQLite triggers). No retry treated these as passes.

- Serial control: 441 TypeScript files, 6,601 functions before the edits. Wait for a reserved state, then change, delete, rename, rename twice, rewrite twice and add files (seed 1261). Replay in a clean store after the pass instead. Compared every row in the nine application tables of `code.sqlite`, replacing the worktree ID and wall times, retaining revisions, check IDs, edit marks and transitions. Candidate overlap and serial replay matched (`43ac5182178134`), including the revision 1 `first-seen-fail` for `new0`. Base overlap folded the edit into its first count and had zero transitions. Its serial control had one.
- Separate cold-tree comparison: same random operations during first and later writes, starting a sibling during the first and switching branches and changing the threshold from 2 to 3 during later writes. Compared all current file rows and hashes, joined counts including encoded functions and errors, and all current states by path, name, occurrence, measure, outcome, value, threshold and blob. History is not expected to match a cold tree. Both versions agreed with clean stores: 441 files each, 6,584 / 7,093 / 7,133 states, 2 / 4 / 5 over, none pending. The sibling had 6,601 states, one over. Changing one value to 99 in a copied database tripped the state comparison on both sides.
- `SIGKILL` during the first count left 200 reserved states, no live states, no cursor, and empty `code --json` functions and files on both sides. Killing between halves left 6,601 live and 6,601 reserved states, a complexity cursor but no coverage summary. The CLI showed the original failure. After an offline edit and restart with coverage enabled, both cuts reached 19,761 states on each binary, no reserved rows and `quick_check` OK. The between-halves runs retained the edit's transition, unlike a cold count.
- One store, alternating `4d97584036` / candidate / `4d97584036` / candidate with edits while stopped. Revisions 0 to 3, 96 files, 1,423 / 1,424 / 1,423 / 1,424 states. Each matched its fresh current rows. History grew by `first-seen-fail`, `removed`, `first-seen-fail`. This is a source-built restart comparison, not a live upgrade.

Run 52941527755 (probe `7de1375319`, `experiment.py`) checked ordering separately. It exited 0, but its diagnostic hook output proves B1 below. The workflow did not assert on that output.

- In the random cases each `code --json` function's `changedAt` matched its state and the order was descending by that revision, then by path (one failure per path). This is the order in `squeal-code/src/report.rs:293`. A cold store puts all failures at revision 0. For example, on the candidate `new0` (1) preceded `ALREADY` (0), whereas the base gave both 1 and sorted by path. With provenance checked separately, the remaining JSON matched the cold trees and each other after ordering by identity. This is not a claim of byte equality. The earlier order mismatches on restart also put the new failure ahead of `ALREADY`.
- One run each, three new worktrees of 1,101 source files and 22,001 functions each, one edit per worktree when staging appeared. Read-only samples of the reserved `counted_at` and live `pass:` revision every ~8 ms. Base: six observed full-copy starts (0 then 1 per root), only three cursor publications (1). Candidate: three full copies (0) plus three small follow-ups, six cursor publications (0 then 1). All reached revision 1 without leftovers. Daemon `/proc/<pid>/io` `write_bytes` was 283,623,424 base vs 272,392,192 candidate; `wchar` was 300,869,572 vs 287,744,978. Whole daemon, not just SQLite. These are observed revision passes, not counts of every input or aborted job.

## Blocker B1 (proven): a superseded edit announces a failure at the revision that fixed it

`rust/crates/squeal-daemon/src/registration/analysis/code.rs:174-186`, `lane.rs:52-58,392`, `mod.rs:132-136,415-423`. Violates 032 D15 (provenance and currentness) and the row's no-wrong-message requirement. A complete count is not necessarily a current count. Ordinary edits now advance the generation without invalidating the old complexity publication. `write_late` admits it even for an edit pass. The stale check at `lane.rs:331` suppresses the lane's status, not the live rows already published. Delivery reads those rows (`delivery/sides.rs:100`, `surfaces/code/delta.rs:60-68`).

Reproduce with `stale()` in run 52941527755, on each binary:

1. Register a Codex session on 441 TS files with threshold 2 and coverage off. Let revision 0 finish and consume the initial summary (one old failure). Confirm the next hook is quiet.
2. Add `src/A.ts` with `export function TRANSIENT(x){return x && x.y && x.z && x.w && x.a}`. Rewrite 160 other files with 80 simple functions apiece. At 64 reserved complexity states, change the body to `return x` and rewrite those files again. No daemon pause or injected database change.
3. As soon as the live code cursor advances past 0, read the main revisions and invoke `hook codex post-tool-use`. Both ledgers already recorded `src/A.ts` changing from blob `9c18173b` at revision 1 to `5330359d` at revision 2. Read `code --json` and `status --json`. After rest, invoke the hook again.

Base's first cursor was 2. No complexity message, one over. Candidate's first cursor was 1. Its hook said `1 complexity change at revision 2` and `FAIL complexity: TRANSIENT (src/A.ts:1) is 5, over 2`. The CLI listed the failure with `changedAt: 1`; status reported `over: 2`, `sinceRegistration: 1`, `pending: 0`. The next hook said `PASS complexity: TRANSIENT (src/A.ts:1) is 1, at or under 2`, **also at revision 2**. The final store agreed with the disk. Waiting for quiet alone misses the false alert.

**Repair and re-review:** confine the late-write exception to complete first fills. Keep the generation fence for later edit publications unless the corresponding inputs are proven unchanged. Keep policy, hold, retirement and coverage fences. Add an assertion on both hooks in the two-edit case above, including the intervening ledger revision. No stale FAIL and no matching spurious recovery. Verify a failure that survives the second edit is still delivered once, and keep the first-fill serial and copy-count controls.

## Should-fix S1 (proven on both versions, not a regression)

`rust/crates/squeal-daemon/src/surfaces/code/mod.rs:279-280` and `surfaces/code/summary.rs:82`. In run 52940456188 a Codex session registered at 0. While 200 (base) / 400 (candidate) states were reserved but none live, add a new complexity-5 function `INTRODUCED`. Wait for both passes before the next hook. A tool, prompt and two more tools yielded a count of two, **zero** named failures. The old `ALREADY` was never named, correctly. Candidate had `first-seen-fail` at 1 and `sinceRegistration: 1`; base had neither. Both marked `INTRODUCED` told by count only. A second addition `LATER` during a later broad pass was named exactly once on each and marked `full`.

The first-pass exact-once check therefore failed on both. The initial summary seeds every current failure and skips the delta. Track separately: seed only the baseline for this summary and preserve eligible post-baseline crossings, with a delayed-first-hook test. No evidence that this diff introduced the shared omission.

## What fits and limits

- Reserved rows remained distinct from the atomic publication. `code.rs:179,288-291` keeps generation checks for a batch needing refresh and for coverage writes. `mod.rs:149-162` and `lane.rs` retain explicit invalidation for holds, policy and retirement. The candidate tests exercise interruptions during first-fill writes but do not place a reader between two overtaking edit publications.
- No other blockers or nits. Not tested here: live holds or retirement mid-write, a forced read mismatch before counting, real coverage-producing test results under sustained load, macOS, arm64, release builds or an installed rollback. No indefinite pass observed. The board and status at the pinned commit do not name 032-1261; the supplied brief defined this part's acceptance criteria.

## Second look

**FAIL 68c1146e4bb6dc25547b9162a87dcc68365b2450**. B1 is fixed for later passes. One proven blocker remains on the same publication path: the first count can tell a session about a failure already fixed. No new should-fix or nit. S1 is separate (032-1269).

### Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD; git status --porcelain`: the clean detached review checkout was at `68c1146e4bb6dc25547b9162a87dcc68365b2450`. The supplied worktree started at `d9324486e7`. There `squeal checks` listed no Rust suite and `squeal status` showed revision 0, remote dormant, tests not listed. No local builds or tests.
- GitHub Linux x64 run **52944519129** failed. Reproduction scripts: `git show 9ee8a28e1c:.github/workflows/review-1261d.yml` and `git show 9ee8a28e1c:experiment.py` on `probe/review-1261d-paired`. The job checked clean detached heads and ran `cargo build --locked -p squeal-cli` at `e6b193722b` (base, 0.1.812) and the candidate (0.2.0-beta.261). `python3 -u "$TMPDIR/experiment.py"` ran each with its own bundle, synthetic repos, node:test lookup-only, coverage off, threshold 2. Exit 1. Assertions cover the first hook, the next after settlement, a prompt and another tool.

### B1, first fill (proven, blocking under 032 D15)

`experiment.py:198-250`, `fill(s, 'early')`:

1. Register Codex at revision 0 with 650 files of 44 simple functions each, `old.ts` over the limit and `src/A.ts` containing `TRANSIENT` at 1. After 420 ms, before a live count, change its body to the B1 expression above. Both ledgers recorded revision 1 (`5330359d` to `9c18173b`).
2. Wait for the reserved `TRANSIENT` state at 1, failing at 5. No live cursor or view yet. Restore `return x` and rewrite 160 other files with 80 simple functions each. At the first live cursor, read the ledger and call `hook codex post-tool-use`. Both ledgers already recorded the reverse blob change at revision 2.
3. Base published 2, counted one over and stayed quiet. Candidate published 1. Its hook said `complexity counted at revision 2` and `Complexity counted: 2 functions over 2`. The view marked `TRANSIENT` told by count. `code --json` listed it at `changedAt: 1`; `status --json` gave `over: 2, pending: 0`. After settlement the next hook said `PASS complexity: TRANSIENT (src/A.ts:1) is 1, at or under 2`, also at revision 2. No named FAIL preceded it. Only the candidate stored `fail-to-pass`. Both ended with 34,362 states and one over.

The same wrong count and recovery occurred only on the candidate in three more pairs. First published revision (base / candidate): already failing at registration (`entry`) 1 / 0; disable during staging, edit while off, re-enable, repair during the new fill (`toggle`) 4 / 3; SIGKILL during staging, edit offline, restart, repair during the new fill (`kill`) 2 / 1. The kill left 7,200 / 6,000 reserved states and no cursor.

`rust/crates/squeal-code-pass/src/pass/snapshot.rs:19-23` proves only that no cursor exists. `rust/crates/squeal-daemon/src/registration/analysis/code.rs:177-189` lets that batch publish late, not just stage. `surfaces/code/summary.rs:22-27,82` then counts and seeds those stale failures. `surfaces/code/delta.rs:74-91` sees the seeded view and reports recovery. Keep publication generation-fenced even on the first fill. Reuse prepared work only after validating the inputs that moved. Test the first visible count, CLI and following hook, not just the final rows.

### Controls and limits

- `stale()` from `7de1375319`, with assertions: both versions published 2 after two broad edits and 3 after three, with no complexity alert or recovery. A surviving failure was named exactly once on each. The candidate failed a separate grouping assertion: its second 160-file rewrite split across revisions 2 to 10, not one revision. It delivered once at 10. When both edits followed staging of the original passing state (`both`), neither version gave a wrong count or recovery. Off/on with a prior live cursor (`retained`) also gave one over, then silence on both.
- `serial()` from `55a27b56e6`, seed 3012261: all nine tables matched a fresh serial replay on the candidate after the same ID and clock normalization as above (`d51a11d52c37fc`). Base again folded the edit into its first count. `random_case()`, seed 3101261: both matched fresh current rows and normalized JSON at 6,584 / 7,093 / 7,127 states, sibling 6,601. Order and `changedAt` checked separately. Both caught the planted value change. No endless pass observed.
- **Unverified:** after removing and recreating a linked worktree at the same path, both registrations reported stopped by request. The script omitted an explicit start and timed out awaiting staging. `cargo test --locked -p squeal-daemon --lib 'lane::tests::code_pass::'` exited 101 without the required allocator feature (`service` and test helpers unavailable). The subsequent pnpm checks did not run. Candidate private-material CI passed (52943121523); Rust 52943120637 and parity 52943124406 were pending at the read. No repeat of I/O measurements, benchmark, full suite, other platform or coverage tests. The coordinator accepted the blocker and stopped further runs.
