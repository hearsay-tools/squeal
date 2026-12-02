import { isRecord } from "../../../../fs/json.js";
import { type ProxyChoice, resolveProxy } from "../proxy.js";
import type { GuestType } from "./config.js";
import { classOf, WITHHELD, WITHHELD_TASK } from "./peer-text.js";
import {
  type Call,
  createEnvelopeCaller,
  type Endpoint,
  type Form,
  ProxmoxError,
  type Trust,
} from "./tls.js";

/*
 * Spec 029 D5.3 to D5.5 (row 029-06): the Proxmox VE API calls the
 * provider makes, as `research/proxmox-api-and-live.md` Q1 measured them
 * on 9.2.2, over `tls.ts`'s authenticated caller; the secret is read from
 * the environment at each call. Calls that start a task return its UPID;
 * `waitTask` follows it. A pool-scoped token gets 403, not 404, for a
 * guest that is gone, so a guest's absence is read from its pool.
 */

/** A task that ended other than `OK`, with the tail of its log. */
export class ProxmoxTaskError extends Error {
  constructor(
    readonly upid: string,
    readonly exitstatus: string,
    readonly logTail: readonly string[],
  ) {
    super(
      `Proxmox task ${upid} failed: ${exitstatus}${logTail.length === 0 ? "" : `\n${logTail.join("\n")}`}`,
    );
  }
}

/**
 * D6.3: a race another attempt can win: a taken VMID (`already exists`),
 * a source template another clone holds (`CT is locked`), or a config
 * lock (`can't lock file`).
 */
export function isRetryableRace(error: unknown): boolean {
  const text =
    error instanceof ProxmoxError
      ? error.reason
      : error instanceof ProxmoxTaskError
        ? `${error.exitstatus}\n${error.logTail.join("\n")}`
        : "";
  return /already exists|is locked|can't lock file/i.test(text);
}

export interface ApiOptions {
  readonly apiUrl: string;
  /** Row 026-100: unset, a proxied call sends `PLACEHOLDER_TOKEN_ID` and a direct one fails. */
  readonly tokenId?: string;
  readonly tokenSecretEnv: string;
  readonly env: NodeJS.ProcessEnv;
  /** Row 026-100 (D5.6): `proxy` and `proxyEnv`; unset, `HTTPS_PROXY` and `NO_PROXY` apply. */
  readonly proxy?: ProxyChoice;
  readonly trust: Trust;
  /** One call's limit; default 30 s. */
  readonly callMs?: number;
  /** Time budget for fetching a failed task's log tail when pagination lacks `total`; default 10 s. */
  readonly logBudgetMs?: number;
  /** Task polling: the first wait, the cap, and the whole wait's limit. Default 500 ms, 2 s, 10 min. */
  readonly pollMs?: { readonly first: number; readonly max: number; readonly limit: number };
}

export interface CloneOptions {
  readonly newid: number;
  /** A VM's `name`, a container's `hostname`. */
  readonly name: string;
  readonly pool: string;
  readonly full: boolean;
  /** Full clones only: Proxmox refuses it on a linked one. */
  readonly storage?: string;
  /** The ownership marker a sweep trusts: set in the clone call, unlike `tags` (Q1). */
  readonly description: string;
}

export interface QemuConfig {
  readonly cores?: number;
  readonly memory?: number;
  readonly cpu?: string;
  readonly ciuser?: string;
  /** OpenSSH public keys, one per line; encoded here as Proxmox wants them. */
  readonly sshkeys?: string;
  readonly tags?: string;
  readonly description?: string;
}

export interface LxcConfig {
  readonly cores?: number;
  readonly memory?: number;
  readonly tags?: string;
  readonly description?: string;
}

export type PowerAction = "start" | "stop" | "shutdown" | "suspend" | "resume";

export interface GuestStatus {
  /** `running` or `stopped`; a paused VM is `running` with `qmpstatus: "paused"`. */
  readonly status: string;
  readonly qmpstatus?: string;
  readonly lock?: string;
  readonly name?: string;
}

export interface LxcInterface {
  readonly name: string;
  readonly hwaddr?: string;
  readonly inet?: string;
  readonly inet6?: string;
}

export interface QemuInterface {
  readonly name: string;
  readonly "hardware-address"?: string;
  readonly "ip-addresses"?: readonly {
    readonly "ip-address-type": string;
    readonly "ip-address": string;
    readonly prefix?: number;
  }[];
}

export interface TaskStatus {
  readonly status: string;
  readonly exitstatus?: string;
}

/** The lines of a task's log kept on a failure. */
const LOG_TAIL = 20;

export interface ProxmoxApi {
  /** The lowest free VMID above `after` (cluster-wide), or the lowest free one. */
  nextId(after?: number, signal?: AbortSignal): Promise<number>;
  /** D6.2: a VMID as it is, a name to the one template on the node of that name. */
  resolveTemplate(
    node: string,
    type: GuestType,
    template: number | string,
    signal?: AbortSignal,
  ): Promise<number>;
  clone(node: string, type: GuestType, template: number, options: CloneOptions): Promise<string>;
  /** Asynchronous on a VM: the UPID, or `null` when nothing changed. */
  configureQemu(node: string, vmid: number, config: QemuConfig): Promise<string | null>;
  /** Synchronous on a container. */
  configureLxc(node: string, vmid: number, config: LxcConfig): Promise<void>;
  /** Grow only: `size` such as `"40G"`. */
  resizeDisk(
    node: string,
    type: GuestType,
    vmid: number,
    disk: string,
    size: string,
  ): Promise<string | null>;
  power(
    node: string,
    type: GuestType,
    vmid: number,
    action: PowerAction,
    form?: Form,
  ): Promise<string>;
  /** `null` when the guest is gone from `pool`. */
  inspectStatus(
    node: string,
    type: GuestType,
    vmid: number,
    pool: string,
    signal?: AbortSignal,
  ): Promise<GuestStatus | null>;
  inspectConfig(
    node: string,
    type: GuestType,
    vmid: number,
    pool: string,
    signal?: AbortSignal,
  ): Promise<Record<string, unknown> | null>;
  existsInPool(
    pool: string,
    vmid: number,
    type?: GuestType,
    signal?: AbortSignal,
  ): Promise<boolean>;
  lxcInterfaces(node: string, vmid: number, signal?: AbortSignal): Promise<readonly LxcInterface[]>;
  /** `null` while the guest agent is not running yet. */
  qemuAgentInterfaces(
    node: string,
    vmid: number,
    signal?: AbortSignal,
  ): Promise<readonly QemuInterface[] | null>;
  /** `DELETE ?purge=1`, never `destroy-unreferenced-disks` (Q1). */
  destroy(node: string, type: GuestType, vmid: number): Promise<string>;
  /** Resolves when the task ended `OK`; throws `ProxmoxTaskError` with its log tail otherwise. */
  waitTask(node: string, upid: string, signal?: AbortSignal): Promise<void>;
  /** D6.4: stops the task and waits until it stopped; its final status. */
  stopTask(node: string, upid: string): Promise<TaskStatus>;
}

const PREFIX = "/api2/json";
const segment = encodeURIComponent;

function guestPath(node: string, type: GuestType, vmid: number): string {
  return `/nodes/${segment(node)}/${type}/${vmid}`;
}

/** D5.4 (review 0.1.698 B1): only `OK` succeeds; any other status (including warnings) fails with its log tail. */
function taskOk(exitstatus: string | undefined): boolean {
  return exitstatus === "OK";
}

function upidOf(method: string, path: string, data: unknown): string {
  if (typeof data === "string" && data.startsWith("UPID:")) return data;
  throw new Error(`Proxmox ${method} ${path} answered no task id`);
}

function delay(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    signal?.throwIfAborted();
    const onAbort = () => {
      clearTimeout(timer);
      reject(signal?.reason instanceof Error ? signal.reason : new Error("aborted"));
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", onAbort);
      resolve();
    }, ms);
    signal?.addEventListener("abort", onAbort, { once: true });
  });
}

/** Row 026-100: the token id a proxied call sends when `tokenId` is unset; an injecting proxy replaces the header. */
export const PLACEHOLDER_TOKEN_ID = "proxy@pve!placeholder";
/** Row 026-100: the secret a proxied call sends when `tokenSecretEnv`'s variable is unset. */
const PLACEHOLDER_SECRET = "placeholder";

/**
 * Spec 029 D4 (amended by row 026-100): the token a call sends. A proxied
 * call fills what is unset with placeholders; a direct one throws naming
 * the key or the variable, never a value, before any connection.
 */
function credentialsFor(options: ApiOptions, proxied: boolean) {
  const name = options.tokenSecretEnv;
  const value = options.env[name];
  if (options.tokenId === undefined && !proxied) {
    throw new Error(
      'Proxmox API token: "tokenId" is not set; set it, or reach the API through a proxy that adds the token',
    );
  }
  if ((value === undefined || value === "") && !proxied) {
    throw new Error(
      `Proxmox API token secret: environment variable "${name}" is not set; set it, or reach the API through a proxy that supplies it`,
    );
  }
  return {
    tokenId: options.tokenId ?? PLACEHOLDER_TOKEN_ID,
    secret: value === undefined || value === "" ? PLACEHOLDER_SECRET : value,
  };
}

export function createProxmoxApi(options: ApiOptions): ProxmoxApi {
  const url = new URL(options.apiUrl);
  const endpoint: Endpoint = {
    host: url.hostname.replace(/^\[|\]$/g, ""),
    port: url.port === "" ? 443 : Number(url.port),
  };
  const base = `${url.pathname.replace(/\/+$/, "")}${PREFIX}`;
  const poll = options.pollMs ?? { first: 500, max: 2_000, limit: 600_000 };
  const logBudgetMs = options.logBudgetMs ?? 10_000;

  /**
   * Review 0.1.740 B1: whether a call now goes through a proxy, so a task's
   * id, `exitstatus` and log stay out of errors. An unusable proxy setting
   * counts as proxied: the call itself fails on it.
   */
  const proxied = (): boolean => {
    try {
      return resolveProxy(endpoint.host, endpoint.port, options.proxy ?? {}, options.env) !== null;
    } catch {
      return true;
    }
  };
  /** A task id as an error may print it. */
  const taskName = (upid: string) => (proxied() ? WITHHELD_TASK : upid);

  const callEnvelope = createEnvelopeCaller({
    endpoint,
    trust: options.trust,
    base,
    credentials: (proxied) => credentialsFor(options, proxied),
    callMs: options.callMs ?? 30_000,
    env: options.env,
    ...(options.proxy === undefined ? {} : { proxy: options.proxy }),
  });

  const call: Call = async (method, path, form, signal) => {
    const body = await callEnvelope(method, path, form, signal);
    return body === null ? null : body.data;
  };

  async function members(
    pool: string,
    signal?: AbortSignal,
  ): Promise<readonly Record<string, unknown>[]> {
    const data = await call("GET", `/pools/${segment(pool)}`, undefined, signal);
    const list = isRecord(data) && Array.isArray(data.members) ? data.members : [];
    return list.filter(isRecord);
  }

  async function existsInPool(pool: string, vmid: number, type?: GuestType, signal?: AbortSignal) {
    const found = await members(pool, signal);
    return found.some((m) => Number(m.vmid) === vmid && (type === undefined || m.type === type));
  }

  /** D5.5: a refused or failed read of a guest gone from `pool` is `null`; other refusals stand. */
  async function guestRead<T>(
    pool: string,
    vmid: number,
    type: GuestType,
    read: () => Promise<T>,
    signal?: AbortSignal,
  ) {
    try {
      return await read();
    } catch (error) {
      if (!(error instanceof ProxmoxError) || ![403, 404, 500].includes(error.status)) throw error;
      if (await existsInPool(pool, vmid, type, signal)) throw error;
      return null;
    }
  }

  async function taskStatus(node: string, upid: string, signal?: AbortSignal): Promise<TaskStatus> {
    const data = await call(
      "GET",
      `/nodes/${segment(node)}/tasks/${segment(upid)}/status`,
      undefined,
      signal,
    );
    if (!isRecord(data) || typeof data.status !== "string") {
      throw new Error(`Proxmox task ${taskName(upid)} answered no status`);
    }
    return {
      status: data.status,
      ...(typeof data.exitstatus === "string" ? { exitstatus: data.exitstatus } : {}),
    };
  }

  const LOG_PAGE = 500;
  const LOG_TRUNCATED = "[task log truncated before end]";
  const LOG_UNAVAILABLE = "[task log unavailable]";

  class LogBudgetExceeded extends Error {}

  async function readLogPage(
    node: string,
    upid: string,
    start: number,
    limit: number,
    budgetMs: number,
  ): Promise<{ readonly lines: string[]; readonly total: number | undefined }> {
    const controller = new AbortController();
    const timer = setTimeout(
      () => controller.abort(new LogBudgetExceeded()),
      Math.max(1, budgetMs),
    );
    try {
      const envelope = await callEnvelope(
        "GET",
        `/nodes/${segment(node)}/tasks/${segment(upid)}/log`,
        { start, limit },
        controller.signal,
      );
      const raw = envelope?.data;
      const lines = Array.isArray(raw)
        ? raw.filter(isRecord).map((line) => String(line.t ?? ""))
        : [];
      const total =
        envelope !== null &&
        typeof envelope.total === "number" &&
        Number.isInteger(envelope.total) &&
        envelope.total >= 0
          ? envelope.total
          : undefined;
      return { lines, total };
    } finally {
      clearTimeout(timer);
    }
  }

  async function logTail(node: string, upid: string): Promise<string[]> {
    const deadline = Date.now() + logBudgetMs;
    let tail: string[] = [];
    const truncated = () => [...tail.slice(-(LOG_TAIL - 1)), LOG_TRUNCATED];
    try {
      const firstBudget = deadline - Date.now();
      if (firstBudget <= 0) return [LOG_TRUNCATED];
      const first = await readLogPage(node, upid, 0, LOG_PAGE, firstBudget);
      tail = first.lines.slice(-LOG_TAIL);
      // Proxmox VE returns `{ data, total }`: jump straight to the final slice in one extra call.
      if (first.total !== undefined) {
        if (first.total <= first.lines.length) return tail;
        const tailStart = Math.max(0, first.total - LOG_TAIL);
        const remaining = deadline - Date.now();
        if (remaining <= 0) return truncated();
        const end = await readLogPage(node, upid, tailStart, LOG_PAGE, remaining);
        if (end.lines.length === 0) return [...tail.slice(-(LOG_TAIL - 1)), LOG_UNAVAILABLE];
        return end.lines.slice(-LOG_TAIL);
      }
      // Fallback when a server omits `total`: page to completion under `logBudgetMs`.
      if (first.lines.length < LOG_PAGE) return tail;
      let start = first.lines.length;
      while (true) {
        const remaining = deadline - Date.now();
        if (remaining <= 0) return truncated();
        const page = await readLogPage(node, upid, start, LOG_PAGE, remaining);
        if (page.lines.length === 0) return tail;
        tail = [...tail, ...page.lines].slice(-LOG_TAIL);
        if (page.lines.length < LOG_PAGE) return tail;
        start += page.lines.length;
      }
    } catch (error) {
      if (error instanceof LogBudgetExceeded) return truncated();
      return [LOG_UNAVAILABLE];
    }
  }

  async function until(node: string, upid: string, signal?: AbortSignal): Promise<TaskStatus> {
    const started = Date.now();
    for (let wait = poll.first; ; wait = Math.min(wait * 2, poll.max)) {
      const status = await taskStatus(node, upid, signal);
      if (status.status === "stopped") return status;
      if (Date.now() - started > poll.limit) {
        const still = proxied() ? "not stopped" : `still ${status.status}`;
        throw new Error(`Proxmox task ${taskName(upid)} ${still} after ${poll.limit} ms`);
      }
      await delay(wait, signal);
    }
  }

  const api: ProxmoxApi = {
    async nextId(after, signal) {
      const lowest = Number(await call("GET", "/cluster/nextid", undefined, signal));
      if (after === undefined || lowest > after) return lowest;
      for (let id = after + 1; id < after + 100; id++) {
        try {
          return Number(await call("GET", "/cluster/nextid", { vmid: id }, signal));
        } catch (error) {
          if (!(error instanceof ProxmoxError) || error.status !== 400) throw error;
        }
      }
      throw new Error(`Proxmox has no free VMID from ${after + 1} to ${after + 99}`);
    },

    async resolveTemplate(node, type, template, signal) {
      if (typeof template === "number") return template;
      const data = await call("GET", `/nodes/${segment(node)}/${type}`, undefined, signal);
      const list = Array.isArray(data) ? data.filter(isRecord) : [];
      const found = list.filter((g) => Number(g.template) === 1 && g.name === template);
      if (found.length === 1) return Number(found[0]?.vmid);
      throw new Error(
        found.length === 0
          ? `Proxmox node ${node} has no ${type} template named "${template}"`
          : `Proxmox node ${node} has ${found.length} ${type} templates named "${template}"; name one by its VMID`,
      );
    },

    async clone(node, type, template, o) {
      const path = `${guestPath(node, type, template)}/clone`;
      const form: Form = {
        newid: o.newid,
        [type === "qemu" ? "name" : "hostname"]: o.name,
        pool: o.pool,
        full: o.full,
        storage: o.full ? o.storage : undefined,
        description: o.description,
      };
      return upidOf("POST", path, await call("POST", path, form));
    },

    async configureQemu(node, vmid, config) {
      const path = `${guestPath(node, "qemu", vmid)}/config`;
      const { sshkeys, ...rest } = config;
      // Proxmox wants `sshkeys` URL-encoded inside the form value (Q1).
      const form = {
        ...rest,
        ...(sshkeys === undefined ? {} : { sshkeys: encodeURIComponent(sshkeys) }),
      };
      const data = await call("POST", path, form);
      return data === null ? null : upidOf("POST", path, data);
    },

    async configureLxc(node, vmid, config) {
      await call("PUT", `${guestPath(node, "lxc", vmid)}/config`, { ...config });
    },

    async resizeDisk(node, type, vmid, disk, size) {
      const path = `${guestPath(node, type, vmid)}/resize`;
      const data = await call("PUT", path, { disk, size });
      return data === null ? null : upidOf("PUT", path, data);
    },

    async power(node, type, vmid, action, form) {
      const path = `${guestPath(node, type, vmid)}/status/${action}`;
      return upidOf("POST", path, await call("POST", path, form ?? {}));
    },

    async inspectStatus(node, type, vmid, pool, signal) {
      return guestRead(
        pool,
        vmid,
        type,
        async () => {
          const data = await call(
            "GET",
            `${guestPath(node, type, vmid)}/status/current`,
            undefined,
            signal,
          );
          if (!isRecord(data) || typeof data.status !== "string") {
            throw new Error(`Proxmox ${type} ${vmid} answered no status`);
          }
          const text = (key: string) => (typeof data[key] === "string" ? { [key]: data[key] } : {});
          return {
            status: data.status,
            ...text("qmpstatus"),
            ...text("lock"),
            ...text("name"),
          } as GuestStatus;
        },
        signal,
      );
    },

    async inspectConfig(node, type, vmid, pool, signal) {
      return guestRead(
        pool,
        vmid,
        type,
        async () => {
          const data = await call(
            "GET",
            `${guestPath(node, type, vmid)}/config`,
            undefined,
            signal,
          );
          return isRecord(data) ? data : {};
        },
        signal,
      );
    },

    existsInPool,

    async lxcInterfaces(node, vmid, signal) {
      const data = await call(
        "GET",
        `${guestPath(node, "lxc", vmid)}/interfaces`,
        undefined,
        signal,
      );
      return Array.isArray(data) ? (data.filter(isRecord) as unknown as LxcInterface[]) : [];
    },

    async qemuAgentInterfaces(node, vmid, signal) {
      try {
        const data = await call(
          "GET",
          `${guestPath(node, "qemu", vmid)}/agent/network-get-interfaces`,
          undefined,
          signal,
        );
        const result = isRecord(data) && Array.isArray(data.result) ? data.result : [];
        return result.filter(isRecord) as unknown as QemuInterface[];
      } catch (error) {
        // Booting: `QEMU guest agent is not running`, or the VM is not running yet.
        if (
          error instanceof ProxmoxError &&
          error.status === 500 &&
          /not running/i.test(error.reason)
        )
          return null;
        throw error;
      }
    },

    async destroy(node, type, vmid) {
      const path = guestPath(node, type, vmid);
      return upidOf("DELETE", path, await call("DELETE", path, { purge: 1 }));
    },

    async waitTask(node, upid, signal) {
      const status = await until(node, upid, signal);
      if (taskOk(status.exitstatus)) return;
      const exitstatus = status.exitstatus ?? "unknown";
      const tail = await logTail(node, upid);
      if (!proxied()) throw new ProxmoxTaskError(upid, exitstatus, tail);
      // B1: only the race's local words, read from the text, never the text.
      const words = classOf(`${exitstatus}\n${tail.join("\n")}`);
      throw new ProxmoxTaskError(WITHHELD_TASK, words === "" ? "failed" : words, [WITHHELD]);
    },

    async stopTask(node, upid) {
      try {
        await call("DELETE", `/nodes/${segment(node)}/tasks/${segment(upid)}`);
      } catch (error) {
        // A task that ended on its own can no longer be stopped; its status says how it ended.
        if (!(error instanceof ProxmoxError)) throw error;
      }
      return until(node, upid);
    },
  };
  return api;
}
