# Issue 364: proof cannot recover two unusable green-side records

2026-12-06. Recommendation: attach the missing-closure recurrence to approved
`gh-266`, and include the separately verified folder-result selection failure in
its diagnosis. Rejecting foreign folder evidence is correct; refusing to schedule
replacement evidence is the actionable gap. Preserve D4.9 and D5.2's admission
rules, exact keys, and clean-checkout provenance.

## Questions and answers

| Question | Answer and evidence |
| --- | --- |
| Does a foreign folder result prevent a fresh green run? | **Verified by experiment, source 0.1.769:** `choose()` schedules zero files and returns the issue's exact refusal when a named folder reader has a stored result but none from the commit tree. The same file with no stored result is scheduled. |
| Does a missing stored closure stop proof? | **Verified by experiment, source 0.1.769:** `loadsOf()` returns null for an absent closure or a foreign closure whose writer now has another key; `decide()` reports `closure not stored`. **Read in source code, same version:** `daemonListing()` exposes that file without an `at.key`, and `prove()` removes it before admission, so it requests neither side for it. |
| Did #282 already fix these? | **Read in source code, 0.1.769:** row 023-108, released in **0.1.761**, admits tracked folder listings and asks for a replacement green result. The daemon selection still refuses the foreign result. Missing closure was explicitly outside that row. |
| Was the reported Squawk command replayed? | **Not reproduced end to end:** this bounded investigation uses synthetic source-function inputs, not the reporter's commits, store, runners, or daemon. It proves both local decision paths, not how the original store reached them. |

## Evidence

**Read in source code, 0.1.769 at `d5e0b7c0ba37aa07055a536b2f5149b1fc0136ec`.**
`src/cli/proof-green.ts` marks `not comparable / own only` as pending, then
`askGreen()` sends the named path to the commit daemon. However,
`src/core/daemon/at-asks.ts` `choose()` first puts every existing result in
`stored`, outside its `first`/`rest` run lists. `storedRefusals()` then refuses
folder readers lacking a commit-tree result, with:

```text
needs src/runners/: its stored result ran in another worktree, whose listing of it is not recorded
```

Nothing moves that refused file back into a run list. `runGreen()` reads the
daemon's refusal through `daemonWaitedFacts()` and `decide()`, producing unknown
green evidence. This differs from #282's old pre-ask `needs <folder>/` rejection:
the new caller can ask successfully and the daemon can still queue zero files.
The probe supplies an empty `needs` map, so this is not an untracked-path failure.

**Read in source code, 0.1.769.** `src/core/commit-side/daemon-store.ts` stores
closures by test file, and `loadsOf()` accepts a foreign writer's closure only
when that writer's current key matches the requested key. A current working-tree
pass does not establish this condition for the commit daemon. `daemonListing()`
marks a missing closure in `closureNotStored` and puts a `notDetermined` value in
`at`. In `src/cli/proof.ts`, `prove()` admits only entries with `at.key`; when
none remain it returns without choosing a case or running either side. An
explicit `--case source` does not bypass this filter. `wokenListing()` in
`proof-green-steps.ts` does not wake a daemon whose listing is already complete.

**Inferred from that source and the issue:** branch switching can make a foreign
closure's writer have a different current key, matching one sufficient cause
of the message. The report does not include store rows, so this is not a proven
cause of its second invocation. Missing row, overwritten closure, and key drift
remain to be distinguished against a real affected store.

**Read in issue evidence:** #266 already records the same zero-run closure
failure through 0.1.744, including after a working-tree pass. Its comments report
successful conditioned runs using `--env`, which bypass the commit-daemon green
path. That workaround was not run here; it changes proof conditions and should
not be described as unconditioned commit evidence. #364 reports CLI 0.1.767 and
Antigravity plugin 0.1.759. The relevant six source files have no diff between
tag `squeal--v0.1.767` and this checkout.

## Commands and actual results

Prerequisites read: process, vision, styleguide, board, spec 023 D4/D5/D7 and
status, researcher and pinned Squeal 0.1.768 skills, shared-notes rules.
No product changes, daemon launches, install, test suite, or benchmark was run.
This is a small local source probe; no heavy or isolation-dependent work required
boat.dev.

```sh
gh issue view 364 --repo hearsay-tools/squeal --json title,body,comments,url,state
gh issue view 266 --repo hearsay-tools/squeal --json title,body,comments
git rev-parse HEAD
node --version
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
```

Both issue reads succeeded. HEAD was the SHA above, package version 0.1.769,
Node `v26.13.0`. Initial observed load was `0.39 0.25 0.37`, with 16 CPUs;
immediately before the probe it was `0.13 0.21 0.35`, also 16 CPUs.
`~/.codex/plugins/data/squeal-hearsay/bin/squeal checks` reported launcher 0.1.768, zero currently listed test files, and
coverage off. It did not supply test evidence for this probe.

```sh
pnpm exec tsx docs/specifications/023-results-at-commit/research/probes/issue-364/probe.mjs
git diff squeal--v0.1.767..HEAD -- src/cli/proof.ts src/cli/proof-green.ts src/cli/proof-green-steps.ts src/core/daemon/at-asks.ts src/core/commit-side/daemon-store.ts src/core/commit-side/side.ts
```

The final probe exited 0 in about 0.24 seconds. Its JSON output summarized:

```text
foreign stored folder result: scheduled 0; refused needs src/runners/: its stored result ran in another worktree, whose listing of it is not recorded
no stored folder result: scheduled 1; refused []
own stored folder result: scheduled 0; refused []
missing closure: loads null; decision not determined / closure not stored
closure writer now has another key: loads null
```

The diff command exited 0 with no output. An initial probe attempt exited 1
after the three folder cases because its synthetic store lacked
`knownStates.list`, required by `daemonListing()`'s header read. The final probe
uses `loadsOf()` and `decide()` directly; the `daemonListing()`/`prove()` wiring
above is source evidence, not an experiment. No product failure is claimed from
that incomplete fixture.

Probe: [`probes/issue-364/`](probes/issue-364/).
Sources: [#364](https://github.com/hearsay-tools/squeal/issues/364),
[#266 and its comments](https://github.com/hearsay-tools/squeal/issues/266),
[`issue-282.md`](issue-282.md), [`spec.md`](../spec.md),
[`status.md`](../status.md), and the source paths named above. Existing test
source `test/cli/commit-side-pins-proof.test.ts` W16 and
`commit-side-pins-proof-run.test.ts` W12 pins the unknown messages; those tests
were read, not run.
