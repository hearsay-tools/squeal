import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { mkdirSync, realpathSync, symlinkSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref } from "./helpers.js";
const N = 1000;
const names = ["readlinkSync", "existsSync", "statSync", "realpathSync", "lstatSync"] as const;
for (const install of ["vitest", "vitest-4.1"])
  for (const counted of [false, true])
    it(`${install} ${counted}`, { timeout: 300000 }, async () => {
      const out = mkdtempSync(join(realpathSync(tmpdir()), "cost-"));
      writeFileSync(join(out, "bad.mjs"), "export default (;");
      const head = 'import {it,expect} from "vitest"; it("n",async()=>{let n=0;';
      const many = (p: string) => `${head}for(let i=0;i<${N};i++)await import(/* @vite-ignore */ ${p}).catch(()=>n++);expect(n).toBe(${N})},200000)`;
      const files = {
        "vitest.config.ts": 'export default { test: { include: ["*.test.ts"] } };',
        "warm.test.ts": 'import {it} from "vitest"; it("n",()=>{})',
        "missing.test.ts": many(`"${out}/none"+i+".mjs"`),
        "broken.test.ts": many(`"${out}/bad.mjs?v="+i`),
      };
      const fx = await openFixture("bare", files, (root) => {
        mkdirSync(join(root, "node_modules"), { recursive: true });
        symlinkSync(realpathSync(join(import.meta.dirname, "../../../node_modules", install)), join(root, "node_modules/vitest"));
        return createVitestAdapter({ root, observe: () => true });
      });
      await fx.adapter.run([ref("warm.test.ts")], fx.runOptions());
      const mod = fs as unknown as Record<string, (...a: unknown[]) => unknown>;
      const old = Object.fromEntries(names.map((n) => [n, mod[n]!]));
      for (const file of ["missing.test.ts", "broken.test.ts", "missing.test.ts", "broken.test.ts"]) {
        const calls: Record<string, number> = {}; let spent = 0;
        if (counted) {
          for (const n of names) { const f = old[n]!; mod[n] = Object.assign((...a: unknown[]) => { calls[n] = (calls[n] ?? 0) + 1; const t = performance.now(); try { return f(...a); } finally { spent += performance.now() - t; } }, f); }
          syncBuiltinESMExports();
        }
        const t = performance.now(); const c = process.cpuUsage();
        const report = await fx.adapter.run([ref(file)], fx.runOptions());
        const ms = Math.round(performance.now() - t); const cpu = process.cpuUsage(c);
        if (counted) { Object.assign(mod, old); syncBuiltinESMExports(); }
        console.log("COST", process.env.SIDE, install, file, report.results.map((r) => r.outcome).join(), "ms", ms, "cpu ms", Math.round((cpu.user + cpu.system) / 1000), counted ? JSON.stringify(calls) + " in them ms " + Math.round(spent) : "");
      }
    });
