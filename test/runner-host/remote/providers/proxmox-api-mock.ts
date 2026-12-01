import { execFileSync } from "node:child_process";
import { X509Certificate } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import type { IncomingMessage, ServerResponse } from "node:http";
import { createServer, type Server } from "node:https";
import type { AddressInfo } from "node:net";
import { join } from "node:path";

/*
 * Spec 029 row 029-06: a stand-in Proxmox VE API on 127.0.0.1, so no test
 * reaches a real host. It serves HTTPS with a leaf that names `pve2` only
 * (not the address dialled), as a real node's certificate does (Q2), and
 * answers the calls `providers/proxmox/api.ts` makes, with the behaviour
 * `research/proxmox-api-and-live.md` Q1 measured: tasks with UPIDs, 403
 * for a guest outside the token's pool, `already exists` and `CT is
 * locked` races, and `DELETE` of a task interrupting it. Rows 029-07 and
 * 029-08 reuse it.
 */

export interface PveCertificates {
  readonly dir: string;
  readonly caFile: string;
  readonly ca: string;
  readonly key: string;
  readonly cert: string;
  /** The leaf's SHA-256, as `X509Certificate.fingerprint256` writes it. */
  readonly fingerprint: string;
  /** The one name the leaf carries. */
  readonly serverName: string;
}

/** A throwaway CA and a leaf it signed for `pve2` only. */
export function makePveCertificates(dir: string, serverName = "pve2"): PveCertificates {
  const ssl = (args: string[]) => execFileSync("openssl", args, { cwd: dir, stdio: "pipe" });
  const ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"];
  ssl(
    ["req", "-x509", ...ec, "-keyout", "ca.key", "-out", "ca.pem", "-days", "2"].concat(
      ["-subj", "/CN=Proxmox Virtual Environment", "-addext", "basicConstraints=critical,CA:TRUE"],
      ["-addext", "keyUsage=critical,keyCertSign"],
    ),
  );
  ssl([
    "req",
    ...ec,
    "-keyout",
    "pve.key",
    "-out",
    "pve.csr",
    "-subj",
    `/CN=${serverName}.example`,
  ]);
  writeFileSync(join(dir, "san.ext"), `subjectAltName=DNS:${serverName}\n`);
  ssl(
    [
      "x509",
      "-req",
      "-in",
      "pve.csr",
      "-CA",
      "ca.pem",
      "-CAkey",
      "ca.key",
      "-CAcreateserial",
    ].concat(["-out", "pve.pem", "-days", "2", "-extfile", "san.ext"]),
  );
  const cert = readFileSync(join(dir, "pve.pem"), "utf8");
  return {
    dir,
    caFile: join(dir, "ca.pem"),
    ca: readFileSync(join(dir, "ca.pem"), "utf8"),
    key: readFileSync(join(dir, "pve.key"), "utf8"),
    cert,
    fingerprint: new X509Certificate(cert).fingerprint256,
    serverName,
  };
}

export type GuestKind = "qemu" | "lxc";

export interface MockGuest {
  readonly vmid: number;
  readonly type: GuestKind;
  name: string;
  template: boolean;
  /** Outside the mock's pool, a pool-scoped token cannot see it. */
  pool: string | null;
  status: "running" | "stopped";
  qmpstatus?: "running" | "paused";
  config: Record<string, string | number>;
  /** The address the guest's interfaces report once running. */
  ip: string;
  /** A VM's guest agent answers once running, unless this is false. */
  agent: boolean;
}

export interface MockTask {
  readonly upid: string;
  status: "running" | "stopped";
  exitstatus?: string;
  readonly log: string[];
  readonly finishAt: number;
  readonly effect: () => void;
  readonly exit: string;
  /** Runs when the task ends without its effect: failed or interrupted. */
  readonly onStop?: () => void;
}

export interface MockRequest {
  readonly method: string;
  /** Under `/api2/json`, without the query. */
  readonly path: string;
  readonly query: Readonly<Record<string, string>>;
  readonly form: Readonly<Record<string, string>>;
  readonly authorization: string | undefined;
}

/** A failure to answer instead of the normal one: an HTTP refusal, or a task that fails. */
export interface Injection {
  readonly method?: string;
  readonly path: RegExp;
  readonly status?: number;
  readonly reason?: string;
  readonly taskExit?: string;
  readonly taskLog?: readonly string[];
  times?: number;
}

export interface MockOptions {
  readonly dir: string;
  readonly node?: string;
  readonly pool?: string;
  readonly tokenId?: string;
  readonly secret?: string;
  /** How long a task runs; default 0 (stopped at its first status read). */
  readonly taskMs?: number;
  /** A pool-scoped token: 403 for a guest it cannot see (default); else 500 "does not exist". */
  readonly poolScoped?: boolean;
  /** Whether `/tasks/{upid}/log` includes Proxmox's `total` line count (default true). */
  readonly includeLogTotal?: boolean;
}

type Reply = {
  status: number;
  reason?: string;
  data?: unknown;
  total?: number;
  errors?: Record<string, string>;
};

class Refused extends Error {
  constructor(readonly reply: Reply) {
    super(reply.reason);
  }
}

const refuse = (status: number, reason: string) => new Refused({ status, reason });

export class ProxmoxMock {
  readonly guests = new Map<number, MockGuest>();
  readonly tasks = new Map<string, MockTask>();
  readonly requests: MockRequest[] = [];
  readonly injections: Injection[] = [];
  readonly node: string;
  readonly pool: string;
  readonly tokenId: string;
  readonly secret: string;
  taskMs: number;
  poolScoped: boolean;
  includeLogTotal: boolean;
  /** Row 029-07: the address a guest added without one (a clone) reports. */
  defaultIp = "127.0.0.1";
  /** Row 029-07: called with each request as it arrives, before it is answered. */
  onRequest: ((request: MockRequest) => void | Promise<void>) | undefined;
  #serial = 0;

  private constructor(
    readonly certificates: PveCertificates,
    readonly server: Server,
    options: MockOptions,
  ) {
    this.node = options.node ?? "pve2";
    this.pool = options.pool ?? "squeal";
    this.tokenId = options.tokenId ?? "squeal@pve!runner";
    this.secret = options.secret ?? "0b6e5f4a-0000-4000-8000-5ec2e7000000";
    this.taskMs = options.taskMs ?? 0;
    this.poolScoped = options.poolScoped ?? true;
    this.includeLogTotal = options.includeLogTotal ?? true;
  }

  static async start(options: MockOptions): Promise<ProxmoxMock> {
    const certificates = makePveCertificates(options.dir);
    const server = createServer({ key: certificates.key, cert: certificates.cert });
    const mock = new ProxmoxMock(certificates, server, options);
    server.on("request", (request, response) => void mock.#serve(request, response));
    await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
    return mock;
  }

  get port(): number {
    return (this.server.address() as AddressInfo).port;
  }

  /** The API as dialled by address, so the leaf's name (`pve2`) never matches it. */
  get url(): string {
    return `https://127.0.0.1:${this.port}`;
  }

  /** The environment a client reads the secret from. */
  env(name = "PROXMOX_TOKEN_SECRET"): NodeJS.ProcessEnv {
    return { [name]: this.secret };
  }

  addGuest(guest: Partial<MockGuest> & Pick<MockGuest, "vmid" | "type">): MockGuest {
    const made: MockGuest = {
      name: `guest-${guest.vmid}`,
      template: false,
      pool: this.pool,
      status: "stopped",
      config: {},
      ip: this.defaultIp,
      agent: true,
      ...guest,
    };
    this.guests.set(made.vmid, made);
    return made;
  }

  /** A template outside the pool: the token has `VM.Clone` on it alone. */
  addTemplate(vmid: number, type: GuestKind, name: string): MockGuest {
    return this.addGuest({
      vmid,
      type,
      name,
      template: true,
      pool: null,
      config: { cores: 2, memory: 2048 },
    });
  }

  inject(injection: Injection): void {
    this.injections.push({ times: 1, ...injection });
  }

  async close(): Promise<void> {
    this.server.closeAllConnections();
    await new Promise<void>((resolve) => this.server.close(() => resolve()));
  }

  #visible(vmid: number): MockGuest {
    const guest = this.guests.get(vmid);
    if (guest !== undefined && (guest.template || guest.pool === this.pool)) return guest;
    if (this.poolScoped) throw refuse(403, `Permission check failed (/vms/${vmid}, VM.Audit)`);
    throw refuse(
      500,
      `Configuration file 'nodes/${this.node}/qemu-server/${vmid}.conf' does not exist`,
    );
  }

  #task(
    kind: string,
    id: number | string,
    effect: () => void,
    options: { exit?: string; log?: readonly string[]; onStop?: () => void } = {},
  ) {
    const { exit = "OK", log = [], onStop } = options;
    const stamp = (Math.floor(Date.now() / 1000) + this.#serial++).toString(16).toUpperCase();
    const upid = `UPID:${this.node}:0000${stamp.slice(-4)}:00C0FFEE:${stamp}:${kind}:${id}:${this.tokenId}:`;
    this.tasks.set(upid, {
      upid,
      status: "running",
      log: [`task ${kind} ${id} started`, ...log],
      finishAt: Date.now() + this.taskMs,
      effect,
      exit,
      ...(onStop === undefined ? {} : { onStop }),
    });
    return upid;
  }

  #progress(task: MockTask): void {
    if (task.status === "stopped" || Date.now() < task.finishAt) return;
    task.status = "stopped";
    task.exitstatus = task.exit;
    if (task.exit === "OK") task.effect();
    else task.onStop?.();
    task.log.push(`TASK ${task.exit === "OK" ? "OK" : `ERROR: ${task.exit}`}`);
  }

  #lowestFree(): number {
    let id = 100;
    while (this.guests.has(id)) id++;
    return id;
  }

  #injected(method: string, path: string): Reply | null {
    const index = this.injections.findIndex(
      (i) =>
        (i.method === undefined || i.method === method) && i.path.test(path) && (i.times ?? 1) > 0,
    );
    const rule = this.injections[index];
    if (rule === undefined) return null;
    rule.times = (rule.times ?? 1) - 1;
    if (rule.taskExit !== undefined) {
      return {
        status: 200,
        data: this.#task("injected", 0, () => {}, {
          exit: rule.taskExit,
          ...(rule.taskLog ? { log: rule.taskLog } : {}),
        }),
      };
    }
    return { status: rule.status ?? 500, reason: rule.reason ?? "injected failure" };
  }

  async #serve(request: IncomingMessage, response: ServerResponse): Promise<void> {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk as Buffer);
    const url = new URL(request.url ?? "/", "https://pve2");
    const path = decodeURIComponent(url.pathname.replace(/^\/api2\/json/, ""));
    const method = request.method ?? "GET";
    const form = Object.fromEntries(new URLSearchParams(Buffer.concat(chunks).toString("utf8")));
    const query = Object.fromEntries(url.searchParams);
    const authorization = request.headers.authorization;
    const seen = { method, path, query, form, authorization };
    this.requests.push(seen);
    await this.onRequest?.(seen);
    if (response.destroyed || response.writableEnded) return;
    let reply: Reply;
    try {
      if (authorization !== `PVEAPIToken=${this.tokenId}=${this.secret}`) {
        throw refuse(401, "authentication failure");
      }
      reply = this.#injected(method, path) ?? this.#route(method, path, { ...query, ...form });
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      reply = error.reply;
    }
    const body = JSON.stringify({
      data: reply.data ?? null,
      ...(reply.total === undefined ? {} : { total: reply.total }),
      ...(reply.errors ? { errors: reply.errors } : {}),
    });
    response.writeHead(reply.status, reply.reason ?? "OK", { "Content-Type": "application/json" });
    response.end(body);
  }

  #route(method: string, path: string, args: Record<string, string>): Reply {
    const ok = (data: unknown): Reply => ({ status: 200, data });
    if (method === "GET" && path === "/cluster/nextid") return ok(this.#nextId(args.vmid));
    const pool = /^\/pools\/([^/]+)$/.exec(path);
    if (method === "GET" && pool !== null) return ok(this.#poolOf(pool[1] ?? ""));
    const task = /^\/nodes\/([^/]+)\/tasks\/([^/]+)(\/status|\/log)?$/.exec(path);
    if (task !== null) return this.#taskCall(method, task[2] ?? "", task[3] ?? "", args);
    const list = /^\/nodes\/([^/]+)\/(qemu|lxc)$/.exec(path);
    if (method === "GET" && list !== null) return ok(this.#list(list[2] as GuestKind));
    const guest = /^\/nodes\/([^/]+)\/(qemu|lxc)\/(\d+)(\/.*)?$/.exec(path);
    if (guest !== null) {
      if (guest[1] !== this.node) throw refuse(500, `hostname lookup '${guest[1]}' failed`);
      return ok(
        this.#guestCall(method, guest[2] as GuestKind, Number(guest[3]), guest[4] ?? "", args),
      );
    }
    throw refuse(501, `Method '${method} ${path}' not implemented`);
  }

  #nextId(asked: string | undefined): number {
    if (asked === undefined) return this.#lowestFree();
    if (this.guests.has(Number(asked))) throw refuse(400, `VM ${asked} already exists`);
    return Number(asked);
  }

  #poolOf(name: string) {
    if (name !== this.pool)
      throw refuse(403, `Permission check failed (/pool/${name}, Pool.Audit)`);
    const members = [...this.guests.values()]
      .filter((g) => g.pool === this.pool)
      .map((g) => ({
        id: `${g.type}/${g.vmid}`,
        vmid: g.vmid,
        type: g.type,
        node: this.node,
        name: g.name,
        status: g.status,
      }));
    return { poolid: name, members };
  }

  #taskCall(method: string, upid: string, tail: string, args: Record<string, string>): Reply {
    const task = this.tasks.get(upid);
    if (task === undefined) throw refuse(500, `no such task '${upid}'`);
    this.#progress(task);
    if (method === "DELETE" && tail === "") {
      if (task.status === "stopped") throw refuse(500, "task already stopped");
      task.status = "stopped";
      task.exitstatus = "interrupted by signal";
      task.onStop?.();
      task.log.push("TASK ERROR: interrupted by signal");
      return { status: 200, data: null };
    }
    if (tail === "/log") {
      const start = Math.max(0, Number.parseInt(args.start ?? "0", 10) || 0);
      const limit = Math.max(1, Number.parseInt(args.limit ?? "50", 10) || 50);
      return {
        status: 200,
        data: task.log.slice(start, start + limit).map((t, i) => ({ n: start + i + 1, t })),
        ...(this.includeLogTotal ? { total: task.log.length } : {}),
      };
    }
    return {
      status: 200,
      data: {
        upid,
        status: task.status,
        ...(task.exitstatus === undefined ? {} : { exitstatus: task.exitstatus }),
      },
    };
  }

  #list(type: GuestKind) {
    return [...this.guests.values()]
      .filter((g) => g.type === type && (g.template || g.pool === this.pool))
      .map((g) => ({ vmid: g.vmid, name: g.name, template: g.template ? 1 : 0, status: g.status }));
  }

  #guestCall(
    method: string,
    type: GuestKind,
    vmid: number,
    tail: string,
    args: Record<string, string>,
  ): unknown {
    if (method === "POST" && tail === "/clone") return this.#clone(type, vmid, args);
    const guest = this.#visible(vmid);
    if (guest.type !== type) {
      throw refuse(500, `Configuration file for ${type} ${vmid} does not exist`);
    }
    if (method === "POST" && tail.startsWith("/status/")) {
      return this.#power(guest, tail.slice("/status/".length), args);
    }
    const handler = this.#handlers(guest, args)[`${type} ${method} ${tail}`];
    if (handler === undefined) {
      throw refuse(
        501,
        `Method '${method} /nodes/${this.node}/${type}/${vmid}${tail}' not implemented`,
      );
    }
    return handler();
  }

  #handlers(guest: MockGuest, args: Record<string, string>): Record<string, () => unknown> {
    const { vmid } = guest;
    const status = () => ({
      vmid,
      status: guest.status,
      name: guest.name,
      ...(guest.type === "qemu" ? { qmpstatus: guest.qmpstatus ?? guest.status } : {}),
      ...(guest.config.lock === undefined ? {} : { lock: guest.config.lock }),
    });
    const config = () => ({
      ...guest.config,
      ...(guest.type === "qemu" ? { name: guest.name } : { hostname: guest.name }),
    });
    const resize = () =>
      this.#task("resize", vmid, () => {
        guest.config[args.disk ?? "rootfs"] = `size=${args.size}`;
      });
    const destroy = () => {
      if (guest.status === "running") throw refuse(500, `VM ${vmid} is running - destroy failed`);
      const kind = guest.type === "qemu" ? "qmdestroy" : "vzdestroy";
      return this.#task(kind, vmid, () => this.guests.delete(vmid));
    };
    return {
      "qemu GET /status/current": status,
      "lxc GET /status/current": status,
      "qemu GET /config": config,
      "lxc GET /config": config,
      "qemu POST /config": () =>
        this.#task("qmconfig", vmid, () => Object.assign(guest.config, args)),
      "lxc PUT /config": () => {
        Object.assign(guest.config, args);
        return null;
      },
      "qemu PUT /resize": resize,
      "lxc PUT /resize": resize,
      "lxc GET /interfaces": () => this.#lxcInterfaces(guest),
      "qemu GET /agent/network-get-interfaces": () => this.#agent(guest),
      "qemu DELETE ": destroy,
      "lxc DELETE ": destroy,
    };
  }

  #clone(type: GuestKind, template: number, args: Record<string, string>): string {
    const source = this.#visible(template);
    const newid = Number(args.newid);
    if (this.guests.has(newid)) {
      throw refuse(500, `unable to create VM ${newid}: config file already exists`);
    }
    if (args.storage !== undefined && args.full !== "1") {
      throw refuse(400, "parameter 'storage' not allowed for linked clones");
    }
    if (type === "lxc" && source.config.lock === "disk") {
      throw refuse(500, `CT ${template} is locked (disk)`);
    }
    if (type === "lxc") source.config.lock = "disk";
    const name = (type === "qemu" ? args.name : args.hostname) ?? `clone-${newid}`;
    const unlock = () => {
      if (type === "lxc") delete source.config.lock;
    };
    return this.#task(
      type === "qemu" ? "qmclone" : "vzclone",
      template,
      () => {
        unlock();
        const config = { ...source.config, description: args.description ?? "" };
        this.addGuest({ vmid: newid, type, name, pool: args.pool ?? null, config });
      },
      { onStop: unlock },
    );
  }

  #power(guest: MockGuest, action: string, args: Record<string, string>): string {
    const stop = () => {
      guest.status = "stopped";
      delete guest.qmpstatus;
    };
    const effects: Record<string, () => void> = {
      start: () => {
        guest.status = "running";
        guest.qmpstatus = "running";
        delete guest.config.lock;
        delete guest.config.vmstate;
      },
      stop,
      shutdown: stop,
      resume: () => {
        guest.qmpstatus = "running";
      },
      suspend: () => {
        if (args.todisk !== "1") {
          guest.qmpstatus = "paused";
          return;
        }
        stop();
        guest.config.lock = "suspended";
        guest.config.vmstate = `local-lvm:vm-${guest.vmid}-state-suspend`;
      },
    };
    const effect = effects[action];
    if (effect === undefined) throw refuse(501, `no power action '${action}'`);
    return this.#task(`${guest.type === "qemu" ? "qm" : "vz"}${action}`, guest.vmid, effect);
  }

  #lxcInterfaces(guest: MockGuest) {
    if (guest.status !== "running") throw refuse(500, `CT ${guest.vmid} not running`);
    return [
      { name: "lo", hwaddr: "00:00:00:00:00:00", inet: "127.0.0.1/8", inet6: "::1/128" },
      { name: "eth0", hwaddr: "bc:24:11:00:00:01", inet: `${guest.ip}/24`, inet6: "fe80::1/64" },
    ];
  }

  #agent(guest: MockGuest) {
    if (guest.status !== "running" || !guest.agent)
      throw refuse(500, "QEMU guest agent is not running");
    const address = (ip: string, type: string, prefix: number) => ({
      "ip-address": ip,
      "ip-address-type": type,
      prefix,
    });
    return {
      result: [
        {
          name: "lo",
          "ip-addresses": [address("127.0.0.1", "ipv4", 8), address("::1", "ipv6", 128)],
        },
        {
          name: "eth0",
          "hardware-address": "bc:24:11:00:00:02",
          "ip-addresses": [address(guest.ip, "ipv4", 24)],
        },
      ],
    };
  }
}
