import type { DaemonRemote } from "../../runner-host/remote/daemon-lane.js";
import { slowSlotDir } from "../../slow/slot.js";
import type { DormantListingCall } from "../../types/dormant-listing.js";
import type { RunnerAdapter } from "../../types/runner.js";
import type { DormantListingWiring } from "../dormant-listing-wiring.js";
import type { AssemblyHost } from "./assemble.js";
import type { ProcessHost } from "./listed.js";

/**
 * Spec 026 D25.2, D27, D28.2 (row 026-68): the dormant listing the
 * scheduler gets, over adapters of its own: Vitest through `vitest` when
 * the daemon runs it, node:test through `localNodeTestAdapter`. `null`
 * with no remote, an eager entry or `listWhenDormant: false`.
 */
export async function dormantListing(
  host: AssemblyHost,
  remote: DaemonRemote | null,
  processHost: ProcessHost | undefined,
  vitest: (signal: AbortSignal) => Promise<RunnerAdapter>,
): Promise<DormantListingWiring | null> {
  if (remote === null) return null;
  const { root, commonDir, worktreeId, store } = host.opened;
  const [{ createDormantListing }, { dormantListingFor, remoteStackOf }, nodeTest, runner] =
    await Promise.all([
      import("../dormant-listing.js"),
      import("../dormant-listing-wiring.js"),
      import("../node-test-runners.js"),
      import("../runner.js"),
    ]);
  return dormantListingFor({
    found: remoteStackOf(root, commonDir, host.options.env),
    store,
    squealVersion: host.version,
    exit: host.listingExit,
    log: host.log,
    list: () =>
      createDormantListing({
        policy: () => host.policy(),
        ...(runner.runsVitest(root, host.policy()) ? { vitest } : {}),
        nodeTest: (project, signal) =>
          nodeTest.localNodeTestAdapter(
            project,
            {
              root,
              tempDir: host.opened.scratch.tempDir,
              childEnv: host.children.env,
              tierSize: () => host.policy().runner.tierSize,
              inputs: () => host.policy().inputs,
              note: host.log,
              ...(processHost === undefined ? {} : { host: processHost }),
            },
            signal,
          ),
        permitDir: slowSlotDir(host.options.env),
        owner: { pid: process.pid, worktreeId },
        log: host.log,
      }),
  });
}

/** The scheduler's `dormantListing` option (D28.1), when the daemon offers one. */
export function listingOption(listing: DormantListingWiring | null): {
  readonly dormantListing?: DormantListingCall;
} {
  return listing === null ? {} : { dormantListing: listing.call };
}
