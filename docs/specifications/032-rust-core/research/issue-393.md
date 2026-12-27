# Issue 393 research

Recommendation: retain the existing 032-1073 row; the local repair is evidenced, while the reported remote failure remains unproven.

## Context and questions

| Question | Answer |
|---|---|
| What version and host were examined? | Squeal repository version `0.1.812`; host load was `6.34, 6.11, 4.02` on 16 CPUs at intake (below the overload threshold). |
| Does the original remote incident reproduce here? | **Not reproduced, because** the reported `packages/cezar/...` workspace and its remote daemon/fixtures are not present in this checkout. A bounded local status probe therefore cannot exercise the same runtime fixture creation. |
| What does the local control show? | `032-957` already records a probe with the same shape yielding results for both files on local runs (beta.238, beta.239, Vitest 4.1.10 and 5.0.3). |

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
- `docs/specifications/032-rust-core/spec.md`, runtime input and closure sections
- `docs/specifications/032-rust-core/status.md`, current maintenance and beta decisions
