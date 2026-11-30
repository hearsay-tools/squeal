/*
 * Spec 029 D2: a provider's bootstrap stopped because the daemon's exit
 * began (`MachineRequest.signal`, row 026-20). Agent37 keeps its own
 * `AcquireAborted`, whose message tests name.
 */
export class BootstrapAborted extends Error {
  constructor(provider: string) {
    super(`${provider} acquire stopped: the daemon's exit began`);
  }
}
