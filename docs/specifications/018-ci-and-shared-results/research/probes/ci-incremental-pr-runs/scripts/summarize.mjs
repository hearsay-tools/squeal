import fs from 'node:fs';
const rows = JSON.parse(fs.readFileSync(process.argv[2] ?? 'results/replay-prs.json', 'utf8'));
const G = ['vitest', 'node:test', 'e2e'];
const sum = (rs, g, k) => rs.reduce((s, r) => s + (r.acc[g]?.[k] ?? 0), 0);
const pct = (a, b) => b ? (100 * a / b).toFixed(1) + '%' : '-';
function table(label, rs) {
  console.log(`\n## ${label}: ${rs.length} pushes`);
  console.log('group | files all | run main-only | run main+prev (opt) | run main+prev (scan) | s all | s main-only | s main+prev opt | s main+prev scan');
  for (const g of G) {
    const a = sum(rs, g, 'all'), m = sum(rs, g, 'runMain'), o = sum(rs, g, 'runBothOpt'), c = sum(rs, g, 'runBothScan');
    const as = sum(rs, g, 'allS'), ms = sum(rs, g, 'runMainS'), os = sum(rs, g, 'runBothOptS'), cs = sum(rs, g, 'runBothScanS');
    console.log(`${g} | ${a} | ${m} (${pct(m, a)}) | ${o} (${pct(o, a)}) | ${c} (${pct(c, a)}) | ${as.toFixed(0)} | ${ms.toFixed(0)} (${pct(ms, as)}) | ${os.toFixed(0)} (${pct(os, as)}) | ${cs.toFixed(0)} (${pct(cs, as)})`);
  }
  const nw = G.map((g) => `${g} ${sum(rs, g, 'new')}`).join(', ');
  console.log(`new test files (no export entry, always run): ${nw}; env-trigger pushes: ${rs.filter((r) => r.env.length).length}`);
}
const prs = [...new Set(rows.map((r) => r.pr))];
console.log('PRs', prs.length, 'pushes', rows.length);
table('Push 1 (main export only)', rows.filter((r) => r.k === 1));
const later = rows.filter((r) => r.k > 1);
table('Pushes 2..K (all)', later);
table('Pushes 2..K with a previous completed push export', later.filter((r) => r.prevExport));
table('Pushes 2..K without one (earlier runs cancelled)', later.filter((r) => !r.prevExport));
table('Pushes 2..K that merged main in (rebase / update branch)', later.filter((r) => r.rebase));
table('Pushes 2..K on the same base', later.filter((r) => !r.rebase));
const byPr = Object.groupBy(rows, (r) => r.pr);
for (const rs of Object.values(byPr)) for (let i = 0; i < rs.length; i++) rs[i].mainMoved = i > 0 && rs[i].main !== rs[i - 1].main;
table('Pushes 2..K with a previous export, main moved since the previous push', later.filter((r) => r.prevExport && r.mainMoved));
table('Pushes 2..K with a previous export, main unchanged', later.filter((r) => r.prevExport && !r.mainMoved));
console.log('\n## Per push');
for (const r of rows) {
  const v = r.acc.vitest ?? {}, e = r.acc.e2e ?? {}, n = r.acc['node:test'] ?? {};
  const f = (x, k) => (x[k + 'S'] ?? 0).toFixed(0);
  console.log(`#${r.pr} p${r.k} ${r.rebase ? 'R' : ' '} ${r.prevExport ? 'P' : ' '} ${r.completed ? 'C' : ' '} exp-${r.behind} env=${r.env.length} Δprev=${r.deltaPrev ?? '-'} | vitest s ${f(v, 'all')}: main ${f(v, 'runMain')} opt ${f(v, 'runBothOpt')} scan ${f(v, 'runBothScan')} | node ${f(n, 'runMain')}/${f(n, 'runBothOpt')} | e2e ${e.runMain ?? 0}/${e.runBothOpt ?? 0}/${e.runBothScan ?? 0} of ${e.all} | jobs v ${r.vitestMin}m b ${r.browserMin}m | ${r.runs}`);
}
