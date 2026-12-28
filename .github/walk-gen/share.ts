// Throwaway (032-1082): which test files of a real repository could take over a stored walk?
// node share.ts <adapter.mjs> <root> <out.json>
import { existsSync, lstatSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
const [adapterFile, root, out] = process.argv.slice(2) as string[];
process.chdir(root!);
const { createVitestAdapter } = await import(adapterFile!);
const node = await import(realpathSync(join(root!, "node_modules/vitest/dist/node.js")));
const v = await node.createVitest("test", { root, watch: false, run: false });
const projects: Record<string, any> = {};
for (const p of v.projects) {
  const c = p.vite.config;
  const always: string[] = [], notes: string[] = [];
  const resolving = c.plugins.filter((x: any) => x.resolveId && !/^(vite:|vitest[:/]|rolldown|builtin:|native:|alias$)/i.test(x.name));
  for (const x of resolving) notes.push(`plugin ${x.name} ${JSON.stringify(x.resolveId.filter ?? null, (_, y) => (y instanceof RegExp ? String(y) : y))}`);
  if (resolving.length) always.push("plugin");
  if (c.resolve.tsconfigPaths) always.push("tsconfigPaths");
  if (c.resolve.preserveSymlinks) always.push("preserveSymlinks");
  if (c.resolve.extensions.some((e: string) => e.split(".").length > 2)) always.push("extension");
  const own = c.resolve.alias.filter((a: any) => !/vite\/|@vite|vitest/.test(`${a.find}${a.replacement}`));
  const file = (a: any) => /\.[a-z]+$/.test(a.replacement);
  if (own.some((a: any) => a.customResolver || !file(a))) always.push("alias not to one file");
  const groups = own.filter((a: any) => /\$\d|\$&/.test(a.replacement));
  if (groups.length) always.push("alias group");
  projects[p.name] = { always, notes, aliases: own.length, groups: groups.map((a: any) => `${a.find} -> ${relative(root!, a.replacement)}`), notFile: own.filter((a: any) => !file(a)).map((a: any) => `${a.find} -> ${relative(root!, a.replacement)}`), files: 0, byFile: {}, taken: 0, takenIfGroupsCount: 0, takenIfPluginsCount: 0, paths: 0 };
}
await v.close();
const adapter = await createVitestAdapter({ root });
const files = await adapter.testFiles();
const kinds = new Map<string, string>();
const kindOf = (from: string, name: string) => { const k = `${from}\0${name}`; let kind = kinds.get(k); if (kind) return kind; kind = "missing";
  for (let d = from; ; d = dirname(d)) { const at = join(root!, d, "node_modules", name); try { const l = lstatSync(at).isSymbolicLink(); kind = !l ? "installed" : /\/node_modules\//.test(relative(root!, realpathSync(at)) + "/") || relative(root!, realpathSync(at)).startsWith("node_modules/") ? "installed" : "workspace"; break; } catch {} if (d === "." || d === "" || d === "/") break; }
  kinds.set(k, kind); return kind; };
const stars = new Map<string, boolean>();
const several = (dir: string): boolean => { let s = stars.get(dir); if (s !== undefined) return s; s = false;
  try { const m = JSON.parse(readFileSync(join(root!, dir, "package.json"), "utf8"));
    const look = (x: any, star: boolean): boolean => (!x || typeof x !== "object" ? false : star ? true : Object.entries(x).some(([k, y]) => look(y, k.includes("*"))));
    s = look(m.exports, false) || look(m.imports, false); if (m.imports) (globalThis as any).hash = [...((globalThis as any).hash ?? []), dir]; } catch {}
  if (!s && dir !== ".") s = several(dirname(dir)); stars.set(dir, s); return s; };
const examples: Record<string, unknown[]> = {};
const t = performance.now(); let n = 0;
for (const f of files) {
  const p = projects[f.project] ?? Object.values(projects)[0];
  const why = new Set<string>();
  const seen = (w: string, x: unknown) => { why.add(w); if ((examples[w] ??= []).length < 12) examples[w]!.push([f.path, x]); };
  let c: any; try { c = await adapter.closure(f); } catch (e) { seen("walk failed", String(e).slice(0, 200)); }
  if (c) {
    p.paths += c.paths.length;
    if (c.imports === undefined || c.incomplete) seen("incomplete", Object.keys(c)); if (c.globs?.length) seen("globs", c.globs.slice(0, 2));
    for (const { from, name } of c.packages?.imports ?? []) { const k = kindOf(from, name); if (k !== "installed") seen(`package ${k}`, [from, name]); }
    const own = new Set((c.imports ?? []).map((i: any) => i.path));
    for (const i of c.imports ?? []) for (const x of [...i.static, ...i.dynamic]) if (!own.has(x)) seen(existsSync(join(root!, x)) ? "source without entry, exists" : "source missing", [i.path, x]);
    if (!own.has(f.path)) seen("root without entry", 0);
    if (c.paths.some((x: string) => !x.startsWith("node_modules/") && several(dirname(x)))) seen("pattern", c.paths.find((x: string) => several(dirname(x))));
  }
  p.files++; for (const w of why) p.byFile[w] = (p.byFile[w] ?? 0) + 1;
  const hard = (l: string[]) => why.size === 0 && l.length === 0;
  if (hard(p.always)) p.taken++; if (hard(p.always.filter((a: string) => a !== "alias group"))) p.takenIfGroupsCount++; if (hard(p.always.filter((a: string) => a !== "alias group" && a !== "plugin"))) p.takenIfPluginsCount++;
  if (++n % 200 === 0) console.log(n, "of", files.length, Math.round((performance.now() - t) / 1000), "s");
}
await adapter.close();
const r = { vitest: node.version ?? JSON.parse(readFileSync(join(root!, "node_modules/vitest/package.json"), "utf8")).version, files: files.length, projects, manifestsWithImports: [...new Set((globalThis as any).hash ?? [])], examples };
writeFileSync(out!, JSON.stringify(r, null, 1)); console.log(JSON.stringify({ ...r, examples: undefined }, null, 1)); for (const [k, l] of Object.entries(examples)) console.log(k, JSON.stringify(l.slice(0, 5)));
process.exit(0);
