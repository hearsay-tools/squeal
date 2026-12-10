// Throwaway (restart-profile probe): per stored test-file list, the paths absent from the worktree
// (what listTrust's `absent` reads, roughly: no file at the path, directories and snapshots aside).
import { DatabaseSync } from "node:sqlite";
import { statSync } from "node:fs";
const [db, root] = process.argv.slice(2);
const d = new DatabaseSync(db, { readOnly: true });
const rows = d.prepare("select project, path, closure_paths from test_files").all();
let withAbsent = 0; const why = new Map();
for (const r of rows) {
  let list; try { list = JSON.parse(r.closure_paths); } catch { list = r.closure_paths.split("\n"); }
  const snap = r.path.replace(/([^/]+)$/, "__snapshots__/$1.snap");
  const absent = list.filter((p) => { if (p === snap || p.endsWith("/")) return false; try { return !statSync(`${root}/${p}`).isFile(); } catch { return true; } });
  if (absent.length) { withAbsent++; for (const a of absent) why.set(a, (why.get(a) ?? 0) + 1); if (withAbsent <= 5) console.log(r.path, absent.slice(0, 4)); }
}
console.log("files", rows.length, "with absent paths", withAbsent);
console.log([...why.entries()].sort((a, b) => b[1] - a[1]).slice(0, 15));
// Files whose stored list holds an absent path, split by whether a list walk is recorded for them.
const walks = new Set(d.prepare("select project || char(0) || path as k from test_file_list_walks").all().map((r) => r.k));
const methods = new Map();
let noWalk = 0; const sample = [];
for (const r of rows) {
  let list; try { list = JSON.parse(r.closure_paths); } catch { list = r.closure_paths.split("\n"); }
  const snap = r.path.replace(/([^/]+)$/, "__snapshots__/$1.snap");
  const absent = list.filter((p) => { if (p === snap || p.endsWith("/")) return false; try { return !statSync(`${root}/${p}`).isFile(); } catch { return true; } });
  if (!absent.length || walks.has(`${r.project}\0${r.path}`)) continue;
  noWalk++; if (sample.length < 60) sample.push(`${r.path} absent=${absent.slice(0, 3).join(",")}`);
}
console.log("absent paths and no list walk:", noWalk); console.log(sample.join("\n"));
// Absent paths of named files (env WHICH, comma-separated test paths).
for (const w of (process.env.WHICH ?? "").split(",").filter(Boolean)) {
  const r = rows.find((x) => x.path === w); if (!r) continue;
  let list; try { list = JSON.parse(r.closure_paths); } catch { list = r.closure_paths.split("\n"); }
  const absent = list.filter((p) => { try { return !statSync(`${root}/${p}`).isFile(); } catch { return true; } });
  console.log("ABSENT", w, list.length, JSON.stringify(absent.filter((p) => !/(package\.json|deno\.jsonc?|lerna\.json|pnpm-workspace\.yaml|postcssrc)/.test(p)).slice(0, 8)));
}
