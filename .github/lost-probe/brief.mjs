import { readFileSync } from "node:fs";
const [f, n, t] = process.argv.slice(2); const r = JSON.parse(readFileSync(f)).rounds.find((r) => r.n === Number(n));
let on = false; for (const [at, w, x] of r.events) { if (["edit", "lost"].includes(w)) on = true; if (!on) continue; if (w === "status") { const o = x.out?.map((o) => `${o.standing.kind}:${(o.standing.reason ?? "").slice(0, 60)}(${o.files.length})`).join(" | "); console.log(at, `cur ${x.current} pend ${x.pending} unk ${x.unknown} open ${x.open} listed ${x.listed}`, x.remote.replace(/; background, edit.*/, ""), "||", o); } else console.log(at, w, JSON.stringify(x)?.slice(0, 700)); }
if (t) console.log("---", t, "\n" + (r.texts[t] ?? Object.keys(r.texts)).slice(0, 2600));
const s = r.ssh.map((l) => l.split(" ")); const z = Number(s[0][0]); console.log("ssh:", s.map((l) => `${(l[0] - z).toFixed(1)} ${l[1]} ${l[2]} ${l[3]}`).join("; "));
