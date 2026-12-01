import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { registerHooks } from "node:module";
import { fileURLToPath } from "node:url";

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith(".") && specifier.endsWith(".js") && context.parentURL) {
      const source = new URL(specifier.slice(0, -3) + ".ts", context.parentURL);
      if (existsSync(fileURLToPath(source))) return { url: source.href, shortCircuit: true };
    }
    return next(specifier, context);
  },
});

const { groupTiersToldRow: row } = await import("../../../../../../src/core/delivery/slow-told.ts");
const { readRow, writeRow } = await import("../../../../../../src/core/delivery/session-rows/io.ts");
const { groupTierLines } = await import("../../../../../../src/core/state/group-text.ts");
const meta = new Map();
const consumer = { worktreeId: "probe", sessionId: "s1", agentId: "main" };
const store = {
  meta: { get: (key) => meta.get(key) ?? null, set: (key, value) => meta.set(key, value) },
  consumers: { list: () => [{ consumer }] },
};
const group = {
  name: "browser", at: "manual", testFiles: 114, current: 0,
  pending: 0, notRun: 114, currentAt: null, required: false, after: [], activity: null,
};
const header = { revision: 13, groupTiers: [group] };
const change = (h = header) => row.tell.changed(h, () => readRow(store, consumer, row));
writeRow(store, consumer, row, row.registration.next({ header }));
const repeats = Array.from({ length: 12 }, () => change());
assert.deepEqual(repeats, Array(12).fill(null));
console.log("12 unchanged row checks after registration:", JSON.stringify(repeats));
assert.equal(change({ ...header, revision: 14 }), null);
console.log("revision-only change: no group change");
const waiting = { ...header, groupTiers: [{ ...group, pending: 7, notRun: 0, current: 107 }] };
assert.deepEqual(change(waiting), ["browser"]);
writeRow(store, consumer, row, row.tell.next(waiting));
assert.equal(change(waiting), null);
console.log("not run -> waiting: browser once, then null");
const allLines = groupTierLines(header, "squeal");
assert.equal(allLines.length, 1);
assert.match(allLines[0], /browser:.*has not queued/);
assert.deepEqual(groupTierLines(header, "squeal"), allLines);
console.log("unfiltered group formatter repeats:", allLines[0]);
writeRow(store, consumer, row, null);
assert.deepEqual(change(header), ["browser"]);
console.log("cleared told slot: browser appears again (synthetic condition only)");
