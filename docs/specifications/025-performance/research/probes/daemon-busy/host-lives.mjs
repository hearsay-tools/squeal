// Throwaway, read-only: question 1's counts on a development host. Reads the daemon logs
// (one file per worktree id, `daemon-<id>.log[.N]`) and the store's `runs` table through a
// read-only connection; writes nothing there. Usage: node host-lives.mjs <squeal dir> <days>
// Output: one JSON line per daemon life (pid), then a summary. Worktree ids are hashed out.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
const [dir, daysArg = "7"] = process.argv.slice(2);
const since = Date.now() - Number(daysArg) * 86400e3;
const lives = new Map(); // pid -> life
const LINE = /^(\S+Z) \[(\d+)\] squeal daemon: (.*)$/;
for (const f of readdirSync(`${dir}/logs`)) {
  const m = /^daemon-([0-9a-f]+)\.log/.exec(f);
  if (!m) continue;
  const p = `${dir}/logs/${f}`;
  if (statSync(p).mtimeMs < since) continue;
  for (const line of readFileSync(p, "utf8").split("\n")) {
    const l = LINE.exec(line);
    if (!l) continue;
    const t = Date.parse(l[1]);
    if (t < since) continue;
    const key = `${m[1]}:${l[2]}`;
    let life = lives.get(key);
    if (!life) lives.set(key, (life = { wt: m[1], pid: l[2], start: t, end: t, served: null, stop: null, closureLong: 0, closureLongMs: 0, recordLong: 0, recordLongMs: 0, proven: 0 }));
    life.start = Math.min(life.start, t); life.end = Math.max(life.end, t);
    const msg = l[3];
    if (msg.startsWith("serving ")) life.served ??= t;
    if (msg.startsWith("daemon stopped")) life.stop = msg.slice(16, 60);
    const lw = /long write: store\.sqlite write lock held (\d+) ms by (\S+) < (\S+)/.exec(msg);
    if (lw) {
      if (lw[2] === "storeClosures") { life.closureLong++; life.closureLongMs += Number(lw[1]); }
      if (lw[2] === "#write" && lw[3] === "#record") { life.recordLong++; life.recordLongMs += Number(lw[1]); }
    }
    if (/run proven over/.test(msg)) life.proven++;
  }
}
const db = new DatabaseSync(`${dir}/store.sqlite`, { readOnly: true });
db.exec("PRAGMA busy_timeout=2000");
const q = db.prepare("SELECT started_at s, json_array_length(test_files) n FROM runs WHERE worktree_id = ? AND started_at BETWEEN ? AND ?");
const out = [];
for (const life of lives.values()) {
  const runs = q.all(life.wt, life.start, life.end + 1);
  life.runs = runs.length;
  life.files = runs.reduce((a, r) => a + r.n, 0);
  life.files5 = runs.filter((r) => r.s < life.start + 300e3).reduce((a, r) => a + r.n, 0);
  life.minutes = (life.end - life.start) / 60e3;
  out.push(life);
}
const ids = new Map();
for (const l of out.sort((a, b) => a.start - b.start)) {
  if (!ids.has(l.wt)) ids.set(l.wt, `wt${ids.size}`);
  console.log(JSON.stringify({ ...l, wt: ids.get(l.wt), pid: undefined }));
}
