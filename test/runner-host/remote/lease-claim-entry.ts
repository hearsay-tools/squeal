import { claimLease } from "../../../src/core/runner-host/remote/lease.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";

/*
 * Row 026-45 (D15.3): one claimant of shareable machines, run as its own
 * process by `lease.test.ts`. argv: state directory, claimant name, claim
 * count, the epoch ms at which every claimant starts. Each claim is for a
 * new worktree of `/repo` and keeps its lease; the ids it got go to
 * stdout as JSON. A fresh lease's daemon reads `unknown`, so only its age
 * could free it.
 */

const [state, name, count, startAt] = process.argv.slice(2);
const env = { XDG_STATE_HOME: state, HOME: state };
while (Date.now() < Number(startAt)) {
  // Every claimant starts at once, so their claims overlap.
}
const got: string[] = [];
for (let i = 0; i < Number(count); i++) {
  const claimed = await claimLease(
    {
      provider: "agent37",
      repositoryKey: "/repo",
      template: "eu/vm",
      worktreeId: `${name}-${i}` as WorktreeId,
      worktreeRoot: `/repo/${name}-${i}` as AbsolutePath,
    },
    { env, at: Date.now(), daemonLive: () => "unknown" },
  );
  if (claimed !== null) got.push(claimed.id);
}
process.stdout.write(JSON.stringify(got));
