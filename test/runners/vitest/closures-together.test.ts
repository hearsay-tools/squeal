import { mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { RunnerClosure } from "../../../src/core/types/runner.js";
import { type FixtureProject, openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-994: closures that wait in the runner part are walked in one turn of
 * it. A plugin of the fixture holds the transform of `src/<name>.ts` while
 * `hold-<name>` exists and writes `in-<name>` as it comes to it, so a test sees
 * which walks are under way at one time.
 */

const NAMES = ["a", "b", "c"] as const;
const TESTS = NAMES.map((name) => ref(`test/${name}.test.ts`));

const dirs: string[] = [];
// Runs before the fixture's own `afterEach`: a held walk is let go, so a failed test still closes.
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

const imports = (target: string) => `import "./${target}.ts";\nexport const value = 1;\n`;

async function held(...names: readonly string[]) {
  const dir = mkdtempSync(join(tmpdir(), "squeal-032-994-"));
  dirs.push(dir);
  for (const name of names) writeFileSync(join(dir, `hold-${name}`), "");
  const files: Record<string, string> = {
    "vitest.config.ts": [
      'import { existsSync, writeFileSync } from "node:fs";',
      'import { basename } from "node:path";',
      'import { setTimeout as delay } from "node:timers/promises";',
      `const dir = ${JSON.stringify(dir)};`,
      "export default {",
      '  test: { include: ["test/**/*.test.ts"] },',
      "  plugins: [{",
      '    name: "holds",',
      "    async transform(_: string, id: string) {",
      '      if (!id.includes("/src/") || !existsSync(dir)) return;',
      '      const name = basename(id, ".ts");',
      // biome-ignore lint/suspicious/noTemplateCurlyInString: the fixture's own template
      "      writeFileSync(`${dir}/in-${name}`, '');",
      // biome-ignore lint/suspicious/noTemplateCurlyInString: the fixture's own template
      "      while (existsSync(`${dir}/hold-${name}`)) await delay(5);",
      "    },",
      "  }],",
      "};",
      "",
    ].join("\n"),
    "src/shared.ts": "export const shared = 1;\n",
    "src/wrong.ts": "export const wrong = 1;\n",
  };
  for (const name of NAMES) {
    files[`src/${name}.ts`] = imports("shared");
    files[`test/${name}.test.ts`] = [
      'import { expect, it } from "vitest";',
      `import { value } from "../src/${name}.ts";`,
      'it("is one", () => expect(value).toBe(1));',
      "",
    ].join("\n");
  }
  const fx = await openFixture("basic", files);
  const under = () => readdirSync(dir).filter((name) => name.startsWith("in-"));
  const release = (name: string) => rmSync(join(dir, `hold-${name}`), { force: true });
  return { fx, under, release };
}

const closures = (fx: FixtureProject) =>
  Promise.all(TESTS.map((testFile) => fx.adapter.closure(testFile)));

const reaches = (closure: RunnerClosure | undefined, path: string) => closure?.paths.includes(path);

describe("vitest adapter: closures that wait are walked together (032-994)", SLOW, () => {
  it("has the walk of every waiting closure under way at one time", async () => {
    const { fx, under, release } = await held(...NAMES);
    const asked = closures(fx);
    await expect.poll(under, { timeout: 20_000 }).toEqual(["in-a", "in-b", "in-c"]);
    for (const name of NAMES) release(name);
    const together = await asked;
    for (const [i, name] of NAMES.entries()) {
      expect(together[i]?.testFile).toEqual(TESTS[i]);
      expect(reaches(together[i], `src/${name}.ts`)).toBe(true);
      expect(reaches(together[i], "src/shared.ts")).toBe(true);
    }
    // One after the other, on the same instance and with nothing to walk for the first time.
    for (const [i, testFile] of TESTS.entries()) {
      expect(await fx.adapter.closure(testFile)).toEqual(together[i]);
    }
  });

  it("answers a closure asked before an edit without it, and one asked after it with it", async () => {
    const { fx } = await held();
    await closures(fx);
    fx.write("src/b.ts", imports("wrong"));
    const [before, , after] = await Promise.all([
      closures(fx),
      fx.adapter.invalidate([{ path: "src/b.ts", kind: "change" }]),
      closures(fx),
    ]);
    expect(before.map((closure) => reaches(closure, "src/wrong.ts"))).toEqual([
      false,
      false,
      false,
    ]);
    expect(after.map((closure) => reaches(closure, "src/wrong.ts"))).toEqual([false, true, false]);
  });

  it("walks again what it walked beside a touch, as when each waited for its turn", async () => {
    const { fx, under, release } = await held("a", "b", "c");
    const right = fx.read("src/b.ts");
    fx.write("src/b.ts", imports("wrong"));
    const asked = closures(fx);
    await expect.poll(under, { timeout: 20_000 }).toContain("in-b");
    // The walk under way has read bytes that nothing but this touch tells of.
    fx.write("src/b.ts", right);
    await fx.adapter.invalidate([{ path: "src/b.ts", kind: "touch" }]);
    for (const name of NAMES) release(name);
    expect((await asked).map((closure) => reaches(closure, "src/wrong.ts"))).toEqual([
      false,
      false,
      false,
    ]);
  });
});
