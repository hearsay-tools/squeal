import { slotTreeDir } from "../connect.js";
import {
  type MachineRecord,
  type RemoteMachine,
  type RemoteMachineProvider,
  STATIC_CAPABILITIES,
} from "../provider.js";
import { validTarget } from "../ssh.js";
import { argumentList, placesProblem, unknownKey } from "./config.js";

/*
 * Spec 026 D7.1 (row 026-10): a static, always-on host the user names by
 * its SSH destination, as spec 021 Part 3 did: no capability, and `wake`,
 * `sleep` and `release` do nothing. Its config is the entry's `target`,
 * `node` and `cache`, and `args`: extra ssh flags before the destination.
 *
 * Spec 026 D22 (row 026-55): acquired with a slot of a capped pool
 * (`MachineRequest.slotIndex`), the tree is that slot's (`slotTreeDir`);
 * else the per-worktree directory of today.
 */

const KEYS = ["target", "args", "node", "cache"] as const;

function validate(config: Readonly<Record<string, unknown>>): string | null {
  const unknown = unknownKey(config, KEYS);
  if (unknown !== null) return unknown;
  if (!validTarget(config.target)) {
    return '"target" must be an SSH destination such as "build-box" or "me@host"';
  }
  if (config.args !== undefined && !argumentList(config.args, false)) {
    return '"args" must be an array of strings';
  }
  return placesProblem(config);
}

/** The machine at `destination`: nothing to wake, sleep or release. */
function staticMachine(
  destination: string,
  args: readonly string[],
  places: RemoteMachine["places"],
  env: NodeJS.ProcessEnv | undefined,
): RemoteMachine {
  return {
    id: destination,
    provider: "ssh",
    ssh: {
      destination,
      ...(args.length === 0 ? {} : { args }),
      ...(env === undefined ? {} : { env }),
    },
    places,
    capabilities: STATIC_CAPABILITIES,
    wake: async () => {},
    sleep: async () => {},
    release: async () => {},
  };
}

export const sshProvider: RemoteMachineProvider = {
  kind: "ssh",
  // Spec 026 D15.1, D14.1, D11.2 (spec 029 D1): one static host per worktree, up at once;
  // a slow disk warns, and is never replaced: there is no other host to acquire.
  sharing: "never",
  template: () => "",
  defaults: { start: "eager", onSlowDisk: "warn" },
  replaceOnSlowDisk: false,
  validate,
  acquire: async (request, config) =>
    staticMachine(
      config.target as string,
      (config.args as readonly string[] | undefined) ?? [],
      {
        node: config.node as string,
        cache: config.cache as string,
        ...(request.slotIndex === undefined
          ? {}
          : {
              tree: slotTreeDir(config.cache as string, request.repositoryKey, request.slotIndex),
            }),
      },
      request.env,
    ),
  reattach: (record: MachineRecord, _config, env) =>
    staticMachine(record.destination, record.sshArgs, record.places, env),
};
