# Probes: high-fanout-unrun-and-remote-refusal (throwaway)

Throwaway probes for `../../high-fanout-unrun-and-remote-refusal.md`. Each opens a Squeal store read-only (`node:sqlite`, `readOnly: true`) or reads daemon logs; none writes anything or starts a process. Node 26.13.0. Stores and logs read live on 2026-12-06 between 22:50Z and 23:40Z: the cezar store (`<cezar>/.git/squeal/store.sqlite`) and the squeal store; numbers move by a few runs between reads because the stores were live.

| Probe | What it does | Output |
|---|---|---|
| `q.mjs` | One SQL query, rows as JSON lines | inline in the findings |
| `replay.mjs` | Classes each watch revision as `leaf` (its reach is only the test files it changed), `source` or `none`, from today's closures plus declared inputs | `results/leaf-revisions.txt`, `results/incident-revisions.txt` |
| `atcommit.mjs` | At a moment T, per project: the test files the revisions before T re-keyed, those run since their last re-key, and those whose own last re-key was 120 s or more before T; the lane-wide wait's open spans | `results/atcommit-incident.txt` |
| `sim.mjs` | A one-second-step model of a lane's catch-up under the rules A (today), C (per file), E (maximum wait), M (maximum, then drain) and G (restart only on a share of the queue), at a fixed rate; runs and runs replaced by a later re-key | `results/sim-incident.txt`, `results/sim-18-worktrees.txt` |
| `commits.mjs` | For each agent commit between two watch revisions (time from `git show`), how long the lane-wide wait still held and when the next revision came | `results/commits.txt` |
| `throughput.mjs` | Files per minute of runs by size, before and after a moment | `results/throughput.txt` |
| `stayed.mjs` | Pairs each "stayed different ... after one resend" log line with the attempt before; with `STORE=`, whether a watch revision changed a refused path during the retried attempt | `results/stayed-cezar.txt`, `results/stayed-squeal.txt` |

Limits shared by the models: closures are today's, not each revision's; every reached file counts (edit work included), so counts are upper bounds on catch-up; tiers, edit-tier priority, cancels and the remote's ceiling are not modelled. Compare the rules with each other, not with recorded seconds.
