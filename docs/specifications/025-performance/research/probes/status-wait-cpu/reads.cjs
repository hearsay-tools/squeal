// Throwaway probe (row 025-47): reads per wait and the full-states reads, from a timed bundle's sql.json.
const r = require(require("node:path").resolve(process.argv[2]));
const reads = r.find((x) => x.sql.includes("AND s.check_id IN (SELECT"))?.calls ?? 0;
let tot = 0;
for (const x of r) tot += x.ms;
const hdr = r.find((x) => x.sql.includes("WHERE s.worktree_id = ? ORDER BY c.project"));
console.log(`reads ${reads}, sql ms ${Math.round(tot)}, full-states list calls ${hdr?.calls ?? 0} (${hdr?.ms ?? 0} ms)`);
