// Throwaway probe (row gate-run-place): counts, per command, the invocations of
// `squeal code --base`, `squeal status --at ... --run` and `squeal proof` in the
// agent session records given (Claude Code .jsonl, Squawk .ndjson(.br)) since
// <since-iso>. Prints counts only. A grep pattern or heredoc line that names a
// command can still count: the numbers are upper bounds.
// Usage: node invocations.mjs <since-iso> <record>...
import { readFileSync } from "node:fs"; import { brotliDecompressSync } from "node:zlib";
const since = Date.parse(process.argv[2]);
const pats = {
  "code --base": /(?:^|[;&|(]\s*|\btimeout\s+\S+\s+|\bexec\s+)(?:[\w./~$-]*\/)?squeal(?:\.m?js)?\s+code\s+--base\b/m,
  "status --at --run": /(?:^|[;&|(]\s*|\btimeout\s+\S+\s+)(?:[\w./~$-]*\/)?squeal(?:\.m?js)?\s+status\b[^\n;&|]*--at\b[^\n;&|]*--run\b/m,
  "proof": /(?:^|[;&|(]\s*|\btimeout\s+\S+\s+)(?:[\w./~$-]*\/)?squeal(?:\.m?js)?\s+proof\b/m,
};
const n = Object.fromEntries(Object.keys(pats).map((k) => [k, 0])); const days = {};
const wts = Object.fromEntries(Object.keys(pats).map((k) => [k, new Set()]));
for (const p of process.argv.slice(3)) { let b = readFileSync(p); if (p.endsWith(".br")) b = brotliDecompressSync(b); const s = b.toString(); if (!/squeal(\.m?js)? (code|status|proof)/.test(s)) continue;
 for (const line of s.split("\n")) { let o; try { o = JSON.parse(line); } catch { continue; }
  const ts = Date.parse(o.timestamp ?? o.ts ?? ""); if (!(ts >= since)) continue;
  const cmds = []; let cwd = o.cwd;
  if (Array.isArray(o.message?.content)) for (const x of o.message.content) if (x.type === "tool_use" && typeof x.input?.command === "string") cmds.push(x.input.command);
  if (o.type === "tool-call" && typeof o.input?.command === "string") { cmds.push(o.input.command); cwd = o.input.cwd; }
  for (const c of cmds) for (const [k, re] of Object.entries(pats)) if (re.test(c) && !/<<\s*'?EOF/.test(c.split(re)[0] ?? "")) { n[k]++; wts[k].add(p); const d = new Date(ts).toISOString().slice(0, 10); days[d] ??= {}; days[d][k] = (days[d][k] ?? 0) + 1; }
 }}
console.log(JSON.stringify({ n, sessions: Object.fromEntries(Object.entries(wts).map(([k, v]) => [k, v.size])), days }, null, 1));
