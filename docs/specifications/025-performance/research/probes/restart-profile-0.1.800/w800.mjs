// Throwaway (restart-profile-0.1.800 probe, copied from ../restart-profile-wave18/w18.mjs with row 025-58/025-65 fields): per restart log, the start's key moments and phases from the start,
// trace and ledger marks, then medians over runs 2..n. Phases follow ../../restart-profile-after.md's table.
// String fields (files, reasons) print per restart and stay out of the medians; medians over runs 2..n and 3..n.
// usage: node w800.mjs <dir>...
import { readFileSync, readdirSync } from "node:fs";
const med = (xs) => { const s = [...xs].sort((a, b) => a - b); const n = s.length; return n === 0 ? null : n % 2 ? s[(n - 1) / 2] : (s[n / 2 - 1] + s[n / 2]) / 2; };
const rng = (xs) => xs.length ? `${Math.min(...xs)}-${Math.max(...xs)}` : "-";
for (const dir of process.argv.slice(2)) {
  console.log(`## ${dir}`);
  const cols = {};
  const files = readdirSync(dir).filter((f) => /^run-\d+\.log$/.test(f)).sort((a, b) => parseInt(a.slice(4)) - parseInt(b.slice(4)));
  for (const [k, f] of files.entries()) {
    const text = readFileSync(`${dir}/${f}`, "utf8");
    const t = (label) => { const m = text.match(new RegExp(`^start-mark ${label.replace(/\./g, "\\.")} t=([\\d.]+)`, "m")); return m ? Math.round(+m[1]) : null; };
    const tr = (re) => { const m = text.match(re); return m ? Math.round(+m[1]) : null; };
    const x = (re) => { const m = text.match(re); return m ? +m[1] : null; };
    const d = (a, b) => (t(a) !== null && t(b) !== null ? t(b) - t(a) : null);
    const str = (re) => { const m = text.match(re); return m ? m[1] : null; };
    const writes = [...text.matchAll(/start-mark ledger\.write-end .* tx=(\d+) .*keyRowsWritten=(\d+)/g)];
    const deferredTx = (() => { const i = text.indexOf("start-mark deferred.restored"); if (i < 0) return null; const m = text.slice(i).match(/start-mark ledger\.write-end .* tx=(\d+)/); return m ? +m[1] : null; })();
    const r = {
      serving: t("run.serving"),
      // (a)
      closuresSet: d("baseline.known", "baseline.closures-set"),
      unresolved: x(/baseline\.closures-set .*unresolved=(\d+)/),
      untrustedWalk: d("baseline.closures-set", "baseline.unresolved-walked"),
      firstMisses: x(/baseline\.commit-first .*recheck=(\d+)/) ?? x(/dormant\.settled .*misses=(\d+)/),
      recheckWalked: x(/baseline\.commit-first .*walk=(\d+)/),
      recheckWalk: d("baseline.commit-first", "baseline.unproven-walked"),
      missesAfter: x(/baseline\.misses-read .*misses=(\d+)/),
      keyRowsWritten: writes.length ? writes.reduce((n, m) => n + +m[2], 0) : null,
      ledgerWrites: writes.length,
      // (b0)/(b1)
      deferredRestored: d("deferred.rows", "deferred.restored"),
      deferredWrite: d("deferred.restored", "deferred.committed"),
      deferredTx,
      schedDone: t("sched.done"),
      dormantEnter: t("dormant.enter"),
      setEnvironments: d("dormant.enter", "dormant.environments"),
      filesKeyed: d("dormant.known", "dormant.keyed"),
      trackUntracked: d("dormant.retired", "dormant.untracked"),
      dormantCommitted: t("dormant.committed"),
      applyTake: tr(/lock\.take t=([\d.]+) op=applying_the_dormant_listing/),
      applyFree: tr(/lock\.free t=([\d.]+) op=applying_the_dormant_listing/),
      watching: tr(/trace-mark feed\.watching t=([\d.]+)/),
      batchIn: tr(/loop\.batch-in t=([\d.]+) trigger=interval/),
      batchTake: tr(/lock\.take t=([\d.]+) op=reconciling_/),
      reconciled: tr(/feed\.reconciled t=([\d.]+)/),
      loopStarted: t("run.loop-started"),
      startPassIn: t("run.start-pass-in"),
      scanMarkWritten: t("run.scan-mark-written") ?? t("run.scan-marked"),
      longWriteMs: x(/long write: store\.sqlite write lock held (\d+) ms by #write < Ledger\.commit < deferredStart/),
      longWriteRows: x(/long write: .*deferredStart; (\d+) rows written/),
      // 0.1.800: the start reconciliation (first keys.reconcile), the listing table's check, the touch deletion
      startReconcile: d("keys.reconcile-enter", "keys.reconcile-committed"),
      startReconcilePaths: x(/keys\.reconcile-enter trigger=start paths=(\d+)/),
      startTouchedFiles: x(/keys\.reconcile-diffed changes=\d+ touched=(\d+)/),
      listingsLoad: d("listings.check-enter", "listings.loaded"),
      listingRecords: x(/listings\.loaded records=(\d+)/),
      listingListed: x(/listings\.loaded records=\d+ listed=(\d+)/),
      listingPending: x(/listings\.loaded .*pending=(\d+)/),
      listingsRead: d("listings.loaded", "listings.read"),
      listingsMoved: x(/listings\.read moved=(\d+)/),
      listingsWrites: x(/listings\.read .*writes=(\d+)/),
      listingsWrite: d("listings.read", "listings.written"),
      listingsCheck: d("listings.check-enter", "listings.written"),
      forget: d("listings.forget-enter", "listings.forget-done"),
      forgetPaths: x(/listings\.forget-enter paths=(\d+)/),
      forgot: x(/listings\.forget-done forgot=(\d+)/),
      runtimeTouched: x(/baseline\.runtime-reconciled touched=(\d+)/) ?? x(/dormant\.reconciled touched=(\d+)/),
      touchedAgain: x(/baseline\.touched-again .*again=(\d+)/),
      touchedLate: d("baseline.runtime-reconciled", "baseline.touched-late"),
      untrustedWhy: str(/baseline\.closures-set .*why=(\S*)/),
      firstMissFiles: str(/baseline\.commit-first .*files=(\S*)/) ?? str(/dormant\.settled .*files=(\S*)/),
      touchedFiles: str(/keys\.reconcile-diffed .*files=(\S*)/),
      movedListings: str(/listings\.read .*movedPaths=(\S*)/),
      forgotFiles: str(/listings\.forget-done .*files=(\S*)/),
    };
    r.batchWait = r.batchIn !== null && r.batchTake !== null ? r.batchTake - r.batchIn : null;
    console.log(f, JSON.stringify(Object.fromEntries(Object.entries(r).filter(([, v]) => v !== null))));
    if (k === 0) continue;
    for (const [key, v] of Object.entries(r)) if (typeof v === "number") (cols[key] ??= []).push(v);
  }
  console.log("median runs 2..n:");
  for (const [key, v] of Object.entries(cols)) console.log(`  ${key}: ${med(v)} (${rng(v)}) n=${v.length}`);
  console.log("median runs 3..n:");
  for (const [key, v] of Object.entries(cols)) console.log(`  ${key}: ${med(v.slice(1))} (${rng(v.slice(1))}) n=${v.length - 1}`);
}
