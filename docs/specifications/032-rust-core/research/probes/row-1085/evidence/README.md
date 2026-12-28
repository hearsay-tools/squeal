# Preserved independent review evidence

Candidate `12050b65096445345895676b3bbb86b85f2354ce`, base
`859935cb75fd36b294e4153f161913445164bf83`. Both release binaries were built
identically in run 52264108361. Every retained artifact has the same source
hash and binary digest for its version; `receipts.json` preserves those values,
the artifact IDs and ZIP digests.

- `A.json`: 200 completed rounds per version, including base replacements
  120 through 124 from 52271048320. The original run is 52267353822. Its base
  shard 24 hit the job limit and supplied no artifact. The two red head jobs
  remain included, with their six raw mismatches.
- `BD.json`: 40 crash rounds per version from 52269154233 and five six-worktree
  idle rounds per version from 52270061838.
- `long.json`: one 170-second control per version for variants 6, 10, 12 and 13,
  from 52270092452.
- `rest.json`: runner-host closure and the single-hook calibration from
  52266540212, including all recorded result origins.
- `mutations.json`: six named controls and assertion failures, with excerpts
  and their run IDs. Empty selections, compilation failures and timeouts did
  not count as kills.
- `hook-samples.json`: generated hook packets, local failure witnesses,
  registration snapshots and recovery messages. These are product probe
  responses, not agent conversations.
- `verification.json`: exact-head lint, typecheck, build and clean-tree result.

The compact recounts stream the raw `observations.jsonl` files from GitHub
artifacts. Recount runs are 52271053107 (A), 52271162392 (B/D), and 52271898900
(long controls and base replacements). Raw full status packets, plain Vitest
JSON and run origins remain in those source artifacts. Each round records its
source run and artifact name here.

The A/B/D recounts used the first refusal counter: `metrics.refused` counts all
`selection.result = none` responses, including incomplete selections. It does
not remove samples from comparison. Later `recount.py` narrows that auxiliary
counter to freshness refusals. The six mismatched A file rows retain the exact
matching command: exit 3, `none`, `unsynced`. Spec 032 D15 requires retaining
file states in that response and says a current file is not a request verdict.
No other raw mismatch was found. Crossed and unrecognized-state samples are
separate counters and were never compared as current evidence.

Raw notification totals include SessionStart's known-failure snapshot.
`notificationsByEvent`, where present, separates that snapshot from transition
delivery. For example, head long variant 12 has one FAIL transition and one
PASS transition per named test in each worktree; the writer's registration
also lists its three already known failures. The same registration repetition
occurs on the base.

The invalid original crash run 52268685572 failed the driver's identity guard
before SIGKILL and is excluded. Its replacement checks the exact executable,
detached entry, scratch Git directory and lifetime-lock holder. Pilot results
are uncounted. No product failure was retried into a pass.
