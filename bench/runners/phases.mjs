// node phases.mjs <work name> <res json>: median ms per phase of an edit, from the store: write, revision, run start, run end, told.
import { DatabaseSync } from "node:sqlite"; import { readFileSync } from "node:fs"; import { homedir } from "node:os";
const [w, res, log] = process.argv.slice(2), calls = log ? readFileSync(log, "utf8").trim().split("\n").map((l) => l.split(" ")).map(([a, b]) => [Number(a), Number(b)]) : [], r = JSON.parse(readFileSync(res, "utf8")), q = (l) => { const s = l.filter(Number.isFinite).sort((a, b) => a - b); return s.length ? Math.round(s[s.length >> 1]) : null; };
const d = new DatabaseSync(`${homedir()}/work/${w}/one/.git/squeal/store.sqlite`, { readOnly: true }), rows = [];
const trees = d.prepare("select id,root from worktrees").all(), revs = d.prepare("select * from revisions order by created_at").all(), runs = d.prepare("select * from runs where checkpoint_id is null order by started_at").all();
for (const e of r.edits) { const t = trees.find((x) => x.root.endsWith(e.root ? "/two" : "/one")).id, end = e.at + e.told;
  const v = revs.find((x) => x.worktree_id === t && x.created_at >= e.at - 5), mine = runs.filter((x) => x.worktree_id === t && x.started_at >= e.at - 5 && x.started_at <= end); if (!v || !mine.length) { rows.push({}); continue; }
  const u = mine[0]; rows.push({ see: v.created_at - e.at, plan: u.started_at - v.created_at, run: u.ended_at - u.started_at, tell: end - u.ended_at, runs: mine.length, ...docker(e.at, u, end), told: e.told }); }
function docker(at, u, end) { const o = {}; for (const [k, a, b] of [["dl", at, u.started_at], ["dr", u.started_at, u.ended_at], ["dt", u.ended_at, end]]) { const c = calls.filter(([x]) => x >= a && x < b); o[k + "n"] = c.length; o[k] = c.reduce((s, [x, y]) => s + y - x, 0); } return o; }
// Whether coverage was taken: the rows of each table that names it.
const cov = d.prepare("select name from sqlite_master where type='table' and name like '%coverage%'").all().map((t) => `${t.name} ${d.prepare(`select count(*) n from "${t.name}"`).get().n}`);
if (cov.length) console.log(w.padEnd(20), "COVERAGE", cov.join(", "));
const m = (k) => q(rows.map((x) => x[k])); console.log(w.padEnd(20), `n ${rows.filter((x) => x.told).length}/${rows.length}`, "seen", m("see"), "| list+plan", m("plan"), "| run", m("run"), "| record+tell", m("tell"), "| told", m("told"), "| runs", m("runs"), log ? `| docker before run ${m("dln")}x ${m("dl")} ms, in run ${m("drn")}x ${m("dr")} ms, after ${m("dtn")}x ${m("dt")} ms` : "");
