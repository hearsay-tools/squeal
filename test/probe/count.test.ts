import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { it } from "vitest";
import type { Vitest } from "vitest/node";
import { WorktreePaths } from "../../src/core/fs/worktree-paths.js";
import type { RunnerClosure } from "../../src/core/types/runner.js";
import { VitestAdapter } from "../../src/runners/vitest/adapter.js";
import { loadVitest, type VitestNode } from "../../src/runners/vitest/load.js";

// How many lists a plain new source file would keep, and whether those are what a new reading gives.
const root = process.env.PROBE_ROOT ?? "";
const added = (process.env.PROBE_FILES ?? "").split(" ");
const exclude = JSON.parse(process.env.PROBE_EXCLUDE ?? "[]") as string[];
const say = (o: unknown) => console.log(`KEEP ${JSON.stringify(o)}`);

it("counts", { timeout: 1_500_000 }, async () => {
  const paths = new WorktreePaths(root as never);
  const node = await loadVitest(root as never);
  let instance: Vitest | null = null;
  const createVitest = async (...args: unknown[]) => {
    instance = await (node.createVitest as (...a: unknown[]) => Promise<Vitest>)(...args);
    return instance;
  };
  const adapter = new VitestAdapter(
    paths,
    { ...node, createVitest } as unknown as VitestNode,
    (t) => say({ note: t }),
    undefined, undefined, undefined, undefined, undefined,
    () => exclude,
  );
  const files = await adapter.testFiles();
  const read = async (): Promise<[RunnerClosure[], number]> => {
    const at = Date.now();
    const out: RunnerClosure[] = [];
    let n = 0;
    await Promise.all(Array.from({ length: 32 }, async () => {
      while (n < files.length) {
        const i = n++;
        out[i] = await adapter.closure(files[i] as never);
      }
    }));
    return [out, Date.now() - at];
  };
  let [lists, ms] = await read();
  const vitest = instance as unknown as Vitest;
  say({ files: files.length, ms, projects: vitest.projects.map((p) => p.name),
    modules: Math.round(lists.reduce((n, l) => n + (l.imports?.length ?? 0), 0) / lists.length) });

  // What each project says of its walks, and which plugins it has.
  const envs = await adapter.environment();
  const walks = new Map(envs.map((e) => [e.project, (e as { walks?: { targets: string[]; folders: string[] } }).walks]));
  for (const p of vitest.projects) say({ project: p.name, walks: walks.get(p.name) !== undefined,
    plugins: walks.get(p.name) ? undefined : p.vite.config.plugins.map((x) => x.name).filter((n) => !/^(vite|vitest|builtin):/.test(n)),
    tsconfigPaths: p.vite.config.resolve.tsconfigPaths, symlinks: p.vite.config.resolve.preserveSymlinks });
  const child = spawn(process.env.JUDGE as string, ["judges", "--ignored", "--nocapture"], { stdio: ["pipe", "pipe", "inherit"] });
  const said = await new Promise<string>((r) => {
    createInterface({ input: child.stdout }).on("line", (l) => { const at = l.indexOf("JUDGED "); if (at >= 0) r(l.slice(at + 7)); });
    child.stdin.write(`${JSON.stringify({ root, environments: envs, closures: lists })}\n`);
    child.stdin.end();
  });
  const each = said.split("|");
  const lost: Record<string, number[]> = {};
  for (const [n, l] of lists.entries()) {
    const c = (lost[l.testFile.project] ??= [0, 0, 0]);
    c[0]++;
    if (each[n] === "-") c[1]++; else if (each[n]?.endsWith("!")) c[2]++;
  }
  const out = each.filter((e) => e === "-" || e.endsWith("!")).length;
  say({ code: process.env.CODE, lists: lists.length, SHAREABLE: said === "null" ? null : lists.length - out, "project: lists, undecided, lost": lost });
  const nm = new Map<string, string>();
  for (const p of vitest.projects) for (const a of p.vite.config.resolve.alias) if (String(a.replacement).includes("/node_modules/")) nm.set(String(a.find), String(a.replacement).replace(/^.*\/node_modules\//, "nm/"));
  say({ aliasesIntoNodeModules: [...nm] });
  await adapter.close();
});
