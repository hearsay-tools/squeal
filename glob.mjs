// Row 032-1094, throwaway: a new file in a folder that a glob lists, with the stable release.
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
const [plugin, vitest] = process.argv.slice(2);
const list = (glob) => `import { expect, it } from "vitest";\nconst all = ${glob};\nit("has one", () => { expect(Object.keys(all)).toEqual(["./d/a.ts"]); });\n`;
const forms = {
  control: list(`import.meta.glob("./d/*.ts")`),
  cast: list(`(import.meta as any).glob("./d/*.ts")`),
  lines: list(`import.meta\n  .glob("./d/*.ts")`),
  comment: `import { expect, it } from "vitest";\nconst name: string = ["b"].join("");\nit("has no b", async () => { let found = true; try { await import(/* one of d */ \`./d/\${name}.ts\`); } catch { found = false; } expect(found).toBe(false); });\n`,
};
forms.template = forms.comment.replace("/* one of d */ ", "");
for (const [name, test] of Object.entries(forms)) {
  const base = `/tmp/g/${vitest}/${name}`, root = `${base}/p`;
  const env = { HOME: `${base}/home`, PATH: process.env.PATH, XDG_RUNTIME_DIR: `${base}/run`, XDG_CACHE_HOME: `${base}/cache`, TMPDIR: `${base}/tmp` };
  for (const d of [env.HOME, env.XDG_RUNTIME_DIR, env.XDG_CACHE_HOME, env.TMPDIR, `${root}/d`]) mkdirSync(d, { recursive: true, mode: 0o700 });
  const run = (cmd, ...args) => { const r = spawnSync(cmd, args, { cwd: root, env, encoding: "utf8" }); return { code: r.status, text: (r.stdout + r.stderr).slice(-1200) }; };
  const squeal = (...a) => run(`${plugin}/bin/squeal`, ...a);
  const write = (f, t) => writeFileSync(`${root}/${f}`, t);
  write("package.json", JSON.stringify({ type: "module", devDependencies: { vitest } })); write("vitest.config.ts", `export default { test: { include: ["*.test.ts"] } };\n`);
  write(".gitignore", "node_modules/\n"); write("squeal.config.json", `{"coverage":{"enabled":false}}`);
  write("g.test.ts", test); write("d/a.ts", "export default 1;\n"); write("other.test.ts", `import { it } from "vitest";\nit("is", () => {});\n`);
  const i = run("npm", "install", "--no-audit", "--no-fund"); if (i.code) throw Error(i.text);
  run("git", "init", "-q", "-b", "main", "."); run("git", "add", "-A"); run("git", "-c", "user.name=p", "-c", "user.email=p@example.test", "commit", "-qm", "base");
  squeal("start"); const before = squeal("run", "--all", "--wait", "90000");
  write("d/b.ts", "export default 2;\n");
  await new Promise((r) => setTimeout(r, 12000));
  const after = squeal("status", "--wait", "30000", "g.test.ts");
  const direct = run("node_modules/.bin/vitest", "run", "g.test.ts");
  console.log(JSON.stringify({ vitest, name, before: before.code, after: after.code, vitestItself: direct.code, verdict: after.code === 0 && direct.code !== 0 ? "WRONG PASS" : after.code !== 0 && direct.code !== 0 ? "right" : "not decided", said: after.text.slice(0, 400), first: before.text.slice(-200) }));
  squeal("stop");
}
