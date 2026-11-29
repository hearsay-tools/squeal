import { claimSlot } from "../../../src/core/runner-host/remote/slot-lease.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";

/*
 * Row 026-50 (D19.3): one claimant of pool `lan`'s leases (`maxLeases`
 * argv[4]), run as its own process by `slot-lease.test.ts`. argv: state
 * directory, claimant name, claim count, cap, the epoch ms at which every
 * claimant starts. Each claim is for a new worktree and keeps its slot;
 * the slot indexes it got go to stdout as JSON. A fresh slot's daemon
 * reads `unknown`, so only its age could free it.
 */

const [state, name, count, cap, startAt] = process.argv.slice(2);
const env = { XDG_STATE_HOME: state, HOME: state };
while (Date.now() < Number(startAt)) {
  // Every claimant starts at once, so their claims overlap.
}
const got: number[] = [];
for (let i = 0; i < Number(count); i++) {
  const claim = await claimSlot(
    {
      pool: "lan",
      repositoryKey: "/repo",
      worktreeId: `${name}-${i}` as WorktreeId,
      worktreeRoot: `/repo/${name}-${i}` as AbsolutePath,
    },
    { env, at: Date.now(), daemonLive: () => "unknown", maxLeases: () => Number(cap) },
  );
  if (claim.kind === "held") got.push(claim.slot.slotIndex ?? -1);
}
process.stdout.write(JSON.stringify(got));
