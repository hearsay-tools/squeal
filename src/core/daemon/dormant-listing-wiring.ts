import { coreEnvironmentInputs } from "../keys/environment.js";
import { verifiedMachine } from "../runner-host/remote/machine-record.js";
import { isLocalPool, type RemoteStack, stackFor } from "../runner-host/remote/pools.js";
import {
  attachRemoteCore,
  type EnvironmentMode,
  onMachine,
} from "../runner-host/remote/remote-key.js";
import { loadRemoteSettings } from "../runner-host/remote/settings.js";
import type { AbsolutePath } from "../types/common.js";
import type { DormantListingCall } from "../types/dormant-listing.js";
import type { MetaRepo } from "../types/store.js";
import { repositoryRootOf } from "./user-config.js";

/*
 * Spec 026 D25.2, D26.3, D27.4, D28.1, D28.2 (row 026-68): the daemon's
 * dormant listing as the scheduler gets it. Offered only for a stack that
 * starts on demand and does not turn the listing off. Under `"remote-key"`
 * the recorded machine (D26) is read first: none answers `null` with one
 * log line and starts no host; otherwise each environment the local hosts
 * answered is keyed under that machine. The daemon's exit aborts the call
 * beside the scheduler's own signal, and `idle` lets the exit wait for the
 * hosts' close and the permit's release.
 */

/** A repository's entry in `remote.json` as `stackFor` answers it. */
export interface FoundStack {
  readonly key: string;
  readonly stack: RemoteStack;
}

export interface DormantListingWiringOptions {
  /** The entry of this repository, `null` when it names none. */
  readonly found: FoundStack | null;
  /** The clone's store: its record of the last verified machine (D26). */
  readonly store: { readonly meta: MetaRepo };
  /** The listing on this machine (`createDormantListing`); made only when offered. */
  readonly list: () => DormantListingCall;
  /** The Squeal version the local core names (the keys read only its machine fields). */
  readonly squealVersion: string;
  /** The daemon's exit: aborts a call in flight (D27.4). */
  readonly exit: AbortSignal;
  /** The daemon's log (D27.5: no note). */
  readonly log: (line: string) => void;
}

export interface DormantListingWiring {
  /** The scheduler's `dormantListing` option. */
  readonly call: DormantListingCall;
  /** Resolves once no call is in flight: its hosts closed and its permit released. */
  idle(): Promise<void>;
}

/** The repository's entry in the user's `remote.json`, as the remote lane reads it. */
export function remoteStackOf(
  root: AbsolutePath,
  commonDir: AbsolutePath,
  env?: NodeJS.ProcessEnv,
): FoundStack | null {
  return stackFor(loadRemoteSettings(env), repositoryRootOf(root, commonDir), commonDir);
}

/** The `environmentMode` a stack keys under: its remote pools agree (D18.3, D25.1). */
export function stackEnvironmentMode(stack: RemoteStack): EnvironmentMode {
  for (const pool of stack.pools) {
    if (!isLocalPool(pool)) return pool.environmentMode;
  }
  return "match-local";
}

/**
 * The listing the scheduler gets, or `null` when it gets none: no entry, an
 * entry that starts eager (D25.2: no effect there), or `listWhenDormant: false`.
 */
export function dormantListingFor(
  options: DormantListingWiringOptions,
): DormantListingWiring | null {
  const { found } = options;
  if (found === null || found.stack.start !== "on-demand") return null;
  if (found.stack.listWhenDormant === false) return null;
  const remoteKey = stackEnvironmentMode(found.stack) === "remote-key";
  const list = options.list();
  const inFlight = new Set<Promise<unknown>>();
  const listed: DormantListingCall = async (signal) => {
    const recorded = remoteKey ? verifiedMachine(options.store, found) : null;
    if (remoteKey && recorded === null) {
      options.log(
        'dormant listing: none, no remote machine verified under "remote-key" for this stack yet',
      );
      return null;
    }
    const listing = await list(AbortSignal.any([signal, options.exit]));
    // Review 0.1.680: an abort after the listing answered still ends the call with `null`.
    if (signal.aborted || options.exit.aborted) return null;
    if (listing === null || recorded === null) return listing;
    const local = coreEnvironmentInputs({
      squealVersion: options.squealVersion,
      installedDependencies: "",
      allowlist: [],
    });
    const core = onMachine(local, recorded.machine);
    return { ...listing, environments: attachRemoteCore(listing.environments, core) };
  };
  return {
    call: (signal) => {
      const answer = listed(signal);
      inFlight.add(answer);
      void answer.then(
        () => inFlight.delete(answer),
        () => inFlight.delete(answer),
      );
      return answer;
    },
    idle: async () => {
      while (inFlight.size > 0) await Promise.allSettled([...inFlight]);
    },
  };
}
