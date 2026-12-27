// node coverage-rows.mjs <root folder>: the coverage records of each cell, beside its results.
import { DatabaseSync } from "node:sqlite"; import { existsSync, readdirSync } from "node:fs";
for (const w of readdirSync(`${process.argv[2]}/work`).sort()) {
  const dir = `${process.argv[2]}/work/${w}/one/.git/squeal`, out = [w.padEnd(24)];
  const s = new DatabaseSync(`${dir}/store.sqlite`, { readOnly: true });
  if (!existsSync(`${dir}/code.sqlite`)) { console.log(w, "no code.sqlite"); continue; }
  s.exec(`attach '${dir}/code.sqlite' as code`);
  const n = (q) => s.prepare(q).get().n;
  out.push("coverage rows", n("select count(*) n from code.coverage"), "parts", n("select count(*) n from code.coverage_parts"), "states by measure", JSON.stringify(s.prepare("select measure, outcome, count(*) n from code.states group by 1,2").all().map((r) => `${r.measure}/${r.outcome} ${r.n}`)));
  out.push("result keys", n("select count(distinct key) n from results"), "of them covered", n("select count(distinct r.key) n from results r join code.coverage c on c.result_key=r.key"));
  console.log(out.join(" "));
}
