// Throwaway probe (row gate-run-place, addendum "which squeal code"): counts
// invocations of `squeal code` in the agent session records given, per kind
// (`--base`, `--changed`, `--told`, with paths, bare; `json` beside), and of
// `squeal proof` and `squeal status --at ... --run` (`proof`, `at-run`), per UTC
// day, split into "this" repository (cwd under <this-root>) and "other", and
// the wall seconds from each tool call to its result where the record has
// both (an upper bound on the command: a call may chain other commands).
// Prints counts and seconds only: no line, no session, no path, no command.
// Record kinds: Claude Code .jsonl, Squawk .ndjson(.br), Codex rollout .jsonl
// (no durations). A grep, echo or heredoc that names the command is skipped;
// what still counts is an upper bound.
// Usage: node code-invocations.mjs <since-iso> <this-root> <record | @list-file>...
import { readFileSync } from "node:fs";
import { brotliDecompressSync } from "node:zlib";

const [sinceIso, thisRoot, ...args] = process.argv.slice(2);
// An argument `@<list>` names a file holding one record path per line.
const files = args.flatMap((a) => (a.startsWith("@") ? readFileSync(a.slice(1), "utf8").split("\n").filter(Boolean) : [a]));
const since = Date.parse(sinceIso);
const INVOKE = /(?:^|[;&|(]\s*|\bexec\s+|\btimeout\s+\S+\s+|\btime\s+|\bnice\s+(?:-n\s*\S+\s+)?)(?:[\w./~$-]*\/)?(?:squeal(?:\.m?js)?|dist\/cli\/index\.js)\s+(code|proof|status)\b([^\n;&|]*)/gm;
const MENTION = /\b(grep|rg|sed|awk|echo|printf|cat|git (log|show|grep))\b[^\n|;&]*$/;

function kindOf(rest) {
  const words = rest.trim().split(/\s+/).filter(Boolean);
  if (words.includes("--base")) return "base";
  if (words.includes("--changed")) return "changed";
  if (words.includes("--told")) return "told";
  if (words.some((w) => !w.startsWith("-") && !/^[<>2&]/.test(w))) return "paths";
  return "bare";
}

function invocations(cmd) {
  const out = [];
  if (/<<\s*['"]?\w+/.test(cmd) && !/^\s*(?:[\w./~$-]*\/)?squeal/.test(cmd)) return out;
  for (const m of cmd.matchAll(INVOKE)) {
    const before = cmd.slice(0, m.index + m[0].indexOf(m[0].trimStart()));
    if (MENTION.test(before.split("\n").at(-1) ?? "")) continue;
    const [, sub, rest] = m;
    if (sub === "status" && !(/--at\b/.test(rest) && /--run\b/.test(rest))) continue;
    const kind = sub === "code" ? kindOf(rest) : sub === "proof" ? "proof" : "at-run";
    out.push({ kind, json: /--json\b/.test(rest) });
  }
  return out;
}

const tally = {};
const secs = {};
function add(at, cwd, cmd, endAt) {
  if (!(at >= since)) return;
  const where = typeof cwd === "string" && cwd.startsWith(thisRoot) ? "this" : "other";
  for (const inv of invocations(cmd)) {
    const day = new Date(at).toISOString().slice(0, 10);
    const t = ((tally[where] ??= {})[day] ??= {});
    t[inv.kind] = (t[inv.kind] ?? 0) + 1;
    if (inv.json) t.json = (t.json ?? 0) + 1;
    if (endAt !== null && endAt >= at) (((secs[where] ??= {})[inv.kind] ??= [])).push((endAt - at) / 1000);
  }
}

for (const path of files) {
  let buf;
  try { buf = readFileSync(path); } catch { continue; } // a live record may move to .br meanwhile
  if (path.endsWith(".br")) buf = brotliDecompressSync(buf);
  const text = buf.toString("utf8");
  if (!/squeal|index\.js/.test(text)) continue;
  const calls = new Map();
  let sessionCwd = null;
  const lines = text.split("\n").map((l) => { try { return JSON.parse(l); } catch { return null; } }).filter(Boolean);
  for (const o of lines) {
    const ts = Date.parse(o.timestamp ?? o.ts ?? "");
    if (o.type === "session.started" && typeof o.cwd === "string") sessionCwd = o.cwd;
    if (o.type === "session_meta" && typeof o.payload?.cwd === "string") sessionCwd = o.payload.cwd;
    const content = o.message?.content;
    if (Array.isArray(content)) for (const b of content) {
      if (b.type === "tool_use" && typeof b.input?.command === "string") calls.set(b.id, { at: ts, cwd: o.cwd, cmd: b.input.command });
      if (b.type === "tool_result" && calls.has(b.tool_use_id)) { const c = calls.get(b.tool_use_id); calls.delete(b.tool_use_id); add(c.at, c.cwd, c.cmd, ts); }
    }
    if (o.type === "tool-call" && typeof o.input?.command === "string") calls.set(o.id, { at: ts, cwd: o.input.cwd ?? sessionCwd, cmd: o.input.command });
    if (o.type === "tool-result" && calls.has(o.toolCallId)) { const c = calls.get(o.toolCallId); calls.delete(o.toolCallId); add(c.at, c.cwd, c.cmd, ts); }
    const p = o.payload;
    if (p && (p.type === "function_call" || p.type === "custom_tool_call" || p.type === "local_shell_call")) {
      const raw = typeof p.arguments === "string" ? p.arguments : typeof p.input === "string" ? p.input : JSON.stringify(p.action ?? "");
      let cmd = raw;
      try { const a = JSON.parse(raw); cmd = Array.isArray(a.command) ? a.command.join(" ") : (a.cmd ?? a.command ?? raw); } catch {}
      if (typeof cmd === "string") add(ts, sessionCwd, cmd, null);
    }
  }
  for (const c of calls.values()) add(c.at, c.cwd, c.cmd, null);
}

const stat = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  const q = (f) => Math.round(s[Math.min(s.length - 1, Math.floor(f * s.length))] * 10) / 10;
  return { n: s.length, p50: q(0.5), p90: q(0.9), max: Math.round(s.at(-1) * 10) / 10, sum: Math.round(s.reduce((a, b) => a + b, 0)) };
};
const seconds = Object.fromEntries(Object.entries(secs).map(([w, k]) => [w, Object.fromEntries(Object.entries(k).map(([kk, v]) => [kk, stat(v)]))]));
console.log(JSON.stringify({ perDay: tally, seconds }, null, 1));
