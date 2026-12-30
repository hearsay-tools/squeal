FAIL d48333f652f987316a8c7f749b3da878508e2514

# 032-1170: second review of Rust as the default

2026-12-30, @6524.216. `1574c2349f..d48333f652`, first review `fe9a5fd521`. **1 proven blocker, 4 notes.**

## Unverified

No live sessions or installations. Real installed hook commands, synthetic payloads, private homes and loopback packages only. No forced PID reuse, second UID, container, distinct installation in another clone or interruption exactly during a waiter write. No Intel Mac or Linux arm64 here.
Squeal revision 1: test files not listed, remote refused differing installed dependencies. No local builds or tests per brief. Exact-head `gh run list --commit` showed only Private material (52754716011, success), not full CI. No paired 6c hook benchmark supplied for `ace84ed8f3..d48333f652`.

## Verification, GitHub only

- `GIT_NO_REPLACE_OBJECTS=1`, fetched the branch, switched from the prepared base, `git rev-parse HEAD` as above, clean. Only task notes after `d6aecb0618`.
- 52756125853 (`f852bdd5ee`): `python3 -u scripts/r1170/routes.py work-waiters kill-pending kill-fg-int kill-fg-term uninstall`. All five green on Linux x64 and macOS arm64. Both probe runs stamp 0.2.0 from the reviewed sources and use 52740922887's binaries (no Rust delta).
- 52757359323 checked out the exact SHA: `pnpm install --frozen-lockfile`, `pnpm run lint` (7 warnings, 2 infos), `pnpm run typecheck`, `pnpm exec vitest run` on `stable-rust{,-install}`, `install-sh-{waiters,uninstall}` (4 files, 23 passed), `pnpm run build`, `git status --porcelain` empty.
- 52757765328 (`f08d37d497`, `probe/review-1170-default-2-6524-216-short`): both systems red on `reader` and `recovery`, green on `waiting keep refused reason offline`. Read raw hook texts, process exits, state and lock lists.
- Author's 52749083693 raw logs: prior installer and entry from `1574c2349f` with new tests: 8 failed, 9 passed (the no-lock refusal already passed). Repaired: 275 passed, 30 skipped on Node 26, 23 passed on 22.19. Probe lint red, not candidate lint. `three` ended three waiters (-15), then all four sessions woke on the next slow failure (2). 52752603946: both next starts named the still-running test group and succeeded on retry.

## Blocker: the installer signals an unrelated reader (proven)

`install.sh:1807,1842-1862,1897-1899,1941-1942`. Breaks the no-foreign-signal rule and contradicts `tasks/032-1170.md:21`.

- `reader` (`routes.py:240`): beside attended 0.1.812, start `node --no-warnings inspect.cjs <existing waiter sqlite> <old plugin>/dist/waiter.mjs`. The script opens both data files read-only, writes a ready marker and waits. It neither executes the plugin nor takes a lock. Refresh, then SessionStart.
- Linux PID 3807 and Mac PID 4029 both exited **-15** before fixture cleanup. The switch succeeded. No PID reuse, race or modified plugin needed.
- Linux falls back to searching the command line on the unhandled option. Darwin searches joined arguments. The last argument matches. An open pathname is not a held lock. Repeating stat on the installed file proves nothing about what the process runs.
- Fix: separate broad refusal evidence from signal authority. Require the exact shipped Node invocation and proof this process owns the corresponding exclusive lock. Refuse when ambiguous. Add the read-only inspector to `install-sh-waiters.test.ts`; its existing unrelated process never names the entry.

## Notes

1. **Proven, recovery across first registration.** `rust/crates/squeal-daemon/src/consumers/departure.rs:25-34,93-96` deletes legacy views. In `recovery`, Claude and Codex both got `PASS -> FAIL` at revision 1. A new session switched, saw the failure, then got `FAIL -> PASS` at revision 2. `status --wait 20000 a.test.mjs` returned 0, current. Neither old session got the recovery on return or subsequent tools.
   All four first prompts (two harnesses, two systems) said `registered at revision 2`, `Known failures: 1 (1 test); all 2 test files are current`, naming only the unrelated `OLDFAIL`. No false failure. The coordinator classifies this one-time correct snapshot as a note. Document the missed transition or carry confirmed owed recoveries across retirement. Do not call `recovery` green.
2. **Proven, registration wording.** `tasks/032-1170.md:23` says repeats are marked stale. Not always: 52749083693 Mac `work` repeated X's failure as known, workspace not confirmed; a revalidated failure can also be current. Registration, not a new transition, is clear. Allow one such snapshot, but test its contents and provenance, not just its heading.
3. **Proven, outcome scope.** `src/harness/native-install.ts:76-117,180-185` and `native.ts:154-166`. `reason` rejected a different version but displayed a same-version record dated `at:1`. A 404 stores the raw curl command including absolute temporary path and source URL and passes it into hook context. A loaded-process refusal can include home and working paths (`install.sh:1913-1918`). Use bounded reason codes and installation identity, not arbitrary stderr. Keep detail local. Two simultaneous starts succeeded and cleared the record. One prompt notice per failed attempt in the test, not deduplication across failed attempts.
4. **Plausible, identity races.** `install.sh:1203-1218,1872,1941-1942` filters by user and rejects recognized containers, but treats matching mounts/paths as local. Matching plugin trees span clones, with no check that a lock belongs to a switching root. A PID can change between final proof and numeric signal. Prefer a process-bound signal where available. 0.1.812 releases the waiter lock before output (`src/harness/shared/waiter.ts:57-60`, `claude-code/main.ts:41-45`); the second check normally excludes a writer. The one-second pause is not a delivery guarantee. No loss at that precise boundary demonstrated.

## What fits and what to check next

- `work-waiters`: both switched in 4.8 s. A, X and N each heard the new failure once, recovery once. One Rust owner held both worktree locks. `one_owner` only waits on an empty sample, never past a wrong or duplicate owner. Reasonable startup allowance, not proof of no transient overlap.
- Deliberate fault `refused`: fail the rename to `current` after both waiters exited -15. Selection restored, injected reason on one prompt only. After prompts and tool calls both old Claude sessions and Codex heard the next failure once.
- `kill-pending` left a real journal, then SessionStart repaired it. Foreground INT and TERM left 0.2.0 active, no journal. `offline` killed repair again just before journal removal. Two simultaneous offline commands cleared it, then both exited 1 with missing-package advice. Online status installed 0.2.0 and said no daemon yet. Not proof of validation.
- `uninstall` removed both installer-owned plugins. `keep` preserved a preinstalled Claude plugin, unrelated plugin setting and theme, removed Codex (`not installed`).
- `waiting`: only TS handoff/start constructs `--await-lock` (`src/harness/shared/ensure.ts:260`, `src/cli/start.ts:291`), using its own CLI. Native startup uses `--serve-live-inherited`. No ordinary refreshed path found spawning those waiters. Two manual 6000 ms waiters reproduced `native daemon PID changed` on rollback. Status still worked, one Rust owner, no pending switch. Both exited 0. Retrying offline succeeded, 0.1.812 pinned, same six runs, integrity ok before and after.
- Next: run `reader` first on both systems, then focused waiter tests and `work-waiters` with real 0.1.812. Require a live inspector, no signal on uncertainty and a successful switch with only genuine idle waiters.

## Third look

PASS e4427ff82a641248adde231f105d0273778ddbf0. Delta from `d48333f652` only. **Reader blocker cleared, no new blocker.** Earlier notes stand.

- GitHub only, same platforms, isolated homes and 0.2.0 stamp as above. Fetched head matched. `git diff --check` clean. Exact-head CI listed only Private material (52764868572, passed), not a full suite. No Rust or hook changes.
- First: 52765285117 (`028ee1fc9b`), unchanged `python3 -u scripts/r1170/routes.py reader`. Linux 3794 and Mac 4512: `exit None`, `current: None`, `pending: False`. Previously both exited -15.
- 52765945656 checked out the exact head. `pnpm install --frozen-lockfile`, `pnpm run lint` (7 warnings, 2 infos), `pnpm run typecheck`, `pnpm exec vitest run test/cli/install-sh-{waiters,loaded-writers}.test.ts` (11 passed), `pnpm run build`, empty `git status --porcelain`.
- 52766509176 (`7e6a978d24`), `mixed`: each installer refused and named all six ambiguous PIDs. Both shipped commands waiting on stdin, inherited descriptor with the parent's exclusive range lock, shared SQLite read, exclusive transaction on another file and extra arguments (spaces, newline, leading dash). All seven survived including the exclusive control. `USER` and `LOGNAME` varied, not the account.
- `others`, Mac 52766509176 and Linux 52767354042 (`27285304f8`): two clones, three worktrees, three registered 0.1.812 waiters. Two plain and one proxy preload in `-other repo`, all exited -15. One Rust owner observed, then offline `squeal update --rollback --yes` returned 0, 0.1.812 pinned, no journal, TS owner after start. First Linux sample in 52766509176 was red: C had delivered its baseline (2) before sampling. The repeat rearms on Stop if needed.
- `space`, 52767354042: plugin directory `my config`. Both refused with the starting waiter's PID while it waited for input. Neither that process nor the registered waiter ended. After stdin closed, retry installed 0.2.0 and ended the registered waiter (-15).
- `missing`, Mac, simulated in installer copies. Without Perl anywhere, 52766509176 failed safely at the earlier `flock` fallback (`install.sh:1605-1608`, ENOENT, not the expected waiter PID). Removing only the `F_GETLK` helper in 52767354042 yielded a refusal naming both waiters. Tracked PID 4106 stayed alive. Neither left a journal.

**Proven note, outside normal use.** `names`, 52766509176: literal newline in `CLAUDE_CONFIG_DIR`. Linux refused. Mac `ps` rendered `\012`, so pre-existing `install.sh:1786,1913` missed the unregistered waiter waiting on stdin. Switch succeeded with PID 20095 alive. No old write shown. Refuse unrepresentable paths before switching or use raw arguments for detection.

**Unverified:** forced PID reuse. `install.sh:1846-1882,1960-1961` repeats the ownership and identity check, but the numeric signal remains separate. Darwin compares joined strings, not argument boundaries. No foreign signal observed. No full-suite or local test claim.
