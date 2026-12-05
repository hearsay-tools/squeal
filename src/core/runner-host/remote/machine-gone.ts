/*
 * Row 026-108 S1 (#343; spec 026 D7.3.4): what a machine's `wake` throws
 * when its provider proved the machine gone (deleted, or out of the
 * provider's reach), not merely slow or unreachable. The share then drops
 * the machine and its record, so its next reach acquires another. A leaf
 * module: providers extend it at load, and `provider.ts` imports their
 * registry.
 */
export class MachineGone extends Error {}
