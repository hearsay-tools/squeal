// 032-876: the host's process list shows the processes in containers too. The
// installer ends a daemon's runner host in its container with that daemon. Any
// other process in a container is never signalled. It refuses the switch when it
// runs this installation's files or works in a repository of this machine, and
// is left alone otherwise. The kernel hides a process with our user but another
// group, such as group 0 in an image that does not know the user: its command
// line, cgroup and mounts must do. Needs Docker with a local Node image.
import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readlinkSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it, onTestFinished } from "vitest";
import { docker, NODE_IMAGE } from "../helpers/docker.js";
import { storeProcessServes } from "../helpers/store-process.js";
import { ARGS, fixture, VERSION } from "./install-loaded-fixture.js";

const [USER, GROUP] = [process.getuid?.(), process.getgid?.()];

const until = async (what: string, done: () => boolean) => {
  for (const end = Date.now() + 30_000; !done(); await sleep(100))
    if (Date.now() > end) throw Error(`never ${what}`);
};

describe.skipIf(process.platform !== "linux" || NODE_IMAGE === undefined)("containers", () => {
  type Fixture = ReturnType<typeof fixture>;
  const run = (f: Fixture, cwd: string, command: string, ...args: string[]) => {
    const out = spawnSync(command, args, { cwd, env: f.env, encoding: "utf8" });
    expect(out.status, `${out.stdout}${out.stderr}`).toBe(0);
  };
  /** The project of a fixture on this machine, with one test file. */
  function project(f: Fixture, config: object = {}) {
    const root = join(f.home, "app");
    mkdirSync(root);
    const files = {
      "squeal.config.json": JSON.stringify({
        nodeTest: [{ name: "app", include: ["*.test.mjs"] }],
        baseline: { onStart: "lookup-then-run-missing" },
        coverage: { enabled: false },
        ...config,
      }),
      "a.test.mjs": "import { it } from 'node:test'; it('a', () => {});\n",
    };
    for (const [path, text] of Object.entries(files)) writeFileSync(join(root, path), text);
    const git = "git init -qb main && git add -A && git -c user.name=t -c user.email=t@example.org";
    run(f, root, "sh", "-c", `${git} commit -qm x`);
    return root;
  }
  /** Starts the real stable daemon there, in place of the entry that only holds. */
  function start(f: Fixture, root: string, sandbox: readonly string[] = ["env"]) {
    cpSync(join(f.plugin, "dist/cli/squeal.mjs"), join(f.plugin, "dist/held.mjs"));
    cpSync(resolve("plugins/claude-code/dist"), join(f.plugin, "dist"), { recursive: true });
    const stable = [...sandbox, "node", join(f.plugin, "dist/cli/squeal.mjs")] as const;
    run(f, root, stable[0] as string, ...stable.slice(1), "start");
    // It comes a moment later, and the installer refuses while the list changes.
    expect(storeProcessServes(stable, root, f.env)).toBe(true);
  }
  /** Another copy of the plugin, which a container has at the plugin's path. */
  const copied = (f: Fixture) => {
    const copy = join(f.home, "copy");
    cpSync(f.plugin, copy, { recursive: true });
    return copy;
  };

  interface Box {
    /** The folder of this machine that the container has at the plugin's path. */
    files: string;
    plugin?: string;
    /** It has a copy of the files and no folder of this machine at all. */
    alone?: boolean | undefined;
    /** Its group, where that is not ours. */
    group?: number | undefined;
    /** The project's path there. */
    app: string;
    /** The folder of this machine there. Without it the container has its own. */
    mount?: string | undefined;
    /** "native": a daemon of a program named `squeal`, by its command line. */
    daemon: boolean | "native";
  }
  /**
   * A stable process in a container that Squeal did not start: a command that
   * waits, or one with the arguments, HOME and open lock of a daemon.
   */
  async function beside(
    f: Fixture,
    { files, alone, group, app, mount, daemon, plugin = f.plugin }: Box,
  ) {
    const name = `sq-876-${process.pid}-${Date.now()}`;
    const made = docker(
      ...["run", "-d", "--rm", "--pull=never", "--init", `--name=${name}`, "--user=0"],
      ...(alone ? [] : ["-v", `${files}:${plugin}:ro`, "-v", `${f.marks}:${f.marks}`]),
      ...(mount === undefined ? [] : ["-v", `${mount}:${app}`]),
      ...["--entrypoint=sleep", NODE_IMAGE as string, "600"],
    );
    expect(made.status, made.stderr).toBe(0);
    onTestFinished(() => void docker("rm", "-f", name));
    const locks = join(app, ".git/squeal/locks");
    // The image's own folders above can be closed to us, on this machine too.
    const own = `mkdir -p '${app}' '${f.marks}' '${dirname(plugin)}' && chown ${USER} '${app}' '${f.marks}' && chmod a+x '${dirname(app)}'`;
    if (mount === undefined) expect(docker("exec", name, "sh", "-c", own).status).toBe(0);
    if (alone) expect(docker("cp", files, `${name}:${plugin}`).status).toBe(0);
    const entry = join(plugin, "dist/cli/squeal.mjs");
    const id = createHash("sha256").update(app).digest("hex").slice(0, 16);
    const copy = "cp $(which sh) /usr/local/bin/squeal && chmod 755 /usr/local/bin/squeal";
    if (daemon === "native") expect(docker("exec", name, "sh", "-c", copy).status).toBe(0);
    // The shell runs its first argument, a file in the project.
    const hold = `: > "$LOADED"; until [ -e "$GO" ]; do sleep 0.05; done`;
    const native = `echo '${hold}' > daemon; exec /usr/local/bin/squeal daemon '${app}'`;
    const command =
      daemon === "native"
        ? native
        : daemon
          ? `exec node '${entry}' daemon '${app}' 3>>'${locks}/${id}.sqlite'`
          : `exec node '${entry}' hold`;
    const inside = await enter(f, name, app, `mkdir -p '${locks}' && ${command}`, { alone, group });
    return { id: made.stdout.trim(), ...inside };
  }
  /** Runs a command that holds in a container that has `marks`, or its own when `alone`. */
  async function enter(
    f: Fixture,
    box: string,
    cwd: string,
    command: string,
    { marks = f.marks, group = GROUP, alone = false }: Partial<Box> & { marks?: string } = {},
  ) {
    const [loaded, go] = [join(marks, "box.loaded"), join(marks, "box.go")];
    const child: ChildProcess = spawn(
      "docker",
      ["exec", `--user=${USER}:${group}`, `--workdir=${cwd}`, "-e", `HOME=${f.home}`].concat([
        "-e",
        `LOADED=${loaded}`,
        "-e",
        `GO=${go}`,
        box,
        "sh",
        "-c",
        command,
      ]),
      { stdio: "ignore" },
    );
    const exited = new Promise((done) => child.once("exit", done));
    const there = (...args: string[]) => docker("exec", box, ...args).status === 0;
    await until("loaded", () => (alone ? there("test", "-e", loaded) : existsSync(loaded)));
    const release = () => {
      if (alone) there("touch", go);
      else writeFileSync(go, "");
      return exited;
    };
    return { running: () => child.exitCode === null, release };
  }

  /** Runs the installer and records every signal that it sends. */
  function install(f: Fixture) {
    const [log, record] = [join(f.home, "signals"), join(f.home, "record.cjs")];
    writeFileSync(log, "");
    writeFileSync(
      record,
      `const kill = process.kill;
      process.kill = (pid, signal) => {
        const args = require("fs").readFileSync("/proc/" + pid + "/cmdline", "utf8");
        const box = /[0-9a-f]{64}/.test(require("fs").readFileSync("/proc/" + pid + "/cgroup"));
        if (signal !== 0) require("fs").appendFileSync(${JSON.stringify(log)},
          (box ? "container " : "own ") + args.replaceAll("\\0", " ").trim() + "\\n");
        return kill.call(process, pid, signal);
      };`,
    );
    const node = join(f.home, "tools/node");
    rmSync(node);
    writeFileSync(node, `#!/bin/sh\nexec '${process.execPath}' --require '${record}' "$@"\n`, {
      mode: 0o755,
    });
    const done = f.install();
    return { ...done, signals: readFileSync(log, "utf8").split("\n").filter(Boolean) };
  }

  for (const group of new Set([GROUP, 0]))
    for (const daemon of [false, true])
      it(`refuses a remounted plugin running a ${daemon ? "daemon" : "command"} in group ${group}`, {
        timeout: 60_000,
      }, async () => {
        const f = fixture();
        const before = f.state();
        const box = await beside(f, {
          files: f.plugin,
          plugin: "/other plugin",
          group,
          app: "/tmp/app",
          daemon,
        });
        const refused = install(f);
        expect(refused.status, refused.stderr).toBe(1);
        expect(refused.stderr).toMatch(/PID \d+/);
        expect(refused.stderr).toContain(`in container ${box.id.slice(0, 12)}`);
        expect(refused.stderr).toContain("then retry");
        expect([refused.signals, box.running(), f.state()]).toEqual([[], true, before]);
        await box.release();
      });

  it("explains a missing native mount at session start only", { timeout: 60_000 }, () => {
    const f = fixture();
    cpSync("plugins/claude-code/bin", join(f.plugin, "bin"), { recursive: true });
    cpSync("plugins/codex/dist/session-start.mjs", join(f.codex, "dist/session-start.mjs"));
    const done = f.install({}, [...ARGS, "--antigravity"]);
    expect(done.status, done.stderr).toBe(0);
    const box = docker(
      "run",
      "-d",
      "--rm",
      "--pull=never",
      "-v",
      `${f.plugin}:/plugin:ro`,
      "-v",
      `${f.codex}:/codex:ro`,
      "--entrypoint=sleep",
      NODE_IMAGE as string,
      "60",
    );
    expect(box.status, box.stderr).toBe(0);
    const id = box.stdout.trim();
    onTestFinished(() => void docker("rm", "-f", id));
    const inside = (...args: string[]) => docker("exec", id, ...args);
    const action = /mount .*same path.*install Squeal in the container/i;
    for (const name of ["squeal", "squeal-launcher"]) {
      const cli = inside(`/plugin/bin/${name}`, "--version");
      expect([cli.status, cli.stdout, cli.stderr.trim().split("\n").length]).toEqual([1, "", 1]);
      expect(cli.stderr).toMatch(action);
    }
    const hook = (...args: string[]) => {
      const result = inside(...args);
      expect([result.status, result.stderr]).toEqual([0, ""]);
      return result.stdout;
    };
    const declared = JSON.parse(readFileSync(join(f.plugin, "hooks/hooks.json"), "utf8")).hooks;
    const fresh = (event: string) =>
      hook("env", "CLAUDE_PLUGIN_ROOT=/plugin", "sh", "-c", declared[event][0].hooks[0].command);
    for (const result of [
      hook("/plugin/hooks/run", "node", "dist/session-start.mjs"),
      hook("node", "/codex/dist/session-start.mjs"),
      fresh("SessionStart"),
    ]) {
      expect(JSON.parse(result)).toEqual({
        hookSpecificOutput: {
          hookEventName: "SessionStart",
          additionalContext: expect.stringMatching(action),
        },
      });
    }
    expect(hook("/plugin/hooks/run", "node", "dist/waiter.mjs")).toBe("");
    expect(hook("node", "/codex/dist/stop-slow.mjs")).toBe("");
    expect(fresh("Stop")).toBe("");
    expect(fresh("SubagentStart")).toBe("");
    const agy = JSON.parse(
      readFileSync(join(f.home, ".gemini/config/plugins/squeal/hooks.json"), "utf8"),
    ).squeal;
    const start = hook("sh", "-c", agy.SessionStart[0].command);
    expect(JSON.parse(start).injectSteps[0].systemMessage.systemMessage).toMatch(action);
    expect(hook("sh", "-c", agy.PreInvocation[0].command)).toBe("");
  });

  it("leaves another installation in its own project alone", { timeout: 60_000 }, async () => {
    const f = fixture();
    const box = await beside(f, { files: copied(f), app: "/tmp/app", daemon: false });
    const done = install(f);
    expect(done.status, done.stderr).toBe(0);
    expect([done.signals, box.running()]).toEqual([[], true]);
    expect(done.seconds).toBeLessThan(4);
    await box.release();
  });

  // Another group than ours, and a folder that we may not read on this machine.
  for (const [what, group, app] of [
    ["another group", 0, "/srv/app"],
    ["a folder closed to us", undefined, "/root/app"],
  ] as const)
    for (const daemon of [false, true])
      it.skipIf(group === GROUP)(
        `leaves a ${daemon ? "daemon" : "command"} of a container with a disk of its own and ${what} alone`,
        { timeout: 60_000 },
        async () => {
          const f = fixture();
          const box = await beside(f, { files: copied(f), alone: true, group, app, daemon });
          const done = install(f);
          expect(done.status, done.stderr).toBe(0);
          expect([done.signals, box.running()]).toEqual([[], true]);
          await box.release();
        },
      );

  it("signals no daemon of a container, not at an equal path", { timeout: 90_000 }, async () => {
    const f = fixture();
    const [files, root] = [copied(f), project(f)];
    const box = await beside(f, { files, app: root, daemon: true });
    // Alone at first, as beside a project of this machine without a daemon.
    const alone = install(f);
    expect(alone.status, alone.stderr).toBe(0);
    expect([alone.signals, box.running()]).toEqual([[], true]);
    expect(alone.stderr).not.toContain("TS daemon");
    expect(f.rollback().status).toBe(0);
    start(f, root);
    const done = install(f);
    expect(done.status, done.stderr).toBe(0);
    expect(done.signals.map((line) => line.split(" ")[0])).not.toContain("container");
    expect(done.signals.length).toBeGreaterThan(0);
    expect(done.stderr.match(/TS daemon/g)).toHaveLength(1);
    expect(box.running()).toBe(true);
    await box.release();
  });

  for (const daemon of [false, true])
    for (const [what, theirs, at, group] of [
      ["this installation", false, undefined, undefined],
      ["a project of this machine", true, undefined, undefined],
      ["a project of this machine at another path", true, "/work", undefined],
      ["this installation and another group", false, undefined, 0],
      ["a project of this machine and another group", true, undefined, 0],
    ] as const)
      it.skipIf(group === GROUP)(
        `refuses beside a ${daemon ? "daemon" : "command"} of a container with ${what}`,
        {
          timeout: 60_000,
        },
        async () => {
          const f = fixture();
          const [before, root] = [f.state(), project(f)];
          const app = at ?? root;
          const box = await beside(
            f,
            theirs
              ? { files: copied(f), app, mount: root, daemon, group }
              : { files: f.plugin, app, daemon, group },
          );
          const refused = install(f);
          expect(refused.status, refused.stderr).toBe(1);
          expect(refused.stderr).toContain(`in container ${box.id.slice(0, 12)}`);
          expect(refused.stderr).toContain("Nothing changed.");
          expect([refused.signals, box.running(), f.state()]).toEqual([[], true, before]);
          await box.release();
          expect(install(f).status).toBe(0);
        },
      );

  for (const group of [GROUP, 0])
    it.skipIf(group === 0 && GROUP === 0)(
      `names a native daemon of a container with a project of this machine and group ${group}`,
      { timeout: 60_000 },
      async () => {
        const f = fixture();
        const [before, root] = [f.state(), project(f)];
        const files = copied(f);
        const box = await beside(f, { files, app: root, mount: root, daemon: "native", group });
        const refused = install(f);
        expect(refused.status, refused.stderr).toBe(1);
        expect(refused.stderr).toContain(`${root} in container ${box.id.slice(0, 12)}`);
        expect([refused.signals, box.running(), f.state()]).toEqual([[], true, before]);
        await box.release();
      },
    );

  const can = (command: string, ...args: string[]) =>
    spawnSync(command, [...args, "true"]).status === 0;
  const disk = ["--bind", "/", "/", "--dev", "/dev"];

  // `newgrp docker` gives a shell, and the daemon it starts, another group.
  const group = spawnSync("sg", ["docker", "-c", "id -g"], { encoding: "utf8" });
  it.skipIf(group.status !== 0 || Number(group.stdout) === GROUP)(
    "names a daemon beside us that another group hides",
    { timeout: 60_000 },
    async () => {
      const f = fixture();
      const [before, root] = [f.state(), project(f)];
      const stop = () => run(f, root, "node", join(f.plugin, "dist/cli/squeal.mjs"), "stop", root);
      onTestFinished(stop);
      await start(f, root, ["sh", "-c", `sg docker -c "'$1' '$2' '$3'"`, "sh"]);
      const refused = install(f);
      expect(refused.status, refused.stderr).toBe(1);
      expect(refused.stderr).toContain(` of ${root} (EACCES)`);
      expect(refused.stderr).toContain(`Run \`squeal stop '${root}'\`, then retry`);
      expect([refused.signals, f.state()]).toEqual([[], before]);
      stop();
      expect(install(f).status).toBe(0);
    },
  );

  // A session's sandbox, or a service with a /tmp of its own.
  for (const sandbox of [
    ["unshare", "-Um"],
    ["bwrap", ...disk],
  ] as [string, ...string[]][])
    it.skipIf(!can(...sandbox))(
      `stops a daemon that ${sandbox[0]} started on this disk`,
      {
        timeout: 60_000,
      },
      async () => {
        const f = fixture();
        start(f, project(f), sandbox);
        const done = install(f);
        expect(done.status, done.stderr).toBe(0);
        expect(done.stderr.match(/TS daemon/g)).toHaveLength(1);
        expect(done.signals.length).toBeGreaterThan(0);
      },
    );

  // The root is that of this machine, the files at the daemon's paths are not.
  it.skipIf(!can("bwrap", ...disk))(
    "signals no daemon of a sandbox with files of its own",
    {
      timeout: 60_000,
    },
    async () => {
      const f = fixture();
      const [files, root] = [copied(f), project(f)];
      const other = join(f.home, "other");
      cpSync(root, other, { recursive: true });
      const own = [...disk, "--bind", files, f.plugin, "--bind", other, root];
      const entry = join(f.plugin, "dist/cli/squeal.mjs");
      const id = createHash("sha256").update(root).digest("hex").slice(0, 16);
      const locks = join(root, ".git/squeal/locks");
      const daemon = `mkdir -p '${locks}' && exec node '${entry}' daemon '${root}' 3>>'${locks}/${id}.sqlite'`;
      const [loaded, go] = [join(f.marks, "box.loaded"), join(f.marks, "box.go")];
      const env = { ...f.env, LOADED: loaded, GO: go };
      const child = spawn("bwrap", [...own, "sh", "-c", daemon], {
        cwd: root,
        env,
        stdio: "ignore",
      });
      onTestFinished(() => void child.kill("SIGKILL"));
      await until("loaded", () => existsSync(loaded));
      const refused = install(f);
      expect(refused.status, refused.stderr).toBe(1);
      expect(refused.stderr).toContain("in another container or sandbox");
      expect([refused.signals, child.exitCode]).toEqual([[], null]);
      writeFileSync(go, "");
      await until("ended", () => child.exitCode !== null);
      expect(install(f).status).toBe(0);
    },
  );

  it("ends a running daemon together with its container", { timeout: 120_000 }, async () => {
    const f = fixture();
    const root = project(f, {
      nodeTest: [{ name: "app", include: ["*.test.mjs"], container: "box" }],
      containers: { box: { image: NODE_IMAGE, keyMode: "image-id" } },
    });
    const config = join(f.env.XDG_CONFIG_HOME as string, "squeal");
    mkdirSync(config, { recursive: true });
    const allow = { [root]: { enabled: true, targets: "all" } };
    writeFileSync(join(config, "containers.json"), JSON.stringify({ allow }));
    start(f, root);
    const hosts = () => {
      const rows = spawnSync("ps", ["-ww", "-eo", "args="], { encoding: "utf8" }).stdout;
      const own = rows.split("\n").filter((row) => row.includes(f.plugin));
      return own.filter((row) => /^\S*node .* runner-host /.test(row));
    };
    const boxes = () => docker("ps", "-aq", "--filter", `volume=${root}`).stdout.trim();
    onTestFinished(() => {
      if (boxes() !== "") docker("rm", "-f", ...boxes().split("\n"));
    });
    await until("in its container", () => hosts().length === 1);
    // A session that someone started in that container by hand would go with it.
    const held = `exec node '${join(f.plugin, "dist/held.mjs")}'`;
    const inside = await enter(f, boxes(), root, held, { marks: join(root, ".git") });
    const refused = install(f);
    expect(refused.status, refused.stderr).toBe(1);
    expect(refused.stderr).toContain(`in container ${boxes()}`);
    expect([refused.signals, inside.running(), hosts().length]).toEqual([[], true, 1]);
    await inside.release();
    const done = f.install();
    expect(done.status, done.stderr).toBe(0);
    expect(done.stderr).toContain("TS daemon");
    expect(readlinkSync(f.current)).toBe(`versions/${VERSION}`);
    expect([hosts(), boxes()]).toEqual([[], ""]);
  });
});
