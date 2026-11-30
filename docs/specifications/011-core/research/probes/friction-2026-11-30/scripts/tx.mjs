import fs from 'node:fs';
const [file, from, to, pat] = process.argv.slice(2);
for (const line of fs.readFileSync(file, 'utf8').split('\n')) {
  if (!line) continue; let e; try { e = JSON.parse(line); } catch { continue; }
  if (e.ts < from || e.ts > to) continue;
  const s = JSON.stringify(e);
  if (pat && !new RegExp(pat).test(s)) continue;
  console.log(e.ts, e.type, s.slice(0, Number(process.env.W || 1500)));
}
