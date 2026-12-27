// Both legs use the shipping CLI. Only passive clone telemetry uses the socket.
import { existsSync, readFileSync } from "node:fs";
import { delimiter, dirname, join } from "node:path";
import { idOf } from "./evidence.mjs";
import { assertSupported, dependencies, squealCommand, timed } from "./lib.mjs";
import { checkSettlement, settleStats } from "./settle-stats.mjs";
export const backendOptions = {
  backend: { type: "string" },
  "squeal-bin": { type: "string" },
  profile: { type: "string", default: "default" },
  "post-stop-idle": { type: "boolean" },
};
export function validate(o) {
  dependencies(o.profile);
  if (o.backend === "rust") {
    assertSupported(o);
    if (!o["squeal-bin"] || o["ff-at"])
      throw Error("Rust requires release squeal and a supported cell");
  } else if (o.backend !== undefined && o.backend !== "ts") throw Error("unsupported backend");
}
export function sessionPath(node, path) {
  // Registration settings compare byte for byte, including PATH.
  return path?.split(delimiter)[0] === dirname(node)
    ? path
    : [dirname(node), path].filter(Boolean).join(delimiter);
}
/** One plugin hook as Claude Code calls it, for either backend: `[cmd, ...args]`. */
export function hookCommand(o, name, ifSqueal = false) {
  if (o.backend === "rust") return [o["squeal-bin"], "hook", "claude-code", name];
  return [
    join(o.plugin, "hooks/run"),
    ...(ifSqueal ? ["--if-squeal"] : []),
    process.execPath,
    "--disable-warning=ExperimentalWarning",
    join(o.plugin, "dist", `${name}.mjs`),
  ];
}
/** The text a hook's stdout gives the agent, null for none. */
export function hookText(stdout) {
  if (stdout.trim() === "") return null;
  try {
    const j = JSON.parse(stdout);
    return (
      j.hookSpecificOutput?.additionalContext ??
      j.hookSpecificOutput?.permissionDecisionReason ??
      j.reason ??
      null
    );
  } catch {
    return stdout;
  }
}
export function statusCommand(o, args) {
  const cli = o.backend === "rust" ? [o["squeal-bin"]] : squealCommand(o.plugin, process.execPath);
  return [...cli, "status", ...args];
}
async function liveStats(pins, poll) {
  // boat-run stages the harness alone, without a checkout beside it.
  const staged = new URL("./clone-socket.mjs", import.meta.url);
  const client = await import(existsSync(staged) ? staged : "../rust/shims/client/socket.mjs");
  return poll ? settleStats(client, pins, poll) : client.stats(pins);
}
export function driver(o, anchor, env, invoke = timed, observe = liveStats) {
  const rust = o.backend === "rust";
  const bin = rust ? o["squeal-bin"] : join(o.plugin, "bin/squeal");
  const common = join(anchor, ".git");
  const version = JSON.parse(readFileSync(join(o.plugin, "package.json"))).version;
  const pins = { clone: idOf(common), common, runtime: env.XDG_RUNTIME_DIR, version };
  const registrations = new Map();
  const run = (root, args, timeoutMs = 720000) => invoke(bin, args, { cwd: root, env, timeoutMs });
  let settlePid;
  async function stats(poll) {
    if (!rust) return null;
    const result = await observe(pins, poll);
    if (poll) {
      poll.signal?.throwIfAborted();
      // A sibling may have learned a registration while this read was in flight.
      checkSettlement(result, pins.server, settlePid, registrations);
      settlePid = result.pid;
    }
    pins.server ??= result.server;
    if (result.ownerFailures || result.cleanupFailures) throw Error("daemon owner/cleanup failure");
    for (const [id, pin] of registrations) {
      const entry = result.roots.find((r) => r.worktree === id);
      if (
        entry?.phase !== "active" ||
        !entry.registration ||
        (pin && pin !== entry.registration) ||
        !entry.trace ||
        !Array.isArray(entry.hostPids)
      )
        throw Error(`lost registration or telemetry: ${id}`);
      registrations.set(id, entry.registration);
    }
    return result;
  }
  return {
    async start(root, ready) {
      const result = await run(root, ["start"]);
      if (result.code === 0) {
        registrations.set(idOf(root), null);
        ready();
      }
      return result;
    },
    // TEMPORARY (032-1050): every test runs once under this backend.
    force: (root, ms) => run(root, ["run", "--all", "--force", "--wait", String(ms)], ms + 120000),
    full: (ms = 600000) => run(anchor, ["run", "--all", "--wait", String(ms)], ms + 120000),
    /**
     * The start of session `id`: `{ ms, code, stderr, text }`. It is never ended: a TS daemon
     * stops 3 s after its last session ends, so a probe that ended would stop what it measures.
     */
    async sessionStart(root, id) {
      const [cmd, ...args] = hookCommand(o, "session-start");
      const r = await invoke(cmd, args, {
        input: JSON.stringify({
          session_id: id,
          cwd: root,
          permission_mode: "default",
          hook_event_name: "SessionStart",
          source: "startup",
        }),
        env: { ...env, CLAUDE_PLUGIN_ROOT: o.plugin, CLAUDE_PROJECT_DIR: root },
        cwd: root,
        timeoutMs: 30000,
      });
      return { ms: r.ms, code: r.code, stderr: r.stderr, text: hookText(r.stdout) };
    },
    /** The Rust daemon's counters as it gives them, also when `stats` would refuse them; no proof. */
    telemetry: async () => (rust ? observe(pins) : null),
    async status(root, poll) {
      const [cmd, ...args] = statusCommand(o, ["--json"]);
      const r = await invoke(cmd, args, { cwd: root, env, timeoutMs: 60000 });
      // Pathless status reads the legacy daemon row. Check live registrations
      // separately rather than presenting a synthetic status snapshot.
      if (rust) await stats(poll);
      return { code: r.code, status: JSON.parse(r.stdout) };
    },
    sessionArgs() {
      return [
        "--backend",
        o.backend ?? "ts",
        "--profile",
        o.profile,
        ...(rust ? ["--squeal-bin", bin] : []),
        ...(rust && o.profile === "oxlint" ? ["--common", common] : []),
        ...(o["post-stop-idle"] ? ["--post-stop-idle"] : []),
      ];
    },
    stats: () => stats(),
    async stop(roots) {
      if (!rust) return Promise.all(roots.map((root) => run(root, ["stop"])));
      // Serialize unregisters: the last root retires the clone.
      const results = [];
      for (const root of roots) results.push(await run(root, ["stop"]));
      return results;
    },
  };
}
