# Issue 319: remaining CI flakes and fixed sleeps

Researcher, 2026-11-28. Documentation-only triage of [#319](https://github.com/hearsay-tools/squeal/issues/319). Examined Squeal **0.1.668**, commit `3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee`. No tests ran and no product files changed.

**Verdict:** source patterns confirmed; intermittent CI failure **not reproduced, because** a representative shard-load reproduction and the requested two-week observation cannot be established by this bounded source probe. Existing wave-132 research already supplies targeted reproduction evidence. Host load at intake to this probe was **2.45 / 16 CPUs**, below the user's skip threshold. The source-only probe's later load reading is preserved with its output; load did not cause the decision to avoid a CI replay.

## Answers

| Question | Answer and evidence tag |
| --- | --- |
| Does it fit? | **Inferred:** yes. Fewer false failures and readiness races improve trustworthy feedback and reduce noise under the vision's decision filter. |
| Who owns it? | **Read in source code:** spec 011, Testing, owns the existing flake repair rows and census. Spec 010 D5 owns the shard exclusion; D4/D7 cover push/nightly coverage. A new sleep guard is proposed repository test policy, not an already approved spec change. |
| Are the two cited sleeps present? | **Read in source code:** yes, but both are inside fixture source strings. `run-all-verdict-daemon.test.ts:23` creates a 5,000 ms held fixture so a 1,000 ms wait has no verdict. `warmup.test.ts:41` creates a 3,000 ms held fixture so warmup prints progress. Their presence alone does not prove a readiness race; a blanket guard needs an explicit fixture policy or allowlist. |
| Is the special shard exclusion present? | **Read in source code:** `.github/workflows/ci.yml:45` excludes `test/harness/opencode-dispose.test.ts`; lines 111 and 244 run it separately. This matches spec 010 D5. Its barrier's determinism was not tested here. |
| Are all seven rows new work? | **Read in source code:** no. `origin/main:docs/board.md` already has approved/planned or running rows 011-436 through 011-442, coordinator 96504e70. This issue overlaps all seven; it must not authorize or dispatch them a second time. |
| Is the issue's test-only premise sufficient? | **Read in source code:** no. `ci-flake-remaining.md` reports product defects for 011-439 (late status answer/orphaned lease) and 011-440 (opening a code store during creation), plus adapter policy for 011-442. Keep those existing owners and human decisions. |
| Do the census figures describe this version? | **Read in source code:** they describe the historical census at `5fca81f09`, not a fresh 0.1.668 measurement. The claimed 142 sleeps in 99 files was not independently recounted here; regex matches need classification of fixture strings and intentional timing tests. |

## Commands and preserved evidence

The exact read-only probe commands, exit codes and output are in [probes/issue-319/source-output.txt](probes/issue-319/source-output.txt). The [probe README](probes/issue-319/README.md) marks it throwaway. Commands: `git rev-parse HEAD`; package version read with `node -p`; `cat /proc/loadavg`; `getconf _NPROCESSORS_ONLN`; `rg -n -C 3 'setTimeout' test/cli/run-all-verdict-daemon.test.ts test/cli/warmup.test.ts`; and `rg -n 'opencode-dispose|exclude' .github/workflows/ci.yml`.

Other sources read: `gh issue view 319 --repo hearsay-tools/squeal --json title,body,url`; `git show origin/main:docs/board.md`; `spec.md` Testing; `../010-ci-cost/spec.md` D5; [ci-flake-census.md](ci-flake-census.md); [ci-flake-remaining.md](ci-flake-remaining.md). Prior experiment results remain attributed to those reports, not this probe.

## Recommendation and decision

Keep the seven existing rows as the implementation owners. Ask the human whether to approve the additional sleep inventory/replacement and ratchet (with an explicit fixture/debounce allowlist), a deterministic disposal barrier or shard reintegration under spec 010, and the two-week no-rerun observation criterion. This triage grants no implementation approval and changes no existing hold. No new live failure, clean-suite result or two-week reliability result is claimed.

## Duplicate check

**Read in source code / GitHub issue metadata:** `git show origin/main:docs/board.md` searched for `#319`, flake/sleep symptoms, the named files and rows 011-436 through 011-442. No prior #319 row exists. The seven repairs overlap approved wave 132. `gh issue list --repo hearsay-tools/squeal --state open --limit 200 --json number,title,labels` checked all returned open issues, including `triaged`: no exact issue duplicate found. #178 concerns export of crashed shard results, not test timing; #322 proposes fast/e2e suite separation, related CI scope rather than this repair. No duplicate issue was closed.
