import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";
import { readFileSync, readdirSync } from "node:fs";
const root = process.argv[2];
const src = readFileSync(process.argv[3], "utf8");
const names = new Set([...src.split("KNOWN_PLUGINS")[1].split("]);")[0].matchAll(/^ {2}"(.*)",$/gm)].map((m) => m[1]));
const soft = new Set([...src.split("HARMLESS")[1].split("]);")[0].matchAll(/^ {2}"(.*)",$/gm)].map((m) => m[1]));
const req = createRequire(root + "/package.json");
const { createVitest } = await import(pathToFileURL(req.resolve("vitest/node")).href);
process.chdir(root);
const v = await createVitest("test", { watch: false, run: true, root });
console.log("vitest", v.version);
for (const p of v.projects) {
  const all = [p.vite.config, ...Object.values(p.vite.environments).map((e) => e.config)];
  const bad = new Set();
  for (const c of all) {
    for (const g of c.plugins) if (!names.has(g.name)) { const h = Object.entries(g).filter(([k, x]) => x !== undefined && !soft.has(k)).map(([k]) => k); if (h.length) bad.add(`plugin ${g.name}: ${h}`); }
    if (c.resolve.tsconfigPaths) bad.add("tsconfigPaths"); if (c.resolve.preserveSymlinks) bad.add("preserveSymlinks");
    for (const a of c.resolve.alias) if (a.customResolver) bad.add("customResolver " + a.find); else if (String(a.replacement).startsWith("/") && !String(a.replacement).startsWith(root + "/")) bad.add(`alias ${a.find} ${a.replacement}`);
    bad.add("extensions " + c.resolve.extensions);
  }
  console.log("==", p.name, p.vite.config.publicDir, p.vite.config.configFileDependencies); for (const b of bad) console.log("  ", b);
}
await v.close(); process.exit(0);
