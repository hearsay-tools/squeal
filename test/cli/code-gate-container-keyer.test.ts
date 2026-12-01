import { afterEach, describe, expect, it, vi } from "vitest";
import { ADAPTERS } from "../../src/cli/code-gate-runners.js";
import type { GateAdapters } from "../../src/core/code/gate/runners.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { git } from "../hash/git-repo.js";
import { edit, ownHomeAndTmp, repo, SLOW } from "./code-gate-fixture.js";
import { keepPolicy } from "./code-gate-keep-kit.js";
import { DOUBLED, NODE_BASE, runMoments } from "./code-gate-moments-kit.js";

/*
 * Spec 020 D20 (row 020-75, review 0.1.709 B2): the stored lookup of a host
 * entry keys with the adapters the run opened, without the adapter of a
 * node:test entry that names a container. So the keys take no environment
 * of that entry and copy no observed row of its project from the main store.
 */

const keyers = vi.hoisted(() => ({
  adapters: [] as (readonly unknown[])[],
  /** Each meta key the keys' bootstrap read from the main store (`observedFrom`). */
  metaRead: [] as string[],
}));

vi.mock("../../src/core/scheduler/daemon-keying.js", async (original) => {
  const actual = await original<typeof import("../../src/core/scheduler/daemon-keying.js")>();
  return {
    ...actual,
    openDaemonKeying: (...args: Parameters<typeof actual.openDaemonKeying>) => {
      const [input] = args;
      keyers.adapters.push(input.adapters);
      const main = input.observedFrom;
      if (main === undefined) return actual.openDaemonKeying(input);
      const meta = new Proxy(main.meta, {
        get(target, key) {
          const value: unknown = Reflect.get(target, key, target);
          if (typeof value !== "function") return value;
          if (key !== "get") return value.bind(target);
          return (name: string) => {
            keyers.metaRead.push(name);
            return target.get(name);
          };
        },
      });
      const observedFrom = new Proxy(main, {
        get(target, key) {
          if (key === "meta") return meta;
          const value: unknown = Reflect.get(target, key, target);
          return typeof value === "function" ? value.bind(target) : value;
        },
      });
      return actual.openDaemonKeying({ ...input, observedFrom });
    },
  };
});

afterEach(() => {
  keyers.adapters.length = 0;
  keyers.metaRead.length = 0;
});

const MIXED: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": keepPolicy("lookup-only", {
    nodeTest: [
      { name: "unit", include: ["test/math.test.mjs"], container: "backend" },
      { name: "host", include: ["test/host.test.mjs"] },
    ],
    containers: { backend: { image: "example:latest" } },
  }),
  "src/host.mjs": "export function triple(x) {\n  return x * 3;\n}\n",
  "test/host.test.mjs":
    'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { triple } from "../src/host.mjs";\n\ntest("triples", () => assert.equal(triple(2), 6));\n',
};

describe("squeal code --base keys a mixed project (row 020-75)", () => {
  it(
    "the keys of a host entry's lookup take the host entry's adapter and not the container entry's",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = repo(MIXED);
      git(root, ["checkout", "-q", "-b", "feature"]);
      edit(root, {
        "src/math.mjs": DOUBLED,
        "src/host.mjs": "export function triple(x) {\n  return x + x + x;\n}\n",
      });
      git(root, ["add", "-A"]);
      git(root, ["commit", "-qm", "feature"]);
      const opened = new Map<string, RunnerAdapter>();
      const adapters: GateAdapters = {
        vitest: ADAPTERS.vitest,
        nodeTest: async (project, options) => {
          const adapter = await ADAPTERS.nodeTest(project, options);
          opened.set(project.name, adapter);
          return adapter;
        },
      };

      // The first run finds no main store and keeps the host file, which creates it.
      const first = await runMoments(root, ["--base", "main", "--json"], { adapters });
      expect(first.code).toBe(3);
      expect(first.log).toContain("run test/host.test.mjs");
      expect([...opened.keys()].sort()).toEqual(["host", "unit"]);
      keyers.adapters.length = 0;
      keyers.metaRead.length = 0;

      // The second reads the host file from the stores: its keys start from the main store's rows.
      const second = await runMoments(root, ["--base", "main", "--json"], { adapters });

      expect(second.code).toBe(3);
      expect(second.log.filter((l) => l.startsWith("run "))).toEqual([]);
      // One keyer for the run; `runMoments` wraps each adapter, so compare by the projects they key.
      expect(keyers.adapters).toHaveLength(1);
      const environments = await Promise.all(
        (keyers.adapters[0] as readonly RunnerAdapter[]).map((a) => a.environment()),
      );
      expect(environments.flat().map((e) => e.project)).toEqual(["host"]);
      expect(keyers.metaRead.filter((key) => key.endsWith(".host")).length).toBeGreaterThan(0);
      expect(keyers.metaRead.filter((key) => key.endsWith(".unit"))).toEqual([]);
    },
  );
});
