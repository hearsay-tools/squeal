# Row 029-10 notes: SSH wait timing tests on a virtual clock

## Summary

Converted the four timing-sensitive tests in `test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts` to run `waitForSsh` on a test-controlled virtual clock while still executing the real `sshRun` against the fake `ssh` subprocess:

- `vi.mock` wraps `src/core/runner-host/remote/ssh.js` so `sshRun` runs `actual.sshRun` and then invokes a per-test `afterProbe(result, options)` hook.
- `vi.mock` wraps `src/core/runner-host/remote/providers/bootstrap/timing.js` so `pause` calls a per-test `pauseHook` that defaults to `actual.pause`.
- `useVirtualClock` spies on `Date.now()`, advances the virtual clock by `probeCostMs` after each normal probe (or by `options.deadlineMs` when `result.failure` starts with `"no answer within"`), and advances it by `ms` on each `pause`. `afterEach` clears both hooks and calls `vi.restoreAllMocks()`.

No product defect was found in `src/core/runner-host/remote/providers/bootstrap/ssh-ready.ts`: when attempt 1 finishes with `remaining > 0`, `sleepMs = Math.min(wait, Math.floor(remaining / 2))` always leaves `remaining - sleepMs >= Math.ceil(remaining / 2) >= 1` for attempt 2. The CI failures came from subprocess startup stalling past the old 350 ms and 600 ms real-clock deadlines.

## Converted tests and real kill windows (`left`)

1. **"rejects naming the destination and ssh's last error once the deadline passed"**
   - `deadlineMs: 60_000`, `pauseMs: 5_000`, `maxPauseMs: 10_000`, `probeCostMs: 15_000`.
   - Probes run with `left` = 60 s, 40 s, 15 s (all >= 5 s).
   - Tightened assertions: exact `(3 attempts)` in the error message, virtual elapsed `=== 60_000`, `m.fake.argv()` length `=== 3`.
2. **"observes readiness late in a deadline shorter than the first pause (review 0.1.698 B3)"**
   - `deadlineMs: 30_000`, `pauseMs: 50_000` (first pause > deadline), `probeCostMs: 2_000`.
   - Attempt 1 runs with `left` = 30 s, advancing to 2 s; clamped first pause is 14 s -> 16 s, crossing 10 s inside the first pause to write `m.up`; attempt 2 runs with `left` = 14 s (both >= 5 s) and succeeds at virtual time 18 s.
   - Tightened assertions: virtual `Date.now() < 30_000` and `m.fake.argv()` length `=== 2`.
3. **"consumes its full budget instead of rejecting early when the first pause exceeds deadlineMs (review 0.1.698 B3)"**
   - `deadlineMs: 36_000`, `pauseMs: 50_000` (first pause > deadline), `probeCostMs: 12_000`.
   - Attempt 1 runs with `left` = 36 s -> 12 s; clamped first pause is 12 s -> 24 s; attempt 2 runs with `left` = 12 s (both >= 5 s) -> 36 s and rejects.
   - Assertions: virtual elapsed `>= 36_000` and `m.fake.argv()` length `=== 2`.
4. **"preserves the last real SSH error when a later probe times out at the deadline (review 0.1.698-r2 B3)"**
   - `deadlineMs: 10_000`, `pauseMs: 200`, `probeCostMs: 9_600`; hanging stub uses `exec sleep 30` (so `SIGKILL` kills `sleep` directly without leaving a background `sleep` process).
   - Attempt 1 runs with `left` = 10 s (>= 5 s) and returns the refusal diagnostic -> 9.6 s + 200 ms pause -> 9.8 s; attempt 2 runs with a deliberate 200 ms kill window (<= 1 s against `sleep 30`), times out (`no answer within 200 ms`), and advances the virtual clock by `options.deadlineMs` (200 ms) to 10 s.
   - Assertions: virtual elapsed `>= 10_000`, `clock.timedOut` length `=== 1`, error contains `(2 attempts)` and `"Connection refused: last real diagnostic"`, and does not contain `"no answer within"`.

## Tests kept on real time

- **"retries until SSH answers, with ConnectTimeout=5 before the target's own flags"**: `machine(2)` deterministically refuses 2 invocations and succeeds on the 3rd by counter file, not elapsed time. Its `deadlineMs` is 20 s with 10 ms / 20 ms pauses, so host load does not decide the attempt count, and keeping it on real time continues to exercise `actual.pause`.
- **"rejects with the signal's reason at once when it aborts during a pause"**: its purpose is verifying that the real `pause(30_000, signal)` rejects promptly (`< 5_000` ms) when `AbortController.abort` fires. Its `deadlineMs` is 60 s and no attempt count depends on wall-clock time.

## Verification

### 1. Default Node (`v26.13.0`) and floor Node (`v22.19.0`)

Command (default Node `v26.13.0`):

```text
timeout 300 pnpm exec vitest run test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts test/runner-host/remote/providers/bootstrap-ssh-ready-deadline.test.ts --maxWorkers=2
```

Result:

```text
 ✓ |isolated| test/runner-host/remote/providers/bootstrap-ssh-ready-deadline.test.ts (3 tests) 10ms
 ✓ |isolated| test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts (6 tests) 1256ms
 Test Files  2 passed (2)
      Tests  9 passed (9)
```

Command (Node `v22.19.0`):

```text
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 300 pnpm exec vitest run test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts test/runner-host/remote/providers/bootstrap-ssh-ready-deadline.test.ts --maxWorkers=2
```

Result:

```text
 ✓ |isolated| test/runner-host/remote/providers/bootstrap-ssh-ready-deadline.test.ts (3 tests) 9ms
 ✓ |isolated| test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts (6 tests) 664ms
 Test Files  2 passed (2)
      Tests  9 passed (9)
```

### 2. B3 proof (clamp reverted, then restored)

With `const sleepMs = Math.min(wait, Math.floor(remaining / 2));` temporarily replaced by `const sleepMs = wait;` in `src/core/runner-host/remote/providers/bootstrap/ssh-ready.ts`:

```text
$ timeout 300 pnpm exec vitest run test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts --maxWorkers=2
 ❯ |isolated| test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts (6 tests | 2 failed) 768ms
   ❯ waitForSsh (spec 029 D2.2) (6)
     ✓ retries until SSH answers, with ConnectTimeout=5 before the target's own flags 207ms
     ✓ rejects naming the destination and ssh's last error once the deadline passed 171ms
     × observes readiness late in a deadline shorter than the first pause (review 0.1.698 B3) 57ms
     × consumes its full budget instead of rejecting early when the first pause exceeds deadlineMs (review 0.1.698 B3) 59ms
     ✓ preserves the last real SSH error when a later probe times out at the deadline (review 0.1.698-r2 B3) 207ms
     ✓ rejects with the signal's reason at once when it aborts during a pause 64ms

 FAIL  |isolated| test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts > waitForSsh (spec 029 D2.2) > observes readiness late in a deadline shorter than the first pause (review 0.1.698 B3)
Error: SSH to user@guest did not answer within 30000 ms (1 attempts): ssh: connect to host guest port 22: Connection refused
 ❯ expired src/core/runner-host/remote/providers/bootstrap/ssh-ready.ts:41:5
 ❯ waitForSsh src/core/runner-host/remote/providers/bootstrap/ssh-ready.ts:50:41
 ❯ test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts:181:5

 FAIL  |isolated| test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts > waitForSsh (spec 029 D2.2) > consumes its full budget instead of rejecting early when the first pause exceeds deadlineMs (review 0.1.698 B3)
AssertionError: expected [ [ '-T', '-o', …(7) ] ] to have a length of 2 but got 1

- Expected
+ Received

- 2
+ 1

 ❯ test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts:196:27

 Test Files  1 failed (1)
      Tests  2 failed | 4 passed (6)
```

After restoring `src/core/runner-host/remote/providers/bootstrap/ssh-ready.ts` (`git diff src` empty):

```text
$ git checkout -- src/core/runner-host/remote/providers/bootstrap/ssh-ready.ts && test -z "$(git diff src)" && echo "git diff src: EMPTY" && timeout 300 pnpm exec vitest run test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts --maxWorkers=2
git diff src: EMPTY
 ✓ |isolated| test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts (6 tests) 867ms
   ✓ waitForSsh (spec 029 D2.2) (6)
     ✓ retries until SSH answers, with ConnectTimeout=5 before the target's own flags 200ms
     ✓ rejects naming the destination and ssh's last error once the deadline passed 169ms
     ✓ observes readiness late in a deadline shorter than the first pause (review 0.1.698 B3) 114ms
     ✓ consumes its full budget instead of rejecting early when the first pause exceeds deadlineMs (review 0.1.698 B3) 112ms
     ✓ preserves the last real SSH error when a later probe times out at the deadline (review 0.1.698-r2 B3) 207ms
     ✓ rejects with the signal's reason at once when it aborts during a pause 63ms

 Test Files  1 passed (1)
      Tests  6 passed (6)
```

### 3. 20 runs in a row

```text
pass=0; fail=0; for i in $(seq 20); do if timeout 300 pnpm exec vitest run test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts --maxWorkers=2 >/dev/null 2>&1; then pass=$((pass + 1)); else fail=$((fail + 1)); echo "FAIL $i"; fi; done; echo "SUMMARY: $pass/20 passed, $fail failed"
SUMMARY: 20/20 passed, 0 failed
```

### 4. Lint, typecheck, and Squeal status

- `pnpm exec biome check test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts`: `Checked 1 file in 13ms. No fixes applied.` (exit 0)
- `pnpm run typecheck`: `$ tsrs --fast --noEmit` (exit 0)
- `squeal status --wait 60000 test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts`:
  - `Revision: 2 · 3f39a8cf + 2, dirty`
  - `Selected: test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts`
  - `Named test files at revision 2: no known failures; 1 test file, each with a current result, after 12.4 s.`
