import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { OWN_WALKS_TABLE } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import { writeInstall } from "../keys/install.js";
import { type CatchUpFile, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";

// Review 0.1.785 B1 (row 025-49 repair): a legal runner whose project-import
// resolution depends on an installed package. Real store, keying, dependency
// fingerprints, scheduler, and naturally recorded results. The own-walk view
// holds the whole installed fingerprint, so restoring v2 moves the view and the
// file is walked. The control deletes the own-walk records first: walked too.
const T = "test/a.test.ts";
const X = "src/x.ts";
const Y = "src/y.ts";
const NOISE = "src/runtime-noise.ts";
const FILES: CatchUpFile[] = [{ path: T, ms: 1, imports: [] }];

it.each([
  { name: "with its own-walk record", dropOwn: false },
  { name: "control: own-walk records deleted", dropOwn: true },
])(
  "an installed-package change cannot reuse an own-walk proof at a different key ($name)",
  { timeout: 60000 },
  async ({ dropOwn }) => {
    const repo = catchUpRepo(FILES, []);
    mkdirSync(join(repo.main, "src"), { recursive: true });
    const install = (version: string) =>
      writeInstall(repo.main, {
        "node_modules/ext": { version },
      });
    let version = "2.0.0";
    const start = async () => {
      let walked = 0;
      const side = catchUpSide(repo, repo.main, {
        files: FILES,
        hostSlots: 1,
        policy: { baseline: { onStart: "lookup-only" } },
        wrapRunner: (runner) => {
          const env = runner.environment.bind(runner);
          runner.environment = async () =>
            (await env()).map((e) => ({ ...e, packages: { imports: [], builtins: [] } }));
          runner.closure = async (testFile) => {
            walked++;
            return { testFile, paths: [T, NOISE, version === "2.0.0" ? X : Y] };
          };
          if (version === "2.0.0" && existsSync(join(repo.main, X))) runner.failing.add(T);
          return runner;
        },
      });
      await side.scheduler.start();
      await side.quiet();
      return { side, walks: () => walked };
    };
    // Old pass on v2 while X is absent. Its absent candidates enter no key.
    install(version);
    const emptyV2 = await start();
    await emptyV2.side.scheduler.requestFullSuite();
    await expect.poll(() => emptyV2.side.current(T)).toBe(true);
    await emptyV2.side.quiet();
    const keyV2 = emptyV2.side.store.testFileKeys.list(emptyV2.side.worktreeId)[0]?.key;
    expect(emptyV2.side.store.knownStates.list(emptyV2.side.worktreeId)[0]?.outcome).toBe("pass");
    await emptyV2.side.scheduler.close();
    emptyV2.side.stopBeat();

    // v1 resolves a different absent candidate. It cannot see X, which now exists.
    version = "1.0.0";
    install(version);
    writeFileSync(join(repo.main, X), "export const x = 2;\n");
    const v1 = await start();
    await v1.side.scheduler.requestFullSuite();
    await expect.poll(() => v1.side.current(T)).toBe(true);
    await v1.side.quiet();
    await v1.side.scheduler.close();
    v1.side.stopBeat();
    const record = await start();
    expect(record.walks()).toBeGreaterThan(0);
    const conn = connectionOf(record.side.store);
    const own = conn.get(`SELECT key FROM ${OWN_WALKS_TABLE} WHERE path = ?`, T);
    expect(own).not.toBeNull();
    expect(keyV2).toBeDefined();
    expect(own?.key).not.toBe(keyV2);
    await record.side.scheduler.close();
    record.side.stopBeat();

    if (dropOwn) conn.db.exec(`DELETE FROM ${OWN_WALKS_TABLE}`);
    // Restore v2. A real walk now includes X and its run would fail.
    version = "2.0.0";
    install(version);
    const changed = await start();
    const states = changed.side.store.knownStates.list(changed.side.worktreeId);
    const key = changed.side.store.testFileKeys.list(changed.side.worktreeId)[0]?.key;
    const seen = JSON.stringify({
      walks: changed.walks(),
      keyV2,
      recordKey: own?.key,
      key,
      states: states.map((s) => ({ outcome: s.outcome, validity: s.validity })),
      actualRunnerFails: changed.side.runner.failing.has(T),
    });
    expect(
      changed.side.current(T) && states.every((s) => s.outcome === "pass") && changed.walks() === 0,
      `must not present the old pass as current without walking the changed dependency graph: ${seen}`,
    ).toBe(false);
    expect(changed.walks(), seen).toBe(1);
    expect(key, seen).not.toBe(keyV2);
    await changed.side.scheduler.close();
    changed.side.stopBeat();
  },
);
