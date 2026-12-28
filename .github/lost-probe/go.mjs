// One round of a scenario, driven by an edit (odd) or by `run --all` (even).
import { bed, cli, look, until, tests, lose, back, lines, sleep, put, N, kind, scenario, rounds, out, DOWN as DOWN0, LIMIT } from "./lost.mjs";
import { rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const by = process.env.BY; // "edit" | "run"
const all = [];
const counts = (s) => (s ? { ...s.testFileCounts, listed: s.testFilesListed, open: s.runsOpen, remote: (s.remote ?? "").slice(0, 260), out: s.outstanding } : null);
async function round(n) { const DOWN = n % 3 === 0 ? 75000 : DOWN0;
  const how = by ?? (n % 2 ? "edit" : "run"), b = bed(n), r = { n, how, events: [], texts: {} }; let t0 = Date.now();
  const at = () => Math.round((Date.now() - t0) / 100) / 10, ev = (what, x) => r.events.push([at(), what, x ?? null]);
  let V = 0, prev = "", stop = false;
  const watch = (async () => { while (!stop) { const { s, raw } = await look(b); const c = counts(s) ?? { bad: raw.code, err: raw.err.slice(0, 200) }; if (V && c.current > ran()) ev("FALSE CURRENT", [c.current, ran()]);
    if (JSON.stringify(c) !== prev) { prev = JSON.stringify(c); ev("status", c); } await sleep(500); } })();
  const text = async (name) => { r.texts[name] = (await cli(b, ["status", "--full"])).out.replaceAll(b.root, "<root>").slice(0, 5000); };
  const whole = async () => { const { s } = await look(b); const c = s?.testFileCounts; return c && s.testFilesListed && c.current === N && !c.unknown && !c.pending && !c.stale; };
  const ran = () => new Set(tests(b).filter((l) => l[3] === String(V)).map((l) => l[2])).size;
  try {
    const st = await cli(b, ["start"]); ev("start", st.code);
    if (scenario !== "listing") {
      const f = await cli(b, ["run", "--all", "--wait", "90000"], 100000); ev("first", [f.code, f.ms]);
      if (!(await until(300, 20000, whole))) { ev("first pass not whole"); await text("first"); return r; }
      await sleep(1000); t0 = Date.now(); V = 1; put(b.root, "core.mjs", "export const V = 1;\n"); ev("edit");
    } else t0 = Date.now();
    let asked = null;
    const ask = () => { asked = cli(b, ["run", "--all", "--wait", "20000"], 40000).then((a) => ev("run --all answered", [a.code, a.ms, a.out.slice(0, 900), a.err.slice(0, 500)])); };
    const loseWhen = async (cond, name) => { const ok = await until(10, 90000, cond); if (!ok) ev("never came to", name); lose(b, "one"); ev("lost", { ran: ran(), of: N }); await sleep(300); await text(name); };
    if (scenario === "listing") {
      if (how === "edit") put(b.root, "core.mjs", "export const V = 0; \n"); else ask();
      const host = () => lines(join(b.machines, "ssh.log")).some((l) => l.includes(" open ") && l.includes("mkdir -p .squeal-remote/squeal/trees") || l.includes("runner-host"));
      await until(5, 60000, host); await sleep((n * 70) % 700); lose(b, "one"); ev("lost", { ran: ran(), of: N }); await sleep(300); await text("lost");
    } else {
      if (how === "run") ask();
      if (scenario === "control") { ev("no loss"); } else await loseWhen(() => ran() >= 3, "lost");
    }
    const again = () => { V = 2; put(b.root, "core.mjs", "export const V = 2;\n"); ev("second edit"); r.edit2 = at(); };
    // Odd rounds edit while the machine is away, even ones 3 s after it is back.
    if (scenario.startsWith("after") && (how === "edit" || scenario === "after-second")) { await sleep(3000); again(); await sleep(2000); await text("after the edit"); }
    if (scenario !== "control") {
      if (scenario.endsWith("second")) { ev("one stays away"); }
      else { await sleep(DOWN); await text("before back"); back(b, "one"); ev("back"); }
      if (scenario === "twice") {
        const had = tests(b).length; const again = await until(20, LIMIT, () => tests(b).length > had);
        ev("runs again", again); if (again) { lose(b, "one"); ev("lost again", { ran: ran() }); await sleep(DOWN); back(b, "one"); ev("back again"); }
      }
      r.back = at();
      if (scenario === "after" && how === "run") { await sleep(3000); again(); }
    }
    await sleep(3000); await text("3 s later"); if (asked) await asked;
    const ok = await until(300, LIMIT, whole);
    r.whole = !!ok; r.at = at(); r.after = r.back === undefined ? r.at : Math.round((r.at - r.back) * 10) / 10; r.ran = ran(); ev(ok ? "whole" : "NOT WHOLE", { ran: r.ran });
    await text("end");
    if (!ok) for (const [name, args] of [["run --all", ["run", "--all", "--wait", "60000"]], ["restart", ["stop"]]]) {
      const a = await cli(b, args, 90000); ev(name, [a.code, a.out.slice(0, 600)]); if (name === "restart") { await cli(b, ["start"]); await cli(b, ["run", "--all", "--wait", "60000"], 90000); }
      if (await until(300, 60000, whole)) { r.cured = name; ev("cured by", name); break; } await text(`after ${name}`);
    }
  } catch (e) { ev("error", String(e.stack)); }
  finally { stop = true; await watch; await cli(b, ["stop"]); lose(b, "one"); lose(b, "two"); r.ssh = lines(join(b.machines, "ssh.log")).map((l) => l.slice(0, 120)).slice(0, 200); if (!process.env.KEEP) rmSync(b.work, { recursive: true, force: true }); }
  return r;
}
const first = Number(process.env.FROM ?? 1);
for (let n = first; n < first + Number(rounds); n++) { const r = await round(n); r.whenFull = process.argv[7] ?? "wait"; r.down = n % 3 === 0 ? 75 : DOWN0 / 1000; all.push(r); writeFileSync(out, JSON.stringify({ kind, scenario, rounds: all }, null, 1));
  console.log(kind, scenario, r.whenFull, n, r.how, `down ${r.down} s:`, r.whole ? `whole ${r.after} s after ${r.back === undefined ? "the edit" : "it was back"}, ran ${r.ran}/${N}` : `NOT WHOLE, cured by ${r.cured}, ran ${r.ran}`); }
