// Throwaway (start-writes probe): per restart log, the start's timeline from trace and start marks:
// deferredStart's commit, the listing's apply turn (lock take..free), the feed's start reconciliation
// (watching, batch in, its lock ask..take), loop.start returned, serving. usage: node lock.mjs <dir>...
import { readFileSync, readdirSync } from "node:fs";
const med = (xs) => { const s = [...xs].sort((a, b) => a - b); const n = s.length; return n % 2 ? s[(n - 1) / 2] : (s[n / 2 - 1] + s[n / 2]) / 2; };
for (const dir of process.argv.slice(2)) {
  console.log(`## ${dir}`);
  const cols = {};
  const files = readdirSync(dir).filter((f) => /^run-\d+\.log$/.test(f)).sort((a, b) => parseInt(a.slice(4)) - parseInt(b.slice(4)));
  for (const f of files) {
    const text = readFileSync(`${dir}/${f}`, "utf8");
    const at = (re) => { const m = text.match(re); return m ? Math.round(+m[1]) : null; };
    const r = {
      deferredCommitMs: (() => { const a = at(/start-mark deferred\.restored t=([\d.]+)/), b = at(/start-mark deferred\.committed t=([\d.]+)/); return a && b ? b - a : null; })(),
      schedFree: at(/lock\.free t=([\d.]+) op=starting_the_scheduler/),
      watching: at(/trace-mark feed\.watching t=([\d.]+)/),
      applyTake: at(/lock\.take t=([\d.]+) op=applying_the_dormant_listing/),
      applyFree: at(/lock\.free t=([\d.]+) op=applying_the_dormant_listing/),
      batchIn: at(/loop\.batch-in t=([\d.]+) trigger=interval/),
      batchTake: at(/lock\.take t=([\d.]+) op=reconciling_/),
      reconciled: at(/feed\.reconciled t=([\d.]+)/),
      serveFirst: at(/feed\.serve-first t=([\d.]+)/),
      loopStarted: at(/start-mark run\.loop-started t=([\d.]+)/),
      serving: at(/start-mark run\.serving t=([\d.]+)/),
    };
    r.batchWait = r.batchIn !== null && r.batchTake !== null ? r.batchTake - r.batchIn : null;
    r.servingAfterApply = r.serving !== null && r.applyFree !== null ? r.serving - r.applyFree : null;
    console.log(f, JSON.stringify(r));
    for (const [k, v] of Object.entries(r)) if (v !== null) (cols[k] ??= []).push(v);
  }
  console.log("median", JSON.stringify(Object.fromEntries(Object.entries(cols).map(([k, v]) => [k, med(v)]))));
}
