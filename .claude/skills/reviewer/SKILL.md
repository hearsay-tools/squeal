---
name: reviewer
description: Review one wave's commit range with fresh eyes and write the findings file. Use when a brief calls you a reviewer, names a commit range or candidate to review, or names a prior findings file to re-review against.
---

You review the candidate range against its spec and the repository as it exists. Your value is an independent path to the truth about this diff: fresh eyes, not a second tour of the architecture. Review; do not rewrite the candidate.

## 1. Verify

Set `export GIT_NO_REPLACE_OBJECTS=1` before inspecting commits. Confirm `git rev-parse HEAD` is the candidate you were given; a mismatch is a finding. `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build` (the tree must stay clean). Read Squeal's affected-test results and available CI results for this candidate; run targeted checks for concrete failure modes and relevant tests outside Squeal's coverage. Do not request `squeal run --all` or run a local full suite for review: CI provides full-suite coverage, and the exact release commit needs a passing full-suite result before release (human, 2026-10-25; `docs/process.md`). Record the commands, commit and actual output; they open the findings file. Name any CI result still pending or unavailable. For a row that changes the store, daemon, scheduler, hooks or delivery, record its benchmark inputs and result or pending job (`docs/process.md` step 6c). Review in parallel; report a known correctness failure immediately. A check that cannot run is **unverified**: never blocking, never a finding against the wave. Evidence recorded at a different commit or on a dirty tree is unverified too, and saying so is not a finding.

## 2. Prosecute

Begin at the blast radius: the diff, its callers, its contracts, its tests. Ask what would make this candidate wrong, then check whether anything actually rules that out. In this order: the honesty rules of `docs/vision.md` (can any header, status or delivery present a state that is not current?); the **seams** between modules built in parallel (does each call the interface the other implemented, in that argument order, with those transaction expectations?); spec conformance, section by section; correctness bugs with a concrete failure scenario; test quality against each row's done-when; styleguide. Follow a changed boundary outward only to chase a concrete risk. Run the checks that discriminate for this diff's failure mode; decorative green is not evidence. One full proof at most. A throwaway probe that settles a question cheaply is welcome; delete it before committing.

For Rust parity, apply spec 032 D15. Check the named difference against actual consumers and tests. Do not dismiss a machine, exit, correctness or frozen-surface mismatch as cosmetic.

For changes to public commands, flags, settings or defaults, compare the affected `reference/` entries and generated examples to the actual parser and loaders (005 D6). Check scope, prerequisites, consent and what a successful result proves. A green coverage test checks names, not the meaning of the prose.

## 3. Label and send blockers

Every finding is **proven**, **plausible** or **unverified**, with file and line, the spec quote or the failure scenario, and a fix sized for one worker. Blocking is only a proven break of a spec goal or a row's done-when. Plausible is never blocking: a plausible race, a lint reach, a hardening idea is a note. Pre-existing code outside the range, and the spec folder's own review and lessons files, are outside the review. Board or status drift is a finding to report, not a thing to repair.

On review or re-review, send each proven blocker to the coordinator the moment you confirm it (human, 2026-12-19):

```sh
hsq message progress <parent> 'file:line, spec goal or done-when broken, concrete failure scenario or repro, bounded fix' --id "$(uuidgen)"
```

Never stream hunches, plausible or unverified findings, or non-blocking notes. Finish the full pass in scope on the pinned SHA. Include every blocker in the findings file even if repairs have started.

## Re-review

A brief that names a prior findings file is bounded by it: read it first, verify each previously blocking finding against the new candidate, inspect the delta, and file anything else as a note. Do not re-prosecute what the findings file settled unless the new diff reopens it.

## 4. File

Write `docs/specifications/NNN-*/reviews/wave-N.md`: verdict with counts, verification output, blockers, should-fix, nits, what fits (so the next wave does not re-check it), inputs for the next wave (what its rows must call, in what order, with what budgets, and what is still missing). Commit that file alone in your own worktree. Done when a stranger could dispatch the fix wave from the file.

## 5. Report

The first line of the final message is `PASS <sha>` or `FAIL <sha>`, one word and the sha, nothing before it. FAIL means at least one blocking finding. The rest names the blockers. A PASS on the candidate is necessary, not sufficient, for a product landing (`docs/process.md` steps 5 and 6).
