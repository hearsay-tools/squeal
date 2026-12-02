// Throwaway: one life's numbers per phase. Reads a phases file (mark lines), the daemon's stderr
// (DBUSY lines from patch.mjs "instr"), the daemon's own log for runs, and optionally the profile
// (split per phase through analyze-prof.mjs's rules, top steps only).
// Usage: node phases.mjs <phases.jsonl> <daemon.log> [<prof.cpuprofile> <prof.log> <bundle>] [--json]
import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
const args = process.argv.slice(2);
const json = args.includes("--json");
const [phasesFile, logFile, profFile, profLog, bundle] = args.filter((a) => a !== "--json");
const marks = readFileSync(phasesFile, "utf8").trim().split("\n").map((l) => JSON.parse(l));
const lines = readFileSync(logFile, "utf8").split("\n").filter((l) => l.startsWith("DBUSY ")).map((l) => JSON.parse(l.slice(6)));
const profStart = profFile ? JSON.parse(readFileSync(profLog, "utf8").split("\n")[0]).started : null;
const here = dirname(fileURLToPath(import.meta.url));
const r2 = (x) => Math.round(x * 100) / 100;
const out = [];
// Cumulative counters (every DBUSY line carries them) at the last line at or before t.
const cumAt = (t) => { let c = null; for (const l of lines) { if (l.at > t) break; if (l.cum) c = l.cum; } return c; };
const cumDelta = (s, k) => { const a = cumAt(s.from), b = cumAt(s.to); if (!b) return null; const d = {}; for (const f of Object.keys(b[k])) d[f] = r2(b[k][f] - (a?.[k]?.[f] ?? 0)); return d; };
const life = { phase: "life", from: marks[0].t, to: marks.at(-1).t, m: marks.at(-1).m - marks[0].m, p: marks.at(-1).p - marks[0].p };
const spans = marks.slice(1).map((mk, i) => ({ phase: mk.phase, from: marks[i].t, to: mk.t, m: mk.m - marks[i].m, p: mk.p - marks[i].p }));
for (const s of [...spans, life]) {
  const inSpan = lines.filter((l) => l.at > s.from && l.at <= s.to);
  const sum = (k, f) => r2(inSpan.filter((l) => l.k === k).reduce((a, l) => a + f(l), 0));
  const row = {
    phase: s.phase, wallS: r2((s.to - s.from) / 1e3), mainCpuS: r2(s.m / 100), procCpuS: r2(s.p / 100),
    apply: { n: inSpan.filter((l) => l.k === "apply").length, closures: sum("apply", (l) => l.closures), ms: sum("apply", (l) => l.ms), setClosureMs: sum("apply", (l) => l.setClosureMs), storeMs: sum("apply", (l) => l.storeMs), settleMs: sum("apply", (l) => l.settleMs), editMs: sum("apply", (l) => l.editMs), envMs: sum("apply", (l) => l.envMs), untrackedMs: sum("apply", (l) => l.untrackedMs) },
    store: { n: inSpan.filter((l) => l.k === "store").length, refs: sum("store", (l) => l.refs), walks: sum("store", (l) => l.d.ins.n), rowsInserted: sum("store", (l) => l.d.ins.rows), ms: sum("store", (l) => l.ms), putMs: sum("store", (l) => l.putMs), encMs: sum("store", (l) => l.d.enc.ms), encBytes: sum("store", (l) => l.d.enc.bytes), entries: sum("store", (l) => l.d.enc.entries), sameBlob: sum("store", (l) => l.d.enc.same), reused: sum("store", (l) => l.d.enc.reused ?? 0), pre: sum("store", (l) => l.d.enc.pre ?? 0), delMs: sum("store", (l) => l.d.del.ms), by: [...new Set(inSpan.filter((l) => l.k === "store" && l.refs > 0).map((l) => l.by))] },
    setClosure: cumDelta(s, "sc"),
    encodeAll: cumDelta(s, "enc"),
    record: { n: inSpan.filter((l) => l.k === "record").length, files: sum("record", (l) => l.files), checks: sum("record", (l) => l.checks), ms: sum("record", (l) => l.ms) },
  };
  if (profFile) {
    const res = JSON.parse(execFileSync("node", [join(here, "analyze-prof.mjs"), profFile, bundle, "--json", "--from", String(s.from - profStart), "--to", String(s.to - profStart)], { maxBuffer: 1 << 26 }).toString());
    row.prof = { busyS: res.busyS, steps: res.rows.filter((r) => r.step !== "(idle)").slice(0, 6).map((r) => `${r.step} ${r.cpuS}`), top: res.topInclusive.slice(0, 8).map((t) => `${t.fn} ${t.s}`) };
  }
  out.push(row);
}
if (json) console.log(JSON.stringify(out));
else for (const r of out) console.log(JSON.stringify(r));
