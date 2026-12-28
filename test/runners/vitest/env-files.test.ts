import { chmodSync, mkdirSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { type FixtureProject, openFixture, outcomes, ref, SLOW } from "./helpers.js";

/*
 * Row 032-1096: Vite reads `.env`, `.env.local`, `.env.<mode>` and
 * `.env.<mode>.local` once, as an instance starts, and a config's own
 * `loadEnv` does so too. Each decides for every test file of the project.
 */

const TEST = "test/value.test.ts";
const FILE = [ref(TEST)];

/** Every form gives the test the value; it passes when that is `good`. */
const reads = (value: string) =>
  `import { expect, it } from "vitest";\nit("value", () => expect(${value}).toBe("good"));\n`;
const loaded = (options: string) =>
  `import { loadEnv } from "vite";
import { defineConfig } from "vitest/config";
export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, import.meta.dirname, "");
  return { test: { include: ["test/*.test.ts"] }, ${options} };
});
`;
const FORMS = {
  "import.meta.env": { [TEST]: reads("import.meta.env.VITE_ROW_1096") },
  "loadEnv for test.env": {
    [TEST]: reads("process.env.GIVEN_1096"),
    "vitest.config.ts": loaded("").replace(
      'include: ["test/*.test.ts"]',
      'include: ["test/*.test.ts"], env: { GIVEN_1096: env.VITE_ROW_1096 ?? "" }',
    ),
  },
  "loadEnv for define": {
    [TEST]: `declare const GIVEN_1096: string;\n${reads("GIVEN_1096")}`,
    "vitest.config.ts": loaded('define: { GIVEN_1096: JSON.stringify(env.VITE_ROW_1096 ?? "") }'),
  },
} as const;
const good = "VITE_ROW_1096=good\n";
const bad = "VITE_ROW_1096=bad\n";

const run = async (fx: FixtureProject) => outcomes(await fx.adapter.run(FILE, fx.runOptions()));
const environment = async (fx: FixtureProject) => {
  const [first] = await fx.adapter.environment();
  if (first === undefined) throw new Error("no environment");
  return first;
};
const env = (names: readonly string[]) => names.filter((name) => name.includes(".env"));
const FOUR = [".env", ".env.local", ".env.test", ".env.test.local"];

/** An adapter over the Vitest installed here as `install`. */
const over = (install: string) => (root: string) => {
  mkdirSync(join(root, "node_modules"), { recursive: true });
  const at = realpathSync(join(import.meta.dirname, "../../../node_modules", install));
  symlinkSync(at, join(root, "node_modules/vitest"));
  return createVitestAdapter({ root });
};

// Vitest 4 copies each value into its own process, where Vite then finds it before the file's.
describe.each(["vitest", "vitest-4.1"])("%s: env files (row 032-1096)", SLOW, (install) => {
  for (const [form, files] of Object.entries(FORMS)) {
    for (const name of [".env", ".env.test.local"]) {
      it(`${form}: an edit, a deletion and a creation of ${name} replace the instance`, async () => {
        const fx = await openFixture("basic", { ...files, [name]: good }, over(install));
        expect(await run(fx)).toEqual(["pass"]);
        const steps = [
          ["change", bad, "fail"],
          ["change", good, "pass"],
          ["delete", null, "fail"],
          ["add", good, "pass"],
        ] as const;
        for (const [kind, text, outcome] of steps) {
          if (text === null) fx.remove(name);
          else fx.write(name, text);
          const told = await fx.adapter.invalidate([{ path: name, kind }]);
          expect(told.recreatedProjects).toEqual([""]);
          expect(await run(fx)).toEqual([outcome]);
        }
      });
    }
  }
});

describe("vitest adapter: env files (row 032-1096)", SLOW, () => {
  it.skipIf(process.getuid?.() === 0 || process.platform === "win32")(
    "an unreadable ignored env file matters only in the resolved mode",
    async () => {
      const denied = (name: string) =>
        openFixture("basic", { [name]: good, ".gitignore": "*.local\n" }, (root) => {
          chmodSync(join(root, name), 0);
          return createVitestAdapter({ root });
        });
      const fx = await denied(".env.production.local");
      expect((await environment(fx)).optionalFiles).toEqual(FOUR);
      await expect(denied(".env.test.local")).rejects.toThrow(/EACCES/);
    },
  );

  it("keys the files that are there, and names the others in no hash", async () => {
    const fx = await openFixture("basic", { ".env.local": good });
    const one = await environment(fx);
    expect(env(one.files)).toEqual([".env.local"]);
    expect(one.optionalFiles).toEqual(FOUR);
    fx.remove(".env.local");
    await fx.adapter.invalidate([{ path: ".env.local", kind: "delete" }]);
    const none = await environment(fx);
    expect(env(none.files)).toEqual([]);
    expect(none.optionalFiles).toEqual(FOUR);
  });

  it("follows envDir, and looks in the root too, for a config that asks there", async () => {
    const fx = await openFixture("basic", {
      "vitest.config.ts":
        'export default { envDir: "settings", test: { include: ["test/*.test.ts"] } };\n',
      "settings/.env.test": good,
      [TEST]: reads("import.meta.env.VITE_ROW_1096"),
    });
    expect(await run(fx)).toEqual(["pass"]);
    const { files, optionalFiles } = await environment(fx);
    expect(env(files)).toEqual(["settings/.env.test"]);
    expect(optionalFiles).toEqual(expect.arrayContaining([".env.test", "settings/.env.local"]));
    fx.write("settings/.env.test", bad);
    await fx.adapter.invalidate([{ path: "settings/.env.test", kind: "change" }]);
    expect(await run(fx)).toEqual(["fail"]);
  });

  it("names the file that a link leads to, and follows its edits", async () => {
    const tree = { ...FORMS["import.meta.env"], "conf/shared.env": good };
    const fx = await openFixture("basic", tree, (root) => {
      symlinkSync("conf/shared.env", join(root, ".env"));
      return createVitestAdapter({ root });
    });
    const { files, optionalFiles } = await environment(fx);
    expect(env(files)).toEqual([".env", "conf/shared.env"]);
    expect(optionalFiles).toContain("conf/shared.env");
    expect(await run(fx)).toEqual(["pass"]);
    fx.write("conf/shared.env", bad);
    await fx.adapter.invalidate([{ path: "conf/shared.env", kind: "change" }]);
    expect(await run(fx)).toEqual(["fail"]);
  });

  it("an edit reaches every test file of the project", async () => {
    const fx = await openFixture("basic", { ".env": good });
    const all = await fx.adapter.testFiles();
    const { direct, transitive } = await fx.adapter.affected([".env"]);
    expect([...direct, ...transitive]).toHaveLength(all.length);
  });

  it("runs the bytes on disk when no revision named the edit", async () => {
    const edits = [
      { before: good, after: bad, outcome: "fail" },
      { before: null, after: good, outcome: "pass" },
    ];
    for (const { before, after, outcome } of edits) {
      const files = { ...FORMS["import.meta.env"], ...(before === null ? {} : { ".env": before }) };
      const fx = await openFixture("basic", files, async (root) => {
        const adapter = await createVitestAdapter({ root });
        writeFileSync(join(root, ".env"), after);
        return adapter;
      });
      expect(await run(fx)).toEqual([outcome]);
    }
  });

  it("keeps the instance when no env file is there or moves", async () => {
    const notes: string[] = [];
    let starts = 0;
    const fx = await openFixture("basic", FORMS["import.meta.env"], (root) =>
      createVitestAdapter({ root, note: (text) => notes.push(text), optimizer: () => starts++ }),
    );
    await run(fx);
    await run(fx);
    expect(starts).toBe(1);
  });
});
