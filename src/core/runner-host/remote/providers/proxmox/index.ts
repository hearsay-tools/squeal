import type { MachineRecord, RemoteMachineProvider } from "../../provider.js";
import { gitKeeper, gitPlace } from "../bootstrap/git-keeper.js";
import { unusable } from "../bootstrap/unusable.js";
import { acquireProxmox } from "./acquire.js";
import { proxmoxSettings, proxmoxTemplate, validateProxmox } from "./config.js";
import { PROXMOX, PROXMOX_TIMING, type ProxmoxTiming, proxmoxMachine, stateOf } from "./machine.js";

/*
 * Spec 029 D1, D9 (row 029-07): the `proxmox` provider. Guests are shared
 * by the worktrees of one repository in turn and started on demand (spec
 * 026 D15, D14.1). A slow disk warns: a replacement clone would land on
 * the same host's storage, so it is never replaced (D1.6). `reattach`
 * rebuilds a guest from its record with API calls only, so `squeal remote
 * sleep` and `prune` work with no daemon; it never throws.
 */

/** The `proxmox` provider with `timing`; tests shorten the waits. */
export function createProxmoxProvider(timing: Partial<ProxmoxTiming> = {}): RemoteMachineProvider {
  const t: ProxmoxTiming = { ...PROXMOX_TIMING, ...timing };
  return {
    kind: PROXMOX,
    sharing: "always",
    template: proxmoxTemplate,
    defaults: { start: "on-demand", onSlowDisk: "warn" },
    replaceOnSlowDisk: false,
    validate: validateProxmox,
    acquire: (request, config) => acquireProxmox(request, config, t),
    reattach: (record: MachineRecord, config, env) => {
      const state = stateOf(record.state);
      // `squeal remote sleep` reattaches outside its error handling: never throw here.
      if (state === null) {
        return unusable(PROXMOX, record, `${record.id}: its record names no Proxmox guest`);
      }
      const runtimeEnv = env ?? process.env;
      let settings: ReturnType<typeof proxmoxSettings>;
      try {
        settings = proxmoxSettings(
          config,
          runtimeEnv.HOME !== undefined && runtimeEnv.HOME !== "" ? runtimeEnv.HOME : undefined,
        );
      } catch (error) {
        return unusable(PROXMOX, record, `${record.id}: ${(error as Error).message}`);
      }
      return proxmoxMachine({
        settings,
        state,
        env: runtimeEnv,
        ssh: {
          destination: record.destination,
          args: record.sshArgs,
          ...(env === undefined ? {} : { env }),
        },
        places: record.places,
        hasGitRepository: record.capabilities.hasGitRepository,
        // Found at no state yet: its first wake brings it current.
        git: record.capabilities.hasGitRepository
          ? gitKeeper(
              gitPlace(record.places, record.worktreeRoot, t.bootstrap, () => {}),
              null,
            )
          : null,
        timing: t,
      });
    },
  };
}

export const proxmoxProvider: RemoteMachineProvider = createProxmoxProvider();
