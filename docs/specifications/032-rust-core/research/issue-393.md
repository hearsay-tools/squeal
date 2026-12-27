# Issue 393 research

Recommendation: retain the existing 032-1073 row; the owner reports a proven remote cause and a repair in progress, while this triage did not independently reproduce the incident.

## Context and questions

| Question | Answer |
|---|---|
| What version and host were examined? | Squeal repository version `0.1.812`; host load was `6.34, 6.11, 4.02` on 16 CPUs at intake (below the overload threshold). |
| Does the original remote incident reproduce here? | **Not reproduced, because** the reported `packages/cezar/...` workspace and its remote daemon/fixtures are not present in this checkout. A bounded local status probe therefore cannot exercise the same runtime fixture creation. |
| What does the local control show? | `032-957` already records a probe with the same shape yielding results for both files on local runs (beta.238, beta.239, Vitest 4.1.10 and 5.0.3). |

## Fit, ownership and duplicates

**Inferred:** passes the vision decision filter by reducing unnecessary blocking while preserving input provenance and honest uncertainty. Spec 032 owns the Rust-beta repair (D3 frozen contracts, D7 parity, D15 correctness and uncertainty, D18 stable finish line); underlying input validity belongs to 011 C3/C4/C12/C13 and status to C6/C15.

**Read in source code/documentation:** `git grep` of `origin/main` board files for `#393`, temporary fixture symptoms and the named test files finds the exact existing row `032-1073`; no new Triage row is needed. Open issue searches, including `triaged`, find #392 with the same broad unknown-read diagnostic but a distinct `.git` pointer/input-classification case, and #313 with remote artifact proof refusals under an existing hold. Neither replaces #393. Existing holds stand; no additional implementation is authorized by this triage.

## Commands and evidence

Exact commands run:

```sh
node -p "require('./package.json').version"
/home/agent/.codex/plugins/data/squeal-hearsay/bin/squeal --version
uptime
/home/agent/.codex/plugins/data/squeal-hearsay/bin/squeal status --json packages/cezar/src/boot.test.ts packages/cezar/src/task-home-reads.test.ts
```

The status command returned exit code 3 with `reason: unsynced`, `unknown.reason: remote-dormant`, and `pending-discovery` for both paths; those paths are unmatched in this worktree and dependencies are not installed. This is an environment limitation, not reproduction of the reported three-run fixture-read failure.

The existing board row `032-1073` states that `032-957` repaired the local case. Work `@6524.73` reports a remote red test and a beta.240 repair in `squeal-engine` that starts without a disk look; this is peer-reported evidence, not independently reproduced in this checkout. Its done-when requires both files to get a result on a remote machine, with a missed name during a run refusing that run and a later name rerunning the test.

## Sources

- Issue: https://github.com/hearsay-tools/squeal/issues/393
- `docs/board/active/032-rust-core.md`, row `032-1073`
- `docs/specifications/032-rust-core/spec.md`, D3/D7/D15/D18; `docs/specifications/011-core/spec.md`, C3/C4/C6/C12/C13/C15
- Peer @6524, 2026-12-27: remote red test and repair in progress by @6524.73; absent names not used because the remote run starts without a disk look (`rust/crates/squeal-engine/src/assembly/run/claims.rs:69`). This is peer-reported, not independently verified here.
- `docs/specifications/032-rust-core/status.md`, current maintenance and beta decisions
