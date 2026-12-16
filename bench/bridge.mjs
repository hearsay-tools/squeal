// The only mapping between the private Wave 10 driver and benchmark operations.
import { mkdirSync, readFileSync, readlinkSync, writeFileSync } from "node:fs";
import { delimiter, dirname, join } from "node:path";
import { idOf } from "./evidence.mjs";
import { assertSupported, dependencies, squealCommand, timed } from "./lib.mjs";
import { procStat } from "./processes.mjs";
export const backendOptions = {
  backend: { type: "string" },
  "squeal-dev": { type: "string" },
  "squeal-bin": { type: "string" },
  profile: { type: "string", default: "default" },
  "post-stop-idle": { type: "boolean" },
};
export function validate(o) {
  dependencies(o.profile);
  if (o.backend === "rust") {
    assertSupported(o);
    if (!o["squeal-dev"] || !o["squeal-bin"] || o["ff-at"])
      throw Error("Rust requires both release binaries and a supported cell");
  } else if (o.backend !== undefined && o.backend !== "ts") throw Error("unsupported backend");
}
export function sessionPath(node, path) {
  // Registration settings compare byte for byte, including PATH.
  return path?.split(delimiter)[0] === dirname(node)
    ? path
    : [dirname(node), path].filter(Boolean).join(delimiter);
}
export function settings(anchor, root, plugin, env) {
  const { HOME, PATH, TMPDIR, GIT_NO_REPLACE_OBJECTS, XDG_RUNTIME_DIR, XDG_CACHE_HOME } = env;
  return {
    anchor,
    root,
    home: HOME,
    git: "/usr/bin/git",
    node: process.execPath,
    bundle: join(plugin, "dist/cli/squeal.mjs"),
    env: { HOME, PATH, TMPDIR, GIT_NO_REPLACE_OBJECTS, XDG_RUNTIME_DIR, XDG_CACHE_HOME },
  };
}
export function registerInput(root) {
  return Object.entries(root.env)
    .filter(([, v]) => v !== undefined)
    .map(([k, v]) => `${k}=${v}\0`)
    .join("");
}
export function hookFixture(o, env) {
  const sessions = join(env.HOME, `sessions-${o.seed}`);
  mkdirSync(sessions, { mode: 0o700 });
  const path = join(env.HOME, `settings-${o.seed}.json`);
  const fixture = {
    version: JSON.parse(readFileSync(join(o.plugin, "package.json"))).version,
    sessions,
    cwd: o.root,
    dev: o["squeal-dev"],
    command: "squeal",
    skill: null,
    process: [process.pid, procStat(process.pid).startTicks, readlinkSync("/proc/self/ns/pid")],
    env: { CLAUDE_PROJECT_DIR: o.root },
    roots: [settings(o.anchor, o.root, o.plugin, env)],
  };
  writeFileSync(path, JSON.stringify(fixture), { flag: "wx", mode: 0o600 });
  return path;
}
export function statusCommand(o, root, args) {
  if (o.backend !== "rust")
    return [...squealCommand(o.plugin, process.execPath), "status", ...args];
  const flags = args.filter((a) => a !== "--json");
  return [
    o["squeal-dev"],
    "bench-status",
    o.anchor,
    o.server,
    root,
    o.registration,
    ...(args.includes("--json") ? ["--json"] : []),
    ...(args.includes("--wait") ? [] : ["--fresh"]),
    ...flags,
  ];
}
export function driver(o, anchor, env, invoke = timed) {
  const rust = o.backend === "rust";
  const dev = o["squeal-dev"];
  const regs = new Map();
  let server;
  const version = JSON.parse(readFileSync(join(o.plugin, "package.json"))).version;
  const ts = (root, args) =>
    invoke(join(o.plugin, "bin/squeal"), args, { cwd: root, env, timeoutMs: 720000 });
  async function request(op, args, input) {
    const r = await invoke(dev, [op, anchor, ...args], {
      env,
      cwd: anchor,
      input,
      timeoutMs: 720000,
    });
    if (r.code !== 0) throw Error(`${op} exit ${r.code}: ${r.stdout} ${r.stderr}`);
    return r;
  }
  async function call(op, args = [], input) {
    return JSON.parse((await request(op, args, input)).stdout);
  }
  function session(root) {
    return rust ? { ...o, anchor, server, registration: regs.get(root) } : o;
  }
  return {
    async start(root, ready) {
      if (!rust) {
        const r = await ts(root, ["start"]);
        if (r.code === 0) ready();
        return r;
      }
      const start = performance.now();
      let launch;
      if (root === anchor) {
        const { clone } = await call("init");
        launch = await call("ensure");
        server = launch.server;
        const p = await call("ping");
        if (
          clone !== idOf(join(anchor, ".git")) ||
          !server ||
          p.clone !== clone ||
          p.server !== server ||
          p.lifecycle !== "ready" ||
          p.version !== version
        )
          throw Error(`daemon handshake mismatch ${JSON.stringify(p)}`);
        ready();
      }
      const s = settings(anchor, root, o.plugin, env);
      const reg = await call(
        "register",
        [server, root, s.home, s.git, s.node, s.bundle],
        registerInput(s),
      );
      if (!reg.registration) throw Error("missing registration");
      regs.set(root, reg.registration);
      if (root !== anchor) ready();
      return { code: 0, ms: performance.now() - start, launch, ...reg };
    },
    async full() {
      if (!rust) return ts(anchor, ["run", "--all", "--wait", "600000"]);
      const { ms, stdout } = await request("bench-run", [
        server,
        anchor,
        regs.get(anchor),
        "--all",
        "--wait",
      ]);
      const result = JSON.parse(stdout);
      if (
        !result.ok ||
        result.total !== Number(o.files) ||
        result.passed !== result.total ||
        result.failed !== 0 ||
        result.unknown !== 0 ||
        result.timedOut !== false
      )
        throw Error(JSON.stringify(result));
      return { code: 0, ms, result };
    },
    async status(root) {
      const [cmd, ...args] = statusCommand(session(root), root, ["--json"]);
      const r = await invoke(cmd, args, { cwd: root, env, timeoutMs: 60000 });
      return { code: r.code, status: JSON.parse(r.stdout) };
    },
    sessionArgs(root) {
      return [
        "--backend",
        o.backend ?? "ts",
        "--profile",
        o.profile,
        ...(rust
          ? [
              "--squeal-dev",
              dev,
              "--squeal-bin",
              o["squeal-bin"],
              "--anchor",
              anchor,
              "--server",
              server,
              "--registration",
              regs.get(root),
            ]
          : []),
        ...(o["post-stop-idle"] ? ["--post-stop-idle"] : []),
      ];
    },
    async stats() {
      if (!rust) return null;
      const stats = await call("stats", [server]);
      const roots = stats.registrations ?? stats.roots;
      for (const id of regs.values())
        if (!roots.some((r) => r.registration === id && r.trace && Array.isArray(r.hostPids)))
          throw Error(`lost registration or telemetry: ${id}`);
      if (stats.ownerFailures || stats.cleanupFailures) throw Error("daemon owner/cleanup failure");
      return { ...stats, roots };
    },
    async stop(roots) {
      if (!rust) return Promise.all(roots.map((root) => ts(root, ["stop"])));
      if (!server) return null;
      const unregistered = [];
      try {
        for (const [root, id] of regs)
          unregistered.push(await call("unregister", [server, root, id]));
      } finally {
        const result = await call("shutdown", [server]);
        this.final = result;
      }
      if (!this.final.drained) throw Error("undrained writers");
      return { ...this.final, unregistered };
    },
  };
}
