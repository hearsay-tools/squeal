// Says each fs call on the project's own .git: function, path, and what came of it.
const fs = require("node:fs"), path = require("node:path");
if (!globalThis.__spy && process.env.SPY_ROOT) {
  globalThis.__spy = true;
  const git = path.join(process.env.SPY_ROOT, ".git"), log = fs.appendFileSync.bind(fs), out = process.env.SPY_OUT;
  let busy = false;
  const say = (name, p, end) => {
    if (busy) return;
    busy = true;
    try {
      const abs = typeof p === "string" ? path.resolve(p) : p instanceof URL ? p.pathname : Buffer.isBuffer(p) ? path.resolve(p.toString()) : null;
      if (abs !== null && (abs === git || abs.startsWith(git + path.sep))) {
        const at = (new Error().stack ?? "").split("\n").filter((l) => /\/packages\//.test(l)).slice(0, 2).map((l) => l.replace(/^.*\/(packages\/[^)]*)\)?$/, "$1"));
        log(out, JSON.stringify([name, path.relative(process.env.SPY_ROOT, abs), end, at]) + "\n");
      }
    } catch {} finally { busy = false; }
  };
  for (const [api, tag] of [[fs, ""], [fs.promises, "promises."]])
    for (const name of Object.keys(api)) {
      const was = api[name];
      if (typeof was !== "function" || /^[A-Z_]|^(close|read|write|fstat|appendFile)(Sync|v|vSync)?$/.test(name)) continue;
      const now = function (...args) {
        let got;
        try { got = was.apply(this, args); } catch (e) { say(tag + name, args[0], e.code); throw e; }
        if (tag && typeof got?.then === "function") return got.then((v) => (say(tag + name, args[0], "ok"), v), (e) => { say(tag + name, args[0], e.code); throw e; });
        say(tag + name, args[0], name.startsWith("exists") ? String(got) : name.endsWith("Sync") ? "ok" : "called");
        return got;
      };
      api[name] = Object.defineProperties(now, Object.getOwnPropertyDescriptors(was));
    }
  require("node:module").syncBuiltinESMExports();
}
