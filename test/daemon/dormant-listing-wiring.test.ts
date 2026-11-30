import { describe, expect, it } from "vitest";
import {
  type DormantListingWiringOptions,
  dormantListingFor,
  stackEnvironmentMode,
} from "../../src/core/daemon/dormant-listing-wiring.js";
import { coreEnvironmentInputs } from "../../src/core/keys/environment.js";
import {
  recordVerifiedMachine,
  verifiedPool,
} from "../../src/core/runner-host/remote/machine-record.js";
import type { LanePool, RemotePool, RemoteStack } from "../../src/core/runner-host/remote/pools.js";
import type { MachineCore } from "../../src/core/runner-host/remote/remote-key.js";
import { LANE_DEFAULTS } from "../../src/core/runner-host/remote/settings.js";
import type { DormantListing, DormantListingCall } from "../../src/core/types/dormant-listing.js";
import type { RunnerEnvironment } from "../../src/core/types/runner.js";
import { fakeCommonDir, open } from "../store/helpers.js";

/*
 * Spec 026 D25.2, D26.3, D27.4, D28.2 (row 026-68): what the daemon hands
 * the scheduler as its dormant listing. Offered for an on-demand stack that
 * does not turn it off; under `"remote-key"` the recorded machine is read
 * before any host starts and keys the local answers; the daemon's exit
 * aborts a call, and `idle` waits for one in flight.
 */

const ENTRY = "/home/user/repo";
const ARM: MachineCore = { nodeVersion: "v26.14.0", platform: "linux", arch: "arm64" };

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

const LOCAL = { provider: "local" } as RemotePool;

function stack(overrides: Partial<RemoteStack> = {}, pools: RemotePool[] = [pool()]): RemoteStack {
  return { pools, start: "on-demand", whenFull: "wait", ...overrides };
}

const ENVIRONMENT: RunnerEnvironment = {
  project: "",
  runnerName: "vitest",
  runnerVersion: "5",
  adapterVersion: "1",
  resolvedConfig: "{}",
  files: [],
};

const LISTED: DormantListing = {
  environments: [ENVIRONMENT],
  testFiles: [{ project: "", path: "test/a.test.ts" }] as DormantListing["testFiles"],
  omitted: 0,
};

interface Made {
  readonly options: DormantListingWiringOptions;
  readonly calls: AbortSignal[];
  readonly logs: string[];
  readonly exit: AbortController;
}

function made(found: DormantListingWiringOptions["found"], call?: DormantListingCall): Made {
  const calls: AbortSignal[] = [];
  const logs: string[] = [];
  const exit = new AbortController();
  const options: DormantListingWiringOptions = {
    found,
    store: open(fakeCommonDir()),
    list: () => async (signal) => {
      calls.push(signal);
      return call === undefined ? LISTED : call(signal);
    },
    squealVersion: "0.0.0-test",
    exit: exit.signal,
    log: (line) => logs.push(line),
  };
  return { options, calls, logs, exit };
}

const signal = () => new AbortController().signal;

describe("the daemon's dormant listing option (row 026-68)", () => {
  it("is offered for an on-demand stack only, and not with listWhenDormant false", () => {
    expect(dormantListingFor(made(null).options)).toBeNull();
    const eager = made({ key: ENTRY, stack: stack({ start: "eager" }) });
    expect(dormantListingFor(eager.options), "an eager entry is unchanged").toBeNull();
    const off = made({ key: ENTRY, stack: stack({ listWhenDormant: false }) });
    expect(dormantListingFor(off.options)).toBeNull();
    expect(dormantListingFor(made({ key: ENTRY, stack: stack() }).options)).not.toBeNull();
    const absent = made({ key: ENTRY, stack: stack({ listWhenDormant: true }) });
    expect(dormantListingFor(absent.options)).not.toBeNull();
  });

  it("under remote-key with no record answers null with one log line and lists nothing", async () => {
    const m = made({ key: ENTRY, stack: stack() });
    const wiring = dormantListingFor(m.options);
    expect(await wiring?.call(signal())).toBeNull();
    expect(m.calls).toEqual([]);
    expect(m.logs).toEqual([
      'dormant listing: none, no remote machine verified under "remote-key" for this stack yet',
    ]);
  });

  it("under remote-key keys the local answers under the recorded machine", async () => {
    const m = made({ key: ENTRY, stack: stack() });
    recordVerifiedMachine(m.options.store, verifiedPool(ENTRY, pool()), ARM, 1_000);
    const answer = await dormantListingFor(m.options)?.call(signal());
    const local = coreEnvironmentInputs({
      squealVersion: "0.0.0-test",
      installedDependencies: "",
      allowlist: [],
    });
    expect(answer?.testFiles).toEqual(LISTED.testFiles);
    expect(answer?.environments).toEqual([{ ...ENVIRONMENT, core: { ...local, ...ARM } }]);
    expect(m.logs).toEqual([]);
  });

  it("a stack reads its first remote pool's record; under match-local the answers stay", async () => {
    const eu = pool({ name: "eu" });
    const m = made({ key: ENTRY, stack: stack({}, [pool({ name: "us" }), eu]) });
    recordVerifiedMachine(m.options.store, verifiedPool(ENTRY, eu), ARM, 1_000);
    const listed = await dormantListingFor(m.options)?.call(signal());
    expect(listed?.environments[0]?.core).toMatchObject(ARM);

    const local = made({
      key: ENTRY,
      stack: stack({}, [LOCAL, pool({ name: "eu", environmentMode: "match-local" })]),
    });
    expect(stackEnvironmentMode(local.options.found?.stack as RemoteStack)).toBe("match-local");
    expect(await dormantListingFor(local.options)?.call(signal())).toEqual(LISTED);
  });

  it("the daemon's exit aborts a call in flight; idle waits for it to end", async () => {
    let ended = false;
    const m = made(
      { key: ENTRY, stack: stack({}, [pool({ environmentMode: "match-local" })]) },
      (inner) =>
        new Promise((resolve) => {
          inner.addEventListener("abort", () => {
            setTimeout(() => {
              ended = true;
              resolve(null);
            }, 50);
          });
        }),
    );
    const wiring = dormantListingFor(m.options);
    const scheduler = new AbortController();
    const answer = wiring?.call(scheduler.signal);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(m.calls[0]?.aborted).toBe(false);
    m.exit.abort();
    expect(m.calls[0]?.aborted, "the exit aborts the call").toBe(true);
    await wiring?.idle();
    expect(ended, "idle waited for the call's close").toBe(true);
    expect(await answer).toBeNull();
    expect(scheduler.signal.aborted).toBe(false);
  });

  it("the scheduler's signal aborts the call too", async () => {
    const m = made({ key: ENTRY, stack: stack({}, [pool({ environmentMode: "match-local" })]) });
    const scheduler = new AbortController();
    scheduler.abort();
    await dormantListingFor(m.options)?.call(scheduler.signal);
    expect(m.calls[0]?.aborted).toBe(true);
  });
});
