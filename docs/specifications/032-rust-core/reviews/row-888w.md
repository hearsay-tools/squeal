PASS f1b21c1479

`adbcb87187..f1b21c1479`, 032-888 parts 2 and 3, 980 and 990 part 3.
Zero blockers under the 26 December D18 ruling. Two proven notes below.

## Verification

`git diff --check adbcb87187..f1b21c1479` clean. On one Linux machine with
Docker 29.7.0: `pnpm install --frozen-lockfile`, `pnpm run build` and
`cargo build --release -p squeal-cli` succeeded. Built the base by reversing the
range in the archive and running `cargo build --locked --release -p squeal-cli`;
both used the same JS bundle. `pnpm run lint` reported 7 warnings and 2 infos
across 5,624 files; `pnpm run typecheck` printed no diagnostics. These ran
during the base build on the shared TS sources. Exact-head lint, typecheck,
generated-file drift, full CI and the standard benchmark remain unverified.

**A. Left servers.** Docker UID 1000, Node 24.24.0, Jest 30.5.2, pytest 7.2.1.
For each runner (node:test, Jest, pytest) and server (child, detached, forks
again, ignores TERM), one good edit then five bad edits. Counted completed
results after retries, using named edit groups for node:test and pytest and a
top-level Jest project. Checked processes and the reply from the TCP server.

- With `grep`, 72/72 correct on each build; no server left after the completed
  runs. The candidate kept its container, shell and JS host PIDs for each
  series. The unmarked control process survived in both images on both builds.
- **Pre-existing note:** removing `/usr/bin/grep` produced 30 false passes in
  72 edits on **each** build: 5 detached node:test, 5 detached Jest, 20 pytest
  across all modes. The old server answered for the new code.
  `rust/crates/squeal-hosts/src/container/wrapper.rs:9` treats unavailable
  `command -p grep` like no matches. Check the image capability before reuse;
  discard the container if cleanup cannot be verified.

**B. End of use.** Both builds removed their containers after `squeal stop`
at rest and with the server running, after 128 seconds idle, and on
`update --rollback --yes` to stable 0.1.812. The rollback fixture supplied
`--commit` to the packager because the archive lacked Git metadata. Removing
a linked worktree removed its candidate container and left the main tree's
shell and host running. The base still had the linked idle container at 12 s.

**Post-stable note:** SIGKILL the daemon during a four-second node:test run
with a detached server. At 11 s the same marked PID still answered `v1` on
head; the base had no PID or reply. The unmarked control survived both.
The ordinary child was gone on head at 3 s. The warm path calls `end_left`
from the daemon (`rust/crates/squeal-engine/src/assembly/host/container/js/warm.rs:256`);
consider moving this cleanup into the container so it survives daemon death.

In a separate restart probe the old server answered after the kill. Polling
every 5 ms from `squeal start`, the marked PID was gone at 286 ms; the new
test module wrote its entry marker at 1,699 ms. The old container was gone,
one new container existed, and the first test bound the same port and passed.
No wrong result or contact with the old server on restart. Stable 0.1.812 was
verified as a rollback target only; its SIGKILL behavior is unknown.

**C. Two worktrees.** For each build, 40 alternating edits (20 per tree).
Every `status --wait 18000 a.test.mjs` verdict agreed with `docker exec` running
`node --test a.test.mjs` in the same container. Edit to result in milliseconds:

| Build | Matched | Median | p90 |
| --- | ---: | ---: | ---: |
| adbcb87187 | 40/40 | 2,264 | 2,646 |
| f1b21c1479 | 40/40 | 638.5 | 725 |

No Vitest matrix, rootless Docker daemon or other OS tested.
