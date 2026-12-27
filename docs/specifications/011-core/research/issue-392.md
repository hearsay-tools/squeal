# Issue 392 reproduction

## Verdict

**Not reproduced, because the host load average (29.86) exceeded the CPU count (16), so the required live reproduction was skipped.** This is a triage evidence report, not a product change.

## Question and evidence

| Question | Answer | Evidence tag |
| --- | --- | --- |
| Does repeated `.git` input reading leave a test `unknown` without naming the unverified input? | Not determined by a live run; reproduction was skipped under the load guard. | inferred from triage rule |
| What version was reported? | Squeal `0.2.0-beta.232` (CLI and daemon), from issue #392. | read in issue |
| What symptom and diagnostic are reported? | In a Linux linked worktree, repeated reads of `.git` leave route-parity `unknown`; `why` says `3 runs in a row read paths no earlier run had read (.git); …`, while named status says `no reason was kept`. The report says the stored observation predates the clean current head. | read in issue |
| Which core rules are implicated? | Spec 011's status rule requires an unknown file to retain its reason and use `no reason was kept` only when the store truly has no reason (spec.md, “What status and the named line say about each file”). Runtime evidence has a dedicated `.git` handling path in `src/runners/ci-runtime/evidence.cjs` (`gitKindOf`, `.git` evidence). | read in source/spec |

## Reproduction guard

Commands run in the worktree:

```text
$ uptime
00:33:55 up 6 days, 14:24, 5 users, load average: 29.86, 21.68, 15.91
$ nproc
16
```

Because the one-minute load (29.86) was above the CPU count (16), no daemon start, test run, or probe was launched. Therefore there is no reproduction output to compare and no claim that current code still exhibits the issue.

## Recommendation

Treat this as a duplicate of the existing board row `032-1021`, which already tracks issue #392 and the same linked-worktree `.git` unknown symptom. If the human keeps the issue open, the done-when should require the diagnostic to identify the unverified input/operation while continuing to refuse unverified reads, with provenance separated from stale observations.

## Sources

- GitHub issue #392: https://github.com/hearsay-tools/squeal/issues/392
- `docs/specifications/011-core/spec.md`, section “What status and the named line say about each file” (status reason retention and `no reason was kept` semantics).
- `src/runners/ci-runtime/evidence.cjs`, `gitKindOf` and `.git` evidence handling.
- `docs/board/active/032-rust-core.md`, row `032-1021` on `origin/main` (existing issue #392 duplicate row).
