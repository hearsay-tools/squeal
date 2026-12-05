// Throwaway probe (row 025-47): copy the CLI bundle with the store
// connection's `get` and `all` timed by SQL text; the totals go to the file
// named by SQL_TIMING_OUT at exit. Usage: node patch-sql-timing.mjs <bundle> <out bundle>
import { readFileSync, writeFileSync } from "node:fs";

const [src, out] = process.argv.slice(2);
let text = readFileSync(src, "utf8");
const pairs = [
  [
    "  get(sql, ...params) {\n        return this.#statement(sql).get(...params) ?? null;\n      }",
    "  get(sql, ...params) {\n        const t0 = performance.now(); const r = this.#statement(sql).get(...params) ?? null; globalThis.__sqlNote(sql, performance.now() - t0, r === null ? 0 : 1); return r;\n      }",
  ],
  [
    "  all(sql, ...params) {\n        return this.#statement(sql).all(...params);\n      }",
    "  all(sql, ...params) {\n        const t0 = performance.now(); const r = this.#statement(sql).all(...params); globalThis.__sqlNote(sql, performance.now() - t0, r.length); return r;\n      }",
  ],
];
for (const [a, b] of pairs) {
  if (text.split(a).length !== 2) throw new Error(`expected one match of ${a.slice(0, 40)}`);
  text = text.replace(a, b);
}
const header = `
globalThis.__sqlStats = new Map();
globalThis.__sqlNote = (sql, ms, rows) => {
  const s = globalThis.__sqlStats.get(sql) ?? { calls: 0, ms: 0, rows: 0 };
  s.calls++; s.ms += ms; s.rows += rows; globalThis.__sqlStats.set(sql, s);
  const m = process.env.SQL_STACK_MATCH;
  if (m && sql.replace(/\\s+/g, " ").includes(m)) {
    const frames = (new Error().stack ?? "").split("\\n").slice(3, 12).map((l) => l.trim().replace(/^at /, "").replace(/ \\(.*\\)$/, "")).join(" < ");
    s.stacks ??= {}; s.stacks[frames] = (s.stacks[frames] ?? 0) + 1;
  }
};
process.on("exit", () => {
  if (!process.env.SQL_TIMING_OUT) return;
  const rows = [...globalThis.__sqlStats].sort((a, b) => b[1].ms - a[1].ms)
    .map(([sql, s]) => ({ ms: Math.round(s.ms), calls: s.calls, rows: s.rows, sql: sql.replace(/\\s+/g, " ").trim(), ...(s.stacks ? { stacks: s.stacks } : {}) }));
  require_fs_for_timing.writeFileSync(process.env.SQL_TIMING_OUT, JSON.stringify(rows, null, 1));
});
`;
// The bundle is ESM with a shebang: keep the shebang first.
const lines = text.split("\n");
const shebang = lines[0].startsWith("#!") ? `${lines.shift()}\n` : "";
writeFileSync(out, `${shebang}import * as require_fs_for_timing from "node:fs";\n${header}${lines.join("\n")}`);
console.log(`wrote ${out}`);
