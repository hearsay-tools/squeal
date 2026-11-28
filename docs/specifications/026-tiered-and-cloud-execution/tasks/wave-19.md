# Spec 026 Wave 19: Slice 1 proof and review (row `026-48`, review of `cand/0.1.670`)

Candidate `cand/0.1.670` at `d99ce8e5b` holds rows 026-44 to 026-47 (waves 17 and 18) on `main` `0885bd20a`. The e2e worker and the reviewer run in parallel; the e2e commits join the candidate after, with a narrow re-review.

## W5: row `026-48`, Slice 1 end-to-end tests. Shape: **finish**. Use /worker.

**Outcome.** The seven Slice 1 cases pass through the shipped daemon code with the mock Agent37 API and fake ssh, with no real cloud, HOME or credentials.

Read spec 026 Part 3 (D14 to D17) and the existing `test/e2e/spec-026-remote.test.ts` and `test/e2e/spec-026-remote-fixture.ts`, `test/runner-host/remote/providers/agent37-api-mock.ts`, `test/runner-host/remote/share-fixture.ts`. Put the cases in a new `test/e2e/spec-026-slice1.test.ts` (and a fixture file if needed):
1. Fresh worktree, agent37 lane: after start, 0 API calls, 0 runner hosts, status `tests not listed: remote dormant` (text and `remoteState`).
2. `docs/foo.md` edit, `squeal status`, Stop with nothing owed, `squeal code --base`: still 0 API calls; then a `src/*.ts` edit wakes and one machine is created.
3. Worktree A then B of one repository on one machine: a file A's test wrote under the tree and a `coverage/` dir are gone before B lists; B's run is proven (026-38), one tree directory, no second POST.
4. Three worktrees exit with `keep: 1`: 2 DELETEs at exit, 1 kept `detached`; with `keep: 0`, 3 DELETEs.
5. Idle sleep (short `idleSleepMinutes`) releases A's lease; B claims that machine; A's next edit claims or creates another; A's stored results unchanged.
6. A lease record of another scope with a fresh `leaseSeenAt` is never claimed; after 10 min (fake clock or rewritten record) it is.
7. An old `remote.json` with `deleteUnusedHours` and a static `ssh` lane: unchanged behaviour (ssh connects at start).

**Owns:** only new files under `test/e2e/`. A product defect found: stop, report it with the failing test, do not fix product code. Do not edit `docs/`, do not build. Direct vitest runs with explicit paths under `timeout 600`.

## R1: review of `cand/0.1.670`. Use /reviewer.

Pinned to `d99ce8e5b0c95d0c11a5df26a7f079ad8b126c06`; range `0885bd20a..d99ce8e5b`. Spec 026 Part 3 (D14 to D17), D12.5, and the 2026-11-28 status entries (accepted deviations). Focus: (1) dormancy never starts a provider call or runner host before owed work, and never stays dormant when work is owed (wake hint errs toward waking; snapshot vs wait on the wire, older CLIs); (2) lease exclusion under the registry lock: two claimants, foreign scope, expiry, a daemon whose lease was taken; the keep cap never evicts a leased or live machine; old records; (3) exit eviction bounded and never blocking exit; `deleting` finished by prune; (4) switch cleanup deletes nothing it must keep (`.git`, `node_modules`, a running host's run dir) and reinstalls when it deleted; (5) `ssh` and old `remote.json` unchanged. Write `reviews/0.1.670.md`.
