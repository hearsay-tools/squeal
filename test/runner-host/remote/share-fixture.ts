import { onTestFinished } from "vitest";
import type { HostedAdapter } from "../../../src/core/runner-host/host.js";
import type { HostAdmission } from "../../../src/core/runner-host/remote/admission.js";
import {
  type RemoteHost,
  type RemoteHostOptions,
  remoteHostOver,
} from "../../../src/core/runner-host/remote/connect.js";
import { MachineGone } from "../../../src/core/runner-host/remote/machine-gone.js";
import type {
  RemoteMachine,
  RemoteMachineProvider,
} from "../../../src/core/runner-host/remote/provider.js";
import type { RemoteRunner } from "../../../src/core/runner-host/remote/settings.js";
import { createTreeHost } from "../../../src/core/runner-host/remote/tree-host.js";
import type { RunnerEnvironment } from "../../../src/core/types/runner.js";
import { NO_TRAITS } from "../../../src/core/types/runner-traits.js";
import { inProcessHost } from "../fake-channel.js";

/*
 * Spec 026 D8 (row 026-11): what the tests of a machine shared by several
 * lanes use. Each lane's remote host is served in this process over one
 * remote tree, through a real proxy and tree host, as `startRemoteHost`
 * would start it; the runners here and there answer equal environments.
 */

export const VERSION = "0.0.0-test";

/** The project of each runner's one test file. */
export const PROJECTS: Record<RemoteRunner, string> = {
  vitest: "",
  "node-test": "unit",
  pytest: "py",
  jest: "jest",
};

export const refOf = (runner: RemoteRunner) => ({
  project: PROJECTS[runner],
  path: "test/a.test.ts",
});

const envOf = (runner: RemoteRunner): RunnerEnvironment => ({
  project: PROJECTS[runner],
  runnerName: runner,
  runnerVersion: "1",
  adapterVersion: "1",
  resolvedConfig: "{}",
  files: [],
});

/** A runner's adapter, here or there: equal environments, one closure. */
export function fake(runner: RemoteRunner, run: HostedAdapter["run"]): HostedAdapter {
  return {
    name: runner,
    adapterVersion: "1",
    traits: NO_TRAITS,
    invalidate: async () => ({ recreatedProjects: [] }),
    affected: async () => ({ direct: [], transitive: [] }),
    closure: async (testFile) => ({ testFile, paths: ["src/a.ts", "test/a.test.ts"] }),
    enumerate: async () => [],
    testFiles: async () => [refOf(runner)],
    environment: async () => [envOf(runner)],
    run,
    close: async () => {},
  };
}

/**
 * A `startRemoteHost` whose hosts are served here over the tree at
 * `remoteRoot`, each running with `run`; `closed` gets each host's runner
 * and the time it closed; `admission`, the machine's (row 026-30), else
 * one that admits every run.
 */
export function servedHosts(
  root: string,
  remoteRoot: string,
  run: (options: RemoteHostOptions) => HostedAdapter["run"],
  closed: [string, number][] = [],
  admission?: HostAdmission,
): (options: RemoteHostOptions) => Promise<RemoteHost> {
  return async (options) => {
    const served = inProcessHost(async () => fake(options.runner, run(options)), VERSION, {
      tree: createTreeHost(remoteRoot, () => {}),
      ...(admission === undefined ? {} : { admission }),
    });
    onTestFinished(() => served.channel.kill());
    const host = await remoteHostOver(served.channel, "v-test", {
      target: options.target,
      version: VERSION,
      root,
      runner: options.runner,
      options: options.options,
      policy: options.policy,
    });
    const close = host.adapter.close.bind(host.adapter);
    host.adapter.close = async () => {
      closed.push([options.runner, Date.now()]);
      await close();
    };
    return host;
  };
}

/**
 * Row 026-46: a fake cloud of machines for `shareMachine`, as a provider
 * per kind (`fakeProviderOf`, for a `vi.mock` of `providers/index.js`).
 * `ssh` machines never sleep, any other kind's do (so `command` ones are
 * shareable). `acquire` reuses `request.claimed`, else makes `<kind>:mN`;
 * each call is logged in `calls` as `<call> <id>[ <detail>]`.
 */
export interface FakeCloud {
  readonly calls: string[];
  /** The worktree whose lease the registry held on the claimed machine as `acquire` began. */
  readonly leasedAtAcquire: (string | null)[];
  /** How long a release `unused` takes, ignoring its signal; default none. */
  unusedMs: number;
  /** How many releases `worktree-removed` fail first, as a provider's HTTP 503 would; default none. */
  removalFails: number;
  /** Read at `acquire`: the registry's lease of the claimed machine. */
  leaseOf: (id: string) => string | null;
  /** Row 026-108 S1: machines the provider deleted; their wake throws `MachineGone`. */
  readonly gone: Set<string>;
  /** Machines whose wake fails, as an unreachable API would, with the machine still there. */
  readonly unwakeable: Set<string>;
}

export const cloud: FakeCloud = {
  calls: [],
  leasedAtAcquire: [],
  unusedMs: 0,
  removalFails: 0,
  leaseOf: () => null,
  gone: new Set(),
  unwakeable: new Set(),
};
let made = 0;

/** A fresh fake cloud for the next test. */
export function resetCloud(leaseOf: (id: string) => string | null): void {
  cloud.calls.length = 0;
  cloud.leasedAtAcquire.length = 0;
  cloud.unusedMs = 0;
  cloud.removalFails = 0;
  cloud.leaseOf = leaseOf;
  cloud.gone.clear();
  cloud.unwakeable.clear();
}

function fakeMachine(kind: string, id: string): RemoteMachine {
  return {
    id,
    provider: kind,
    ssh: { destination: id, ssh: "/bin/false" },
    places: { node: "node", cache: ".cache" },
    capabilities: { hasGitRepository: false, sleepOnIdle: kind !== "ssh", ephemeralHostKey: false },
    wake: async () => {
      cloud.calls.push(`wake ${id}`);
      if (cloud.gone.has(id)) throw new MachineGone(`machine ${id} is gone`);
      if (cloud.unwakeable.has(id)) throw new Error(`machine ${id}: HTTP 502`);
    },
    sleep: async () => {
      cloud.calls.push(`sleep ${id}`);
    },
    release: async (reason) => {
      cloud.calls.push(`release ${id} ${reason}`);
      if (reason === "worktree-removed" && cloud.removalFails > 0) {
        cloud.removalFails--;
        throw new Error("HTTP 503 Service Unavailable");
      }
      if (reason === "unused" && cloud.unusedMs > 0) {
        await new Promise((resolve) => setTimeout(resolve, cloud.unusedMs));
      }
    },
  };
}

export function fakeProviderOf(kind: string): RemoteMachineProvider {
  return {
    // Spec 029 D1: the traits of the built-in `ssh` or `command` provider. Written out:
    // importing those modules here would reach the `providers/index.js` this fake mocks.
    sharing: kind === "ssh" ? "never" : "when-sleeps-on-idle",
    template: () => "",
    defaults: { start: "eager", onSlowDisk: "warn" },
    replaceOnSlowDisk: kind !== "ssh",
    kind,
    validate: () => null,
    acquire: async (request) => {
      const { claimed } = request;
      // As Agent37's reuse: a claimed machine the provider deleted is replaced by a new one.
      if (claimed !== undefined && !cloud.gone.has(claimed.id)) {
        cloud.leasedAtAcquire.push(cloud.leaseOf(claimed.id));
        cloud.calls.push(`acquire ${claimed.id} claimed`);
        return fakeMachine(kind, claimed.id);
      }
      const id = `${kind}:m${++made}`;
      cloud.calls.push(`acquire ${id}`);
      return fakeMachine(kind, id);
    },
    reattach: (record) => fakeMachine(kind, record.id),
  };
}
