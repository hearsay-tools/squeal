import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { expect, it } from "vitest";
import { committed, scratch, VITEST, writeFiles } from "../../ci/fixture.js";
import { settled } from "../../ci/settled.js";
import { git } from "../../hash/git-repo.js";
import { squealBin } from "../../helpers/squeal-bin.js";

const bin = squealBin();

// 032-1185: the new file cannot be in the first run's imports. Only the listing can change.
it.skipIf(!bin).each([
  ["*.ts", ""],
  ["**/*.ts", "nested/"],
])(
  "ci select runs a glob reader when a new match joins %s",
  (glob, subdir) => {
    const dir = scratch("ci-glob");
    const file = "test/registry.test.ts";
    const cwd = committed(dir, {
      "package.json": JSON.stringify({ name: "glob-import", private: true, type: "module" }),
      "vitest.config.ts": "export default {test:{include:['test/**/*.test.ts']}};\n",
      [`src/plugins/${subdir}kept.ts`]: "export const name = 'kept';\n",
      "src/registry.ts": `const plugins = import.meta.glob('./plugins/${glob}', { eager: true });
export const count = Object.keys(plugins).length;\n`,
      [file]: `import { expect, it } from 'vitest';
import { count } from '../src/registry.ts';
it('counts one', () => expect(count).toBe(1));\n`,
    });
    const ci = (...args: string[]) =>
      execFileSync(bin as string, ["ci", ...args], {
        cwd,
        env: settled({ HOME: dir, PATH: process.env.PATH, TMPDIR: dir }),
        encoding: "utf8",
        timeout: 25_000,
      });
    const parts = join(dir, "parts");
    const bundle = join(dir, "results.json.gz");
    ci("record", "--out", parts, "--", process.execPath, VITEST, "run", "--update=none");
    ci("export", "--parts", parts, "--out", bundle);
    const select = (base: string) => JSON.parse(ci("select", "--base", base, "--export", bundle));
    expect(select("HEAD")).toMatchObject({ full: false, projects: [{ kept: [file] }] });
    writeFiles(cwd, { [`src/plugins/${subdir}new.ts`]: "export const name = 'new';\n" });
    git(cwd, ["add", "."]);
    git(cwd, ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "add plugin"]);
    expect(select("HEAD^")).toMatchObject({
      full: false,
      projects: [{ kept: [], selected: [{ path: file, reason: "listing" }] }],
    });
  },
  60_000,
);
