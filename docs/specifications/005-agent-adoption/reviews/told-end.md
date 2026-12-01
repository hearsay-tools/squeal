FAIL: B 1, S 0, N 1.

Candidate: `17f3f524f03030b1ed24855d19498b07b2789446`. Review range: **only** `060579a886..17f3f524f03030b1ed24855d19498b07b2789446` (five worker commits and the provisional bundle commit). The preceding candidates are outside this review. The provisional version is outside judgment.

## Verification

Run on the clean candidate before writing this report, Node `v26.13.0`:

```text
git fetch origin review/told-end
git checkout --detach 17f3f524f03030b1ed24855d19498b07b2789446
git rev-parse HEAD
17f3f524f03030b1ed24855d19498b07b2789446
pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Done in 211ms using pnpm v12.15.0
pnpm run lint
Checked 4754 files in 2s. No fixes applied.
Found 3 warnings.
Found 2 infos.
exit 0
pnpm run typecheck
$ tsrs --fast --noEmit
exit 0
git diff --check 060579a886..HEAD
exit 0
git status --porcelain
(empty)
```

Lint diagnostics are in unchanged files (`test/ci/endpoints.test.ts`, `test/code/gate/parts.test.ts`, `test/cli/startup-env.test.ts`, `test/e2e/spec-026-slice1-fixture.ts`). No lint errors.

Each candidate test command was a single-file invocation of `timeout 900 pnpm exec vitest run --maxWorkers=2 <file>`. All 23 files passed, 240 tests in total:

| File | Actual output: tests passed |
|---|---:|
| `test/delivery/session-rows/completeness.test.ts` | 5 |
| `test/delivery/trace-register.test.ts` | 6 |
| `test/delivery/trace-end.test.ts` | 5 |
| `test/harness/test-command-deny-resume.test.ts` | 7 |
| `test/harness/test-command-listing.test.ts` | 4 |
| `test/harness/stop-expired-registered.test.ts` | 4 |
| `test/delivery/edits-registered-again.test.ts` | 7 |
| `test/harness/uncovered-edit-repair.test.ts` | 8 |
| `test/delivery/session-rows-life.test.ts` | 86 |
| `test/delivery/session-rows-bytes-end.test.ts` | 1 |
| `test/delivery/session-rows-bytes.test.ts` | 1 |
| `test/delivery/session-rows-bytes-hooks.test.ts` | 1 |
| `test/delivery/trace-boundary.test.ts` | 6 |
| `test/delivery/trace-stop-prompt.test.ts` | 10 |
| `test/delivery/trace-idle.test.ts` | 5 |
| `test/delivery/commit-told-resume.test.ts` | 3 |
| `test/delivery/session-rows/end-walk.test.ts` | 5 |
| `test/delivery/session-rows/register-walk.test.ts` | 3 |
| `test/delivery/session-rows/tell-walk.test.ts` | 5 |
| `test/harness/test-command-deny.test.ts` | 17 |
| `test/harness/registration-owed.test.ts` | 6 |
| `test/harness/subagent-leaving.test.ts` | 6 |
| `test/harness/stop-slow-wait.test.ts` | 39 |

`squeal checks` reported `Test files now: 0`. Per the task's explicit host warning, direct runs above are the evidence; background results are unverified. No full suite, `squeal run --all`, build, eval script, benchmark or artificial load was run. CI for this provisional branch is unavailable as briefed, not a finding. Build drift is unverified because the task forbids a build. The boat.dev `@hooks` benchmark pair is pending for an addendum: no cell comparison or performance claim is made here.

Inputs: the whole `tasks/wave-36.md` and `research/told-facts.md` read with `git show origin/main:<path>`, including the amended last section's point 4; the scratch procedure in main's `tasks/wave-33.md`; candidate `tasks/005-138/notes.md`, spec D8 and status amendment. The brief's named `reviews/0.1.712.md` is absent from both this candidate and the available `origin/main`; its two stated storage rules were checked against the source (store the supplied value, count a present slot as present).

## B: blocking findings

### B1, proven: resetting a stored deny exceeds the one-read registration allowance

File: `src/core/delivery/test-command-denied.ts:29`, through `src/core/delivery/session-rows/io.ts:34-35` and `src/core/delivery/slots.ts:37-40`.

Contract: wave 36's review brief blocks an added store read outside session end and "the one read at a registration with `atStart`". Step 3 likewise says "one read of the slot at a session start, a write only when a deny is stored."

Failing scenario: a consumer is still registered and has already been denied. A `resume`, `startup` or `clear` registers that consumer with `atStart: true`. `writeRow(CLEAR)` first reads whether the slot exists, then `writeSlot` lists consumers and reads the same row again before clearing it. The permitted single read becomes two reads of `testCommandDenied` and an additional `consumers.list`. The committed registration traces have no deny stored, so their added single-read expectations do not exercise this branch. The renewed deny's text and behavior are correct; the explicit store-read constraint is not.

Proven in the scratch worktree at the candidate. A temporary single-file test used `freshStore`, `fixedStatus`, `createDelivery` and `traced`:

```ts
await delivery.register(consumer, { atStart: true });
raw.transaction(() => recordTestCommandDenied(raw, consumer, 0));
const { store, trace } = traced(raw);
await createDelivery(store, options).register(consumer, { atStart: true });
expect(trace.filter((s) => s === "meta.get testCommandDenied")).toHaveLength(1);
```

`timeout 900 node_modules/.bin/vitest run --maxWorkers=2 test/delivery/review-registration-reads.test.ts` exited 1:

```text
meta.get leaving
meta.get testCommandDenied
consumers.list
meta.get testCommandDenied
meta.set testCommandDenied
sql select known_states
AssertionError: expected [...] to have a length of 1 but got 2
Test Files 1 failed (1)
Tests 1 failed (1)
```

Fix in one repair: reset the stored deny using the one row read, without the second fetch or added consumer-list read. Keep other consumers' live slots, the presence rule for unreadable values, and the no-write path for an absent slot. Add a registration trace with a stored deny, alongside the existing absent-slot traces. Preserve all unrelated storage and clock ordering.

## S: should-fix findings

None.

## N: notes

### N1, proven: the stop-wait explanation names a deleted function

File: `src/core/slow/stop-wait.ts:38`.

Failing scenario: an agent follows the comment to find the registration-time reset at `forgetStopWait`, which this range deletes. The reset now lives in `stopWaitRow.registration.next` and `registerRows`. Replace the obsolete function reference with those owners. Documentation only; no runtime behavior was removed with this helper.

## What fits

1. **Trace delta.** The five end scenarios gain the six newly cleared rows at their list positions; the 12-hour path also clears `registeredKeys`. `trace-register` adds exactly one `meta.get testCommandDenied` in each of four `atStart: true` cases with no stored deny. The two registrations without `atStart` are unchanged. No other trace-call literal changed. End-state literals change only by the clears (`registrationOwed`, `viewMark`, and the emptied key snapshot). B1 is the uncovered present-slot branch, not an unexpected edit to those literals.

2. **Approved visible behavior.** Hook tests prove identical deny reasons after an end and restart, and after `resume`, `startup`, `clear` while still registered; `compact` stays silent. The subagent case preserves its deny during a parent's `clear`; a parent's `resume` unregisters the earlier subagent rather than re-denying an unregistered consumer. An independent scratch hook probe inserted 12-hour expiry between the first deny and resume: 1 passed, 7 copied cases skipped, identical reason and silent next command. The commit-report corner is once more after checks are added, then silent. No changed runtime text was found.

3. **Returning sessions.** The unchanged edits and uncovered-path repair pins pass. `departed` collects the told facts, calls `park`, unregisters, then allows `endRows` to clear them. `park` moves `registered` itself in its existing transaction (`registered.ts:305-314`); the parked value and its edit/uncovered fields are saved before the end walk clears the active told-fact rows. The returning own-count start, first-edit flag, gaps and uncovered paths retain their existing handling.

4. **Amended expiry contract.** `registeredRow.end` declares the reason for retaining the registration revision at 12 hours. `stop.ts:161-166` calls `readTree` before `newsText`; `no-edit.ts:67` reads registration before `stop.ts:317` re-registers. The four Stop cases prove both today's non-block and the block if the row is artificially removed. `registeredKeys` is kept beside the parked registration at unregister and forgotten at expiry. The completeness test expects precisely `registeredKeys` and `registeredLeft` after unregister, precisely `registered` after expiry. Notes and status describe these exceptions correctly.

5. **Key-snapshot reader audit.** The runtime baseline reader is `beforeEditsFor` (`before-edits.ts:163`, lazy read at line 201), reached from `attribute` (`attribution.ts:78`) through `annotate` (`attribution.ts:216`). Its delivery call is inside the transaction after the consumer guard (`delivery.ts:299`, call at line 382). Registration also reads snapshots to preserve them, after registering the consumer. There is no hook reading an expired consumer's snapshot before registration. Thus the worker's behavioral claim holds, although its shorthand "only reader" omits the registration writer's internal read.

6. **Completeness probes.** In a detached scratch worktree, linked to the installed dependencies as wave 33 describes: added a 22nd `session: true` registry entry, listed its row, and supplied a `writeRow` writer but no `end`. `timeout 900 node_modules/.bin/tsrs --fast --noEmit` exited 2 with `TS2741: Property 'end' is missing ... required in type 'SessionRow<..., "reviewProbe">'` (also missing samples for the new row). Restored those edits, then added a source writer building `${consumer.sessionId}\n${consumer.agentId}` outside the list. The one-file completeness source-scan run exited 1 at line 368 and named the new file in the unexpected reader list. Both required defenses reject their mutations. All probes and the scratch worktree were removed.

7. **Counts and deletions.** No undeclared `left` end remains; the only exclusions are the declared parks and the explicit registration-revision expiry reason. The three handwritten runtime lists remain replaced by the shared list and walks. Search finds `readSlot`/`writeSlot` calls only in `slots.ts` and `session-rows/io.ts`. Searches at the base confirm all 17 deleted helper exports have no live callers or test imports; `forgetLate`, `owesCounts`, `commitChanged` and `tellCommit` are referenced only within the removed helper chains. Similarly named payload properties remain. The four test-imported helpers (`tellRevision`, `tellLiveness`, `recordVersion`, `recordHarness`) remain. No executed behavior went with these deletions.

8. **Existing listing test.** `test-command-listing.test.ts:47-64, 78-94` retains both harnesses, the incomplete/typecheck listing fallthrough without using the deny slot, and complete-listing deny then rerun. Separating start from run preserves its original once-per-run purpose. Its old second helper call also started the session again, an incidental setup action whose outcome this row intentionally changes; explicit restart cases now cover that behavior.

9. **Each changed byte literal.** In `session-rows-bytes-end.test.ts`, step 17 is unchanged. Step 18 adds only the remaining `s2` entries for `groupTiersTold` and `viewMark` after clearing `s1`. Step 19 re-adds `s1` to `groupTiersTold`; `viewMark` changes order to `s2,s1` because the cleared entry is reinserted, with the same mark and times. Step 20 leaves only `s1` in those two rows and in `registeredKeys.slots`, retaining its original snapshot and index 0. The final coverage list gains only `groupTiersTold` and `registeredKeys`. No other byte expectation was changed; all three byte files pass.

10. **Spec and harness starts.** D8 step 4, the status line and the deny comment state the new run lifetime. Shared starts use `source !== "compact"`; Codex maps clear to startup, Antigravity supplies startup, Pi uses `!reload`, OpenCode supplies true. Boundary/prompt/Stop registration omits `atStart`. The notes' table matches these paths. `packSnapshots` extracts the previous packing loop without changing registration serialization or its store-call order. Generated bundle changes inspected match the source delta plus version replacement and local variable renaming.

## Inputs for the repair and later addendum

Repair B1 and add its present-slot trace without revisiting the reviewed earlier candidates. Re-run the deny/restart hooks, registration traces and affected byte pins one file at a time under the same test limits. Keep the amended expiry exception. The coordinator can then request a narrow re-review. CI and the boat.dev benchmark comparison remain unverified inputs for the final candidate and performance addendum, not additional findings here.

## Re-review

PASS `c89def3b35fdf365bc82393f6ab6e7c60cc2c214`: B 0, S 0, N 0 open. This supersedes the initial FAIL under the corrected contract. The original measurements and verdict above remain the record of the first review.

Scope: `17f3f524f0..c89def3b35fdf365bc82393f6ab6e7c60cc2c214`, one commit adding `test/delivery/session-rows/deny-reset-trace.test.ts`, updating the stop-wait comment, and recording the coordinator's decision in the row notes. No runtime logic or bundle changed. Read the corrected wave-36 brief and design decisions 7 and 9 from `origin/main` at `4e2cff864cdd5e5b4c22623504fd003ad1115e0c`.

### Verification at the new candidate

```text
git fetch origin review/told-end
git checkout --detach c89def3b35fdf365bc82393f6ab6e7c60cc2c214
git rev-parse HEAD
c89def3b35fdf365bc82393f6ab6e7c60cc2c214
pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Done in 53ms using pnpm v12.15.0
pnpm run lint
Checked 4755 files in 2s. No fixes applied.
Found 3 warnings.
Found 2 infos.
exit 0
pnpm run typecheck
$ tsrs --fast --noEmit
exit 0
git diff --check 17f3f524f0..HEAD
exit 0
git status --porcelain
(empty)
```

Same unchanged-file lint diagnostics as the first review. Node `v26.13.0`. Three direct single-file commands, one at a time:

| Command | Actual output |
|---|---|
| `timeout 900 pnpm exec vitest run --maxWorkers=2 test/delivery/session-rows/deny-reset-trace.test.ts` | 1 file passed; 3 tests passed |
| `timeout 900 pnpm exec vitest run --maxWorkers=2 test/delivery/trace-register.test.ts` | 1 file passed; 6 tests passed |
| `timeout 900 pnpm exec vitest run --maxWorkers=2 test/harness/test-command-deny-resume.test.ts` | 1 file passed; 7 tests passed |

All 16 tests passed at this candidate. The earlier 240-test evidence belongs to `17f3f524f0`, not a rerun here. Background affected results remain incomplete and are not used as evidence, per the task's host warning. CI, build drift and the boat.dev benchmark comparison remain unverified here; no build, benchmark, full suite or eval script was run.

### B1: closed by the corrected contract and the missing trace pin

The coordinator's correction is consistent with the existing storage design. Decision 7 preserves `writeSlot`'s rule: an ordinary slot-row write lists registered consumers, reads the row, retains live slots and writes the result. A conditional clear first checks presence, then performs that ordinary write. The previous one-read allowance omitted the write's own reads. Decision 9 and the corrected blocker sentence now explicitly allow them when a deny is stored. The code meets that contract; no product-code change is needed to close B1.

The new test's three cases pin the requested distinction exactly:

- No stored deny: one `meta.get testCommandDenied`, with the row still absent.
- Stored deny: `meta.get testCommandDenied`, `consumers.list`, `meta.get testCommandDenied`, `meta.set testCommandDenied`. The cleared consumer is no longer denied and the complete remaining row is exactly `'{"s2\\nmain":0}'`.
- Registration without `atStart`: no trace entry mentioning `testCommandDenied`, with the deny still present.

Independently checked the leaving comparison at `060579a886`, not just the current code. In a detached scratch worktree using wave 33's dependency link, a temporary `test/delivery/review-leaving-trace.test.ts` registered two consumers, marked both leaving through `markLeaving`, traced one consumer's registration, and asserted the whole step before `sql select known_states`:

```text
meta.get leaving
consumers.list
meta.get leaving
meta.set leaving
```

It also asserted the other consumer's remaining raw row as `'{"s2\\nmain":{"at":37}}'`. `timeout 900 node_modules/.bin/vitest run --maxWorkers=2 test/delivery/review-leaving-trace.test.ts` passed: 1 file, 1 test. Thus the comparison is true at the prior reviewed base. The probe and scratch worktree were removed. The original suggested repair would bypass the existing consumer-pruning write rule unless it introduced another mechanism; retaining the ordinary write is justified.

### N1 and remaining scope

N1 is fixed at `src/core/slow/stop-wait.ts:38`: the comment now names `stopWaitRow`'s registration step and `registerRows`. No other finding from the first report remains open. Its settled behavior, expiry exception, reader audit, byte checks, helper-deletion audit and completeness proofs are not reopened by this delta. The benchmark addendum and final candidate CI remain later evidence, not unresolved findings.
