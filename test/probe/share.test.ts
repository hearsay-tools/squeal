import { execFileSync, spawn } from "node:child_process";
import { appendFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, posix } from "node:path";
import { createInterface } from "node:readline";
import { it } from "vitest";
import { WorktreePaths } from "../../src/core/fs/worktree-paths.js";
import type { RunnerClosure } from "../../src/core/types/runner.js";
import { VitestAdapter } from "../../src/runners/vitest/adapter.js";
import { loadVitest } from "../../src/runners/vitest/load.js";
import { chance, content, EXTS, make as project, NAMES, pick, somePath } from "./gen.js";

const say = (o: unknown) => appendFileSync(process.env.FUZZ_OUT as string, `FUZZ ${JSON.stringify(o)}\n`);

const child = spawn(process.env.JUDGE as string, ["judges", "--ignored", "--nocapture"], { stdio: ["pipe", "pipe", "inherit"] });
const answers: ((l: string) => void)[] = [];
createInterface({ input: child.stdout }).on("line", (l) => { const at = l.indexOf("JUDGED "); if (at >= 0) answers.shift()?.(l.slice(at + 7)); });
const judge = (q: object) => new Promise<string>((r) => { answers.push(r); child.stdin.write(`${JSON.stringify(q)}\n`); });

const text = (l: RunnerClosure) => JSON.stringify({ ...l, paths: [...l.paths].sort(),
  imports: [...(l.imports ?? [])].map((i) => JSON.stringify(i)).sort(),
  packages: l.packages && { imports: l.packages.imports.map((i) => JSON.stringify(i)).sort(), builtins: [...l.packages.builtins].sort() },
  globs: ((l as { globs?: unknown[] }).globs ?? []).map((g) => JSON.stringify(g)).sort() });

it("compares", { timeout: 1_500_000 }, async () => {
  const end = Date.now() + Number(process.env.FUZZ_SECONDS ?? 200) * 1000;
  const sum = { projects: 0, steps: 0, compared: 0, shareable: 0, taken: 0, changed: 0, WRONG: 0, hotOnly: 0, nothing: 0, threw: 0 };
  let shown = 0;
  // An installation of its own, as nothing compares a package outside. One place
  // for all projects, so that Vitest is loaded once.
  const root = realpathSync(mkdtempSync(join(tmpdir(), "fz-")));
  mkdirSync(join(root, "node_modules"));
  for (const m of [".pnpm", "vitest", "vite", "@vitest"]) if (existsSync(join(process.cwd(), "node_modules", m))) execFileSync("cp", ["-al", join(process.cwd(), "node_modules", m), join(root, "node_modules", m)]);
  while (Date.now() < end) {
    try {
      const put = project(root);
      const paths = new WorktreePaths(root as never);
      const make = async () => new VitestAdapter(paths, await loadVitest(root as never), () => {});
      const adapter = await make();
      const read = async (a: VitestAdapter) => {
        const files = (await a.testFiles()).toSorted((x, y) => (x.path < y.path ? -1 : 1));
        return Promise.all(files.map((f) => a.closure(f)));
      };
      let lists = await read(adapter);
      const environments = await adapter.environment();
      const ask = (closures: RunnerClosure[]) => judge({ root, environments, closures });
      let had = await ask(lists);
      sum.projects++;
      for (let step = 0; step < 14 && Date.now() < end; step++) {
        const done: { path: string; kind: "add" | "change" | "delete" }[] = [];
        for (let n = pick([1, 1, 1, 2, 3]); n > 0; n--) {
          const named = () => pick((pick(lists).paths as string[]).filter((x) => !/^(t|__snap)/.test(x) && !x.endsWith("package.json")).concat(somePath()));
          let p = somePath();
          const twice = chance(0.3) ? lists.flatMap((l) => l.paths as string[]).filter((x) => /\.[cm]?jsx?\.[a-z]+$/.test(x)) : [];
          if (twice.length > 0) {
            const t = twice.filter((x) => existsSync(join(root, x))).concat(pick(twice));
            const one = pick(t);
            p = existsSync(join(root, one)) ? one.replace(/\.[cm]?jsx?\.[a-z]+$/, pick([".ts", ".tsx", ".js.ts", ".js"])) : one;
          } else if (chance(0.6)) {
            const near = named();
            p = chance(0.35) ? near : chance(0.2) ? near.replace(/(\.[cm]?jsx?)?(\.[a-z]+)?$/, pick(EXTS)) : chance(0.6) ? near.replace(/(\.[a-z]+)?$/, pick(EXTS)) : chance(0.5) ? `${near.replace(/\.[a-z]+$/, "")}/${pick(NAMES)}.ts` : posix.dirname(near) === "." ? p : `${posix.dirname(near)}${pick([".ts", ".js"])}`;
          }
          const at = join(root, p);
          try {
            const was = lstatSync(at, { throwIfNoEntry: false });
            if (was === undefined) { put(p, content(p)); done.push({ path: paths.toRelative(realpathSync(at) as never) as string, kind: "add" }); }
            else if (was.isFile()) { const path = paths.toRelative(realpathSync(at) as never) as string; rmSync(at); if (chance(0.7)) done.push({ path, kind: "delete" }); else { put(p, content(p)); done.push({ path, kind: "change" }); } }
          } catch {}
        }
        if (done.length === 0) continue;
        sum.steps++;
        const before = lists;
        const here = await ask(before);
        await adapter.invalidate(done.map((d) => ({ path: d.path as never, kind: d.kind })));
        lists = await read(adapter);
        if (here === "null" || had === "null") sum.nothing++;
        else {
          const [was, is] = [had.split("|"), here.split("|")];
          let fresh: RunnerClosure[] | undefined;
          for (const [n, l] of before.entries()) {
            sum.compared++;
            if (was[n] === "-" || was[n]?.endsWith("!")) continue;
            sum.shareable++;
            const now = lists[n] as RunnerClosure;
            const other = text(now) !== text(l);
            if (other) sum.changed++;
            if (was[n] !== is[n]) continue;
            sum.taken++;
            if (!other) continue;
            if (fresh === undefined) { const cold = await make(); fresh = await read(cold); await cold.close(); }
            const truth = fresh[n] as RunnerClosure;
            if (text(truth) === text(l)) { sum.hotOnly++; continue; }
            sum.WRONG++;
            if (shown++ < 6) {
              const diff = (a: readonly string[], b: readonly string[]) => a.filter((x) => !b.includes(x)).slice(0, 6);
              say({ WRONG: l.testFile.path, done, gone: diff(l.paths, truth.paths), came: diff(truth.paths, l.paths), packages: [l.packages, truth.packages],
                imports: (truth.imports ?? []).filter((i) => !(l.imports ?? []).some((j) => JSON.stringify(i) === JSON.stringify(j))),
                sources: Object.fromEntries((l.paths as string[]).filter((p) => existsSync(join(root, p)) && lstatSync(join(root, p)).isFile()).slice(0, 12).map((p) => [p, readFileSync(join(root, p), "utf8").slice(0, 400)])),
                src: readdirSync(join(root, "src"), { withFileTypes: true }).map((e) => e.name + (e.isSymbolicLink() ? "@" : e.isDirectory() ? "/" : "")) });
            }
          }
        }
        had = await ask(lists);
      }
      await adapter.close();
    } catch (e) {
      if (sum.threw++ < 3) say({ threw: String((e as Error).stack).slice(0, 700) });
    }
    for (const name of readdirSync(root)) if (name !== "node_modules") rmSync(join(root, name), { recursive: true, force: true });
    for (const name of readdirSync(join(root, "node_modules"))) if (![".pnpm", "vitest", "vite", "@vitest"].includes(name)) rmSync(join(root, "node_modules", name), { recursive: true, force: true });
  }
  rmSync(root, { recursive: true, force: true });
  say(sum);
  child.stdin.end();
});
