// Throwaway probe (row gate-run-place). Reads agent session records given on
// the command line (Claude Code .jsonl, Squawk .ndjson or .ndjson.br) and
// prints, per `squeal code --base` invocation whose output it finds, COUNTS
// ONLY: no line of a record, no session name, no path. Worktrees are numbered
// in order of first sight. Usage:
//   node gate-runs.mjs <since-iso> <record>... > runs.json
import { readFileSync } from "node:fs";
import { brotliDecompressSync } from "node:zlib";

const [since, ...files] = process.argv.slice(2);
const sinceMs = Date.parse(since);
// An invocation of the CLI, not a mention: `squeal code --base` after a
// command boundary, with no grep/sed/echo/cat before it on the same segment.
const INVOKE = /(?:^|[;&|(]\s*|\bexec\s+|\btimeout\s+\S+\s+|\btime\s+|^\s*\S*=\S*\s+)(?:[\w./~$-]*\/)?squeal(?:\.m?js)?\s+code\s+--base\b/m;
const MENTION = /\b(grep|rg|sed|echo|printf|cat|git (log|show|grep))\b[^\n|;&]*squeal code --base/;

function* records(path) {
  let text = readFileSync(path);
  if (path.endsWith(".br")) text = brotliDecompressSync(text);
  const all = text.toString("utf8");
  if (!all.includes("code --base")) return;
  for (const line of all.split("\n")) {
    if (!line) continue;
    try { yield JSON.parse(line); } catch {}
  }
}

function textOf(v) {
  if (typeof v === "string") {
    if (v.startsWith("{")) { try { const o = JSON.parse(v); return textOf(o.aggregatedOutput ?? o.output ?? o.stdout ?? o); } catch {} }
    return v;
  }
  if (Array.isArray(v)) return v.map(textOf).join("");
  if (v && typeof v === "object") return textOf(v.text ?? v.content ?? v.aggregatedOutput ?? v.output ?? "");
  return "";
}

const worktrees = new Map();
const seen = new Set();
const out = [];
for (const path of files) {
  const calls = new Map();
  for (const o of records(path)) {
    const ts = Date.parse(o.timestamp ?? o.ts ?? "") || null;
    // Claude Code
    const content = o.message?.content;
    if (Array.isArray(content)) {
      for (const b of content) {
        if (b.type === "tool_use" && typeof b.input?.command === "string") calls.set(b.id, { cmd: b.input.command, cwd: o.cwd, ts });
        if (b.type === "tool_result" && calls.has(b.tool_use_id)) take(calls.get(b.tool_use_id), textOf(b.content), ts);
      }
    }
    // Squawk (Codex and others)
    if (o.type === "tool-call" && typeof o.input?.command === "string") calls.set(o.id, { cmd: o.input.command, cwd: o.input.cwd, ts });
    if (o.type === "tool-result" && calls.has(o.toolCallId)) take(calls.get(o.toolCallId), textOf(o.result), ts);
  }
}

function take(call, text, endTs) {
  if (!INVOKE.test(call.cmd) || MENTION.test(call.cmd)) return;
  if (call.ts !== null && call.ts < sinceMs) return;
  const json = reportOf(text);
  const verdict = /^Code gate: (\w+)/m.exec(text)?.[1] ?? json?.verdict ?? null;
  const background = /Command running in background|run_in_background|Started background/i.test(text);
  if (verdict === null && json === null) {
    out.push({ at: iso(call.ts), wt: wt(call.cwd), output: background ? "background" : "no-report", exit: /Exit code (\d+)/.exec(text)?.[1] ?? null });
    return;
  }
  const key = json?.createdAt ?? `${call.ts}:${call.cmd}`;
  if (seen.has(key)) return;
  seen.add(key);
  const storesNote = [...text.matchAll(/(\d+) of (\d+) selected test files read from the (stores|parts)/g)].map((m) => ({ read: +m[1], of: +m[2], from: m[3] }));
  const runs = (json?.runs ?? []).map((r) => {
    const from = Object.values(r.from ?? {});
    return {
      runner: r.runner,
      selected: r.selected?.length ?? 0,
      completed: r.completed?.length ?? 0,
      notFinished: r.notFinished?.length ?? 0,
      notStarted: r.notStarted?.length ?? 0,
      overBudget: r.overBudget?.length ?? 0,
      store: from.filter((f) => f === "store").length,
      parts: from.filter((f) => f === "parts").length,
      ranHere: (r.selected?.length ?? 0) - from.filter((f) => f === "store" || f === "parts").length,
      failed: r.failed?.length ?? 0,
      estimateSeconds: r.estimate?.seconds ?? null,
      width: r.estimate?.width ?? r.estimate?.workers ?? null,
    };
  });
  out.push({
    at: iso(call.ts),
    wt: wt(call.cwd),
    version: json?.versions?.squeal ?? null,
    verdict,
    jsonReport: json !== null,
    wallSeconds: call.ts && endTs ? Math.round((endTs - call.ts) / 1000) : null,
    budget: json?.budget?.seconds ?? (/--timeout[ =](\d+)/.exec(call.cmd)?.[1] ?? null),
    timedOut: json?.budget?.timedOut ?? null,
    scopeLeftOut: json?.scope?.leftOut?.length ?? null,
    scopeLeftOutTests: json?.scope?.leftOut?.reduce((n, g) => n + (g.tests?.length ?? 0), 0) ?? null,
    storesNote,
    storesNotRead: /the stores were not read/.test(text),
    flags: [...call.cmd.matchAll(/\s(--[a-z-]+)/g)].map((m) => m[1]).filter((f) => f !== "--base"),
    runs,
  });
}

function reportOf(text) {
  const m = /\{\s*"format"\s*:/.exec(text);
  if (m === null) return null;
  const start = m.index;
  for (let end = text.lastIndexOf("}"); end > start; end = text.lastIndexOf("}", end - 1)) {
    try { return JSON.parse(text.slice(start, end + 1)); } catch {}
  }
  return null;
}
function wt(cwd) {
  const id = /worktrees\/([0-9a-f]{8})/.exec(cwd ?? "")?.[1] ?? (cwd ? "main-or-other" : "unknown");
  if (!worktrees.has(id)) worktrees.set(id, `W${worktrees.size + 1}`);
  return worktrees.get(id);
}
function iso(ms) { return ms === null ? null : new Date(ms).toISOString().slice(0, 16) + "Z"; }

console.log(JSON.stringify(out.sort((a, b) => String(a.at).localeCompare(String(b.at))), null, 1));
