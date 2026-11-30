import { describe, expect, it } from "vitest";
import {
  machineRecordMetaKey,
  recordVerifiedMachine,
  verifiedMachine,
  verifiedPool,
} from "../../../src/core/runner-host/remote/machine-record.js";
import type { LanePool, RemoteStack } from "../../../src/core/runner-host/remote/pools.js";
import type { MachineCore } from "../../../src/core/runner-host/remote/remote-key.js";
import { LANE_DEFAULTS } from "../../../src/core/runner-host/remote/settings.js";
import { fakeCommonDir, open } from "../../store/helpers.js";

/*
 * Spec 026 D26.2, D26.3 (row 026-65): the last machine a connect verified
 * under `"remote-key"`, one `meta` row of the clone's store per pool (a
 * legacy entry: its `remote.json` key) and per hash of the settings that
 * decide the machine: `provider`, `target`, `node`, `providerConfig`.
 */

const LINUX: MachineCore = { nodeVersion: "v26.13.0", platform: "linux", arch: "x64" };
const ARM: MachineCore = { nodeVersion: "v26.14.0", platform: "linux", arch: "arm64" };
const ENTRY = "/home/u/repo";

function pool(overrides: Partial<LanePool> = {}): LanePool {
  return {
    ...LANE_DEFAULTS,
    provider: "agent37",
    providerConfig: { region: "eu", kind: "vm" },
    target: "agent37:eu:vm",
    environmentMode: "remote-key",
    ...overrides,
  } as LanePool;
}

function stack(...pools: RemoteStack["pools"]): RemoteStack {
  return { pools, start: "dormant", whenFull: "wait" } as RemoteStack;
}

describe("the last verified remote machine (026 D26)", () => {
  it("writes the triple and its time, which another worktree's handle on the clone reads", () => {
    const commonDir = fakeCommonDir();
    const legacy = pool();
    recordVerifiedMachine(open(commonDir), verifiedPool(ENTRY, legacy), LINUX, 1_000);
    expect(verifiedMachine(open(commonDir), { key: ENTRY, stack: stack(legacy) })).toEqual({
      pool: ENTRY,
      machine: LINUX,
      at: 1_000,
    });
  });

  it("reads nothing once a setting that decides the machine changed", () => {
    const store = open(fakeCommonDir());
    const named = pool({ name: "eu" });
    recordVerifiedMachine(store, verifiedPool(ENTRY, named), LINUX, 1_000);
    const changed: Partial<LanePool>[] = [
      { target: "agent37:us:vm" },
      { node: "v24.0.0" },
      { providerConfig: { region: "eu", kind: "container" } },
      { provider: "ssh" },
    ];
    for (const change of changed) {
      const found = verifiedMachine(store, { key: ENTRY, stack: stack({ ...named, ...change }) });
      expect(found, JSON.stringify(change)).toBeNull();
    }
    // The same settings in another key order read the record.
    const reordered = pool({ name: "eu", providerConfig: { kind: "vm", region: "eu" } });
    expect(verifiedMachine(store, { key: ENTRY, stack: stack(reordered) })?.machine).toEqual(LINUX);
  });

  it("keys a named pool by its name, not by the entry's key", () => {
    const store = open(fakeCommonDir());
    recordVerifiedMachine(store, verifiedPool(ENTRY, pool({ name: "eu" })), LINUX, 1_000);
    expect(verifiedMachine(store, { key: ENTRY, stack: stack(pool({ name: "us" })) })).toBeNull();
    expect(verifiedMachine(store, { key: "/other", stack: stack(pool({ name: "eu" })) })).toEqual({
      pool: "eu",
      machine: LINUX,
      at: 1_000,
    });
  });

  it("reads a stack's first pool in stack order that has a record", () => {
    const store = open(fakeCommonDir());
    const first = pool({ name: "first", target: "a" });
    const second = pool({ name: "second", target: "b" });
    const third = pool({ name: "third", target: "c" });
    recordVerifiedMachine(store, verifiedPool(ENTRY, second), LINUX, 1_000);
    recordVerifiedMachine(store, verifiedPool(ENTRY, third), ARM, 2_000);
    const local = { name: "here", provider: "local" } as const;
    const found = verifiedMachine(store, {
      key: ENTRY,
      stack: stack(local, first, second, third),
    });
    expect(found).toEqual({ pool: "second", machine: LINUX, at: 1_000 });
    expect(verifiedMachine(store, { key: ENTRY, stack: stack(local, first) })).toBeNull();
  });

  it("replaces the triple at a newer connect", () => {
    const store = open(fakeCommonDir());
    const legacy = pool();
    recordVerifiedMachine(store, verifiedPool(ENTRY, legacy), LINUX, 1_000);
    recordVerifiedMachine(store, verifiedPool(ENTRY, legacy), ARM, 2_000);
    expect(verifiedMachine(store, { key: ENTRY, stack: stack(legacy) })).toEqual({
      pool: ENTRY,
      machine: ARM,
      at: 2_000,
    });
  });

  it("reads nothing of a row it cannot parse", () => {
    const store = open(fakeCommonDir());
    const legacy = pool();
    const key = machineRecordMetaKey(verifiedPool(ENTRY, legacy));
    for (const bad of ["not json", "{}", JSON.stringify({ ...LINUX, arch: 1, at: 1 })]) {
      store.meta.set(key, bad);
      expect(verifiedMachine(store, { key: ENTRY, stack: stack(legacy) }), bad).toBeNull();
    }
  });
});
