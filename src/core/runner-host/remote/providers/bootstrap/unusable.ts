import type { MachineRecord, RemoteMachine } from "../../provider.js";

/** Spec 029 D2: a `provider` machine, rebuilt from `record`, whose every call fails with `why`. */
export function unusable(provider: string, record: MachineRecord, why: string): RemoteMachine {
  const fail = () => Promise.reject(new Error(why));
  return {
    id: record.id,
    provider,
    ssh: { destination: record.destination, args: record.sshArgs },
    places: record.places,
    capabilities: record.capabilities,
    wake: fail,
    sleep: fail,
    release: fail,
  };
}
