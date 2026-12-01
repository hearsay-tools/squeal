import type { MetaRepo } from "../../types/store.js";
import { verifiedMachine } from "./machine-record.js";
import { isLocalPool, type LanePool, type RemoteStack } from "./pools.js";
import { type MachineCore, machineText } from "./remote-key.js";
import { baseFacts, DORMANT_TEXT, type RemoteFacts } from "./summary.js";

/*
 * Spec 026 D29.3 (row 026-70): the summary line of a dormant pool. Under
 * `"remote-key"` it names the machine the worktree's keys are for, the
 * clone's record of the last one a connect verified (D26.3):
 * `agent37 (linux/x64, Node v26.13.0, dormant): starts on first code edit
 * or squeal run`; with no record, or under `"match-local"`, whose keys are
 * this machine's, `agent37 dormant: starts on first code edit or squeal
 * run` as before. Row 026-71: a stack's line the same, `stack (...,
 * dormant): ... (<pools>)`, from its first pool with a record. Both match `remoteDormant` (`remote-status.ts`), so a
 * listing wait settles at once.
 */

/** The dormant summary line of `provider`; `machine`: the one its keys are for. */
export function dormantLine(provider: string, machine: MachineCore | null): string {
  if (machine === null) return `${provider} ${DORMANT_TEXT}`;
  const starts = DORMANT_TEXT.slice("dormant: ".length);
  return `${provider} (${machineText(machine)}, dormant): ${starts}`;
}

/** Row 026-81: the dormant summary line and facts of `provider` (`dormantLine`); `pools`: stack suffix. */
export function dormantFacts(
  provider: string,
  machine: MachineCore | null,
  pools?: string,
): RemoteFacts {
  const base = dormantLine(provider, machine);
  const line = pools === undefined ? base : `${base} (${pools})`;
  return { ...baseFacts(line), dormant: true };
}

/**
 * D26.3, D29.3: the machine `lane`'s keys are for while dormant: its record
 * in `records` under `"remote-key"`; `null` under `"match-local"`, with no
 * record, or with no store to read. `key` is the repository's `remote.json`
 * key, which names a legacy entry's pool.
 */
export function dormantMachine(
  records: { readonly meta: MetaRepo } | undefined,
  key: string,
  lane: LanePool,
): MachineCore | null {
  if (records === undefined || lane.environmentMode !== "remote-key") return null;
  // `verifiedMachine` reads only the stack's pools; this lane is a stack of one.
  const stack = { pools: [lane], start: "on-demand", whenFull: "wait" } as const;
  return verifiedMachine(records, { key, stack })?.machine ?? null;
}

/**
 * Row 026-71 (D26.3, D29.3): the machine a dormant stack's keys are for:
 * the record of its first remote pool, in stack order, that has one, while
 * its pools key under `"remote-key"`; `null` beside a `local` pool (whose
 * pools are `"match-local"`, D25.1), under `"match-local"`, with no record,
 * or with no store. `key` is the repository's `remote.json` key.
 */
export function stackDormantMachine(
  records: { readonly meta: MetaRepo } | undefined,
  key: string,
  stack: RemoteStack,
): MachineCore | null {
  if (records === undefined || stack.pools.some(isLocalPool)) return null;
  // D18.3: the pools of one stack agree on their mode.
  if (stack.pools.some((pool) => !isLocalPool(pool) && pool.environmentMode !== "remote-key")) {
    return null;
  }
  return verifiedMachine(records, { key, stack })?.machine ?? null;
}
