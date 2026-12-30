// The nine changes against a released Squeal, through its own command and store.
// node stable.mjs <extracted tag> <vitest dir> <work dir> <case>
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import { join, dirname } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as sleep } from "node:timers/promises";
const [tag, vitest, work, name] = process.argv.slice(2);
const { baselineWaitingFor } = await import(join(tag, "bench/lib.mjs"));
const CASES = {
  entry: ["list1", { e9: "1" }],
  vx: ["vext", { "vx.mjs": "export default 1;" }],
  ext: ["req", { "ext.js": "module.exports=1;" }],
  dx: ["dir", { "dx.js": "export default 1;" }],
  mocks: ["mock", { "__mocks__/mk.mjs": "export default 1;" }],
  package: ["list1", { "package.json": '{"type":"commonjs"}' }],
  dep: ["pk", {
    "node_modules/dep/package.json": '{"name":"dep","version":"2.0.0","type":"module","main":"index.js"}',
    "node_modules/dep/index.js": "export default 1;",
  }],
  test: ["list1", { "in.test.mjs": "import {test} from 'vitest';test('t',()=>{});" }],
  flag: ["ex", { flag: "1" }],
  control: ["vext", { "vx.mjs": "export default 1;" }],
};
const [target, files] = CASES[name];
const L = name === "control" ? "src/listed" : ".build/listed";
const root = join(work, "repo"), home = join(work, "home");
fs.mkdirSync(home, { recursive: true });
const put = (f, t) => { fs.mkdirSync(dirname(join(root, f)), { recursive: true }); fs.writeFileSync(join(root, f), t); };
const env = { PATH: process.env.PATH, HOME: home, LANG: "C.UTF-8", TMPDIR: join(work, "tmp") };
fs.mkdirSync(env.TMPDIR, { recursive: true });
const add = (n, imports, body) => put(`${n}.test.mjs`,
  `import {test} from 'vitest';${imports}import fs from 'node:fs';import {createRequire} from 'node:module';
const even=n=>{if(typeof n!=='number'||n%2)throw Error('odd '+n)};\ntest('t',async()=>{${body}});\n`);
put("package.json", '{"type":"module"}');
put(".gitignore", "node_modules/\n.build/\n");
put("squeal.config.json", '{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}');
put("vitest.config.mjs", `export default {test:{cache:false,include:['*.test.mjs','${L}/*.test.mjs']}};`);
for (let i = 0; i < 12; i++) { put(`v${i}.mjs`, "export default 2;"); add(`f${i}`, `import v from './v${i}.mjs';`, "even(v);"); }
add("list1", "", `even(fs.readdirSync('${L}').length);`);
add("ex", "", `even(fs.existsSync('${L}/flag')?1:0);`);
add("req", "", `even(createRequire(import.meta.url)('./${L}/ext'));`);
add("pk", `import v from './${L}/pk.mjs';`, "even(v);");
add("dir", `import v from './${L}/dx';`, "even(v);");
add("vext", `import v from './${L}/vx';`, "even(v);");
add("mock", `import {vi} from 'vitest';import v from './${L}/mk.mjs';vi.mock('./${L}/mk.mjs');`, "even(v);");
for (const [f, t] of [["mod.mjs", "export default 2;"], ["pk.mjs", "import d from 'dep';export default d;"], ["ext.json", "2"],
  ["vx.js", "export default 2;"], ["data.txt", "ab"], ["s.snap", "s"], ["mk.mjs", "export default 2;"], ["dx/index.js", "export default 2;"]]) put(`${L}/${f}`, t);
put("node_modules/dep/package.json", '{"name":"dep","version":"1.0.0","type":"module","main":"index.js"}');
put("node_modules/dep/index.js", "export default 2;");
fs.symlinkSync(vitest, join(root, "node_modules/vitest"));
const git = (...a) => execFileSync("git", ["-c", "user.name=p", "-c", "user.email=p@example.invalid", ...a], { cwd: root, env });
git("init", "-q", "-b", "main"); git("add", "-A"); git("commit", "-qm", "one");
const cli = (...a) => spawnSync(join(tag, "plugins/claude-code/bin/squeal"), a, { cwd: root, env, encoding: "utf8", timeout: 60000 });
const plain = () => {
  const out = join(work, "plain.json");
  spawnSync(process.execPath, [join(vitest, "vitest.mjs"), "run", "--reporter=json", `--outputFile=${out}`], { cwd: root, env });
  return Object.fromEntries(JSON.parse(fs.readFileSync(out, "utf8")).testResults.map((t) => [t.name.slice(fs.realpathSync(root).length + 1).replace(".test.mjs", ""), t.status === "passed" ? "pass" : "fail"]));
};
let db;
const says = () => {
  db ??= new DatabaseSync(join(root, ".git/squeal/store.sqlite"), { readOnly: true });
  return Object.fromEntries(db.prepare("SELECT c.test_path p, s.outcome o FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.validity='current' AND c.kind='test'").all().map((r) => [r.p.replace(".test.mjs", ""), r.o]));
};
const settle = async () => {
  let still = 0, why;
  for (const end = Date.now() + 120000; Date.now() < end; await sleep(500)) {
    try { why = baselineWaitingFor(JSON.parse(cli("status", "--json").stdout)); } catch { why = "status"; }
    still = why ? 0 : still + 1;
    if (still >= 5) return;
  }
  console.log("NOT SETTLED", why, cli("status").stdout);
};
const wrong = (now, truth) => Object.keys(now).filter((k) => truth[k] && now[k] !== truth[k]).map((k) => `${k}=${now[k]}`);
console.log("version", cli("--version").stdout.trim(), "node", process.version);
const started = cli("start"); if (started.status) console.log(started.stdout, started.stderr);
await settle();
const before = says();
console.log("before", JSON.stringify(before), "wrong", wrong(before, plain()));
if (before[target] !== "pass" || before.list1 !== "pass") { console.log(cli("status").stdout); throw Error("no settled start"); }
const t0 = Date.now();
for (const [f, t] of Object.entries(files)) put(`${L}/${f}`, t);
// First without help, then beside an edit of another file.
let first, how = "by itself";
const seen = async (ms) => {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(15)) {
    const now = says();
    if (now.list1 !== "pass") { first = now; return true; }
  }
};
if (!(await seen(75000))) { how = "beside an edit"; put("v0.mjs", "export default 4;"); if (!(await seen(60000))) { how = "never"; first = says(); } }
const at = Date.now() - t0;
const truth = plain();
await settle(); const next = says();
put("v1.mjs", "export default 6;"); await sleep(4000); await settle(); const look = says();
db.close(); db = undefined; cli("stop"); cli("start"); await sleep(1000); await settle(); const again = says();
const row = (s) => `${s[target] ?? "none"} (wrong: ${wrong(s, truth).join(" ") || "-"}; ${Object.keys(s).length} current)`;
console.log(`STABLE ${name}: noticed ${how} after ${at} ms; plain ${target}=${truth[target]}; directly after ${row(first)}; next listing ${row(next)}; one more look ${row(look)}; restart ${row(again)}`);
cli("stop");
