// 032-364 oracle: replays scenarios.json against the real TypeScript tree and
// host CPU readers (src/core/capacity/cores.ts and src/core/ps at
// squeal--v0.1.812, unchanged since), read as the pool's `#read` reads them,
// and prints what each step observed. Run from the repository root:
//   node --import tsx rust/crates/squeal-ps/tests/capacity/oracle.mjs
// It writes only under a fresh private temporary directory and removes it.
import fs from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const { createHostCpu, createTreeCpu } = await import("../../../../../src/core/capacity/cores.ts");

const here = new URL(".", import.meta.url).pathname;
const scenarios = JSON.parse(fs.readFileSync(join(here, "scenarios.json"), "utf8"));

function writeTask(dir, kids) {
  fs.mkdirSync(dir, { recursive: true });
  const children = join(dir, "children");
  if (kids === "dir") fs.mkdirSync(children);
  else if (typeof kids === "string") fs.writeFileSync(children, kids);
  else fs.writeFileSync(children, kids.map((k) => `${k} `).join(""));
}

function writeProc(root, spec) {
  const proc = join(root, "proc");
  fs.rmSync(proc, { recursive: true, force: true });
  if (spec.none === true) return;
  fs.mkdirSync(proc);
  if (typeof spec.stat === "string") fs.writeFileSync(join(proc, "stat"), spec.stat);
  for (const p of spec.ps) {
    const dir = join(proc, String(p.pid));
    fs.mkdirSync(dir);
    const comm = p.comm ?? `p${p.pid}`;
    fs.writeFileSync(
      join(dir, "stat"),
      `${p.pid} (${comm}) ${p.state} ${p.ppid} 0 0 0 -1 0 0 0 0 0 ${p.cpu[0]} ${p.cpu[1]} ` +
        `${p.child[0]} ${p.child[1]} 20 ${p.nice} 1 0 ${p.start} 0 0\n`,
    );
    const task = join(dir, "task");
    if (p.tasks === "file") fs.writeFileSync(task, "");
    else if (p.tasks !== undefined)
      for (const [tid, kids] of Object.entries(p.tasks)) writeTask(join(task, tid), kids);
    else writeTask(join(task, String(p.pid)), p.kids);
  }
  for (const [path, text] of Object.entries(spec.files ?? {}))
    fs.writeFileSync(join(proc, path), text);
}

function run(s, root) {
  let clock = 0;
  const now = () => clock;
  let tree = null;
  let host = null;
  const seen = [];
  for (const step of s.steps) {
    clock = step.at;
    if (step.proc !== undefined) writeProc(root, step.proc);
    if (step.do === "open") {
      tree = createTreeCpu({ pid: s.pid, root, now });
      host = tree === null ? null : createHostCpu({ root, now });
      seen.push({ tree: tree !== null, host: host !== null });
    } else if (step.do === "read") {
      const t = tree.read();
      const h = host?.read() ?? null;
      seen.push({ tree: t, host: h });
    } else if (step.do === "reset") {
      tree.reset();
      seen.push(null);
    } else throw new Error(`unknown step ${step.do}`);
  }
  return seen;
}

const base = fs.mkdtempSync(join(tmpdir(), "squeal-ps-capacity-"));
try {
  const out = {};
  scenarios.forEach((s, i) => {
    const root = join(base, String(i));
    fs.mkdirSync(root, { mode: 0o700 });
    out[s.name] = run(s, root);
  });
  process.stdout.write(`${JSON.stringify(out, null, 2)}\n`);
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
