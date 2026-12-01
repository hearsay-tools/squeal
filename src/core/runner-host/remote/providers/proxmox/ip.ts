import { pause } from "../bootstrap/timing.js";
import type { LxcInterface, ProxmoxApi, QemuInterface } from "./api.js";
import type { ProxmoxSettings } from "./config.js";
import type { ProxmoxState, ProxmoxTiming } from "./machine.js";
import { ProxmoxError } from "./tls.js";

/*
 * Spec 029 D7.2 (row 029-07): a started guest's address. The API reads
 * `running` before DHCP and `sshd` are done (`proxmox-api-and-live.md`
 * Q3), so the guest's interfaces are polled: a container's from Proxmox,
 * a VM's from its guest agent (`null` while that boots). Loopback,
 * link-local, Docker and bridge interfaces are left out. `ipFilter`
 * picks the address on the user's network; else `net0`'s, else the
 * first left.
 */

/** One interface as both APIs report it: a name, a MAC, and addresses without a prefix. */
export interface GuestInterface {
  readonly name: string;
  readonly mac?: string;
  readonly addresses: readonly string[];
}

const IGNORED_NAME = /^(?:lo|docker0|br-.*|veth.*)$/;

function ipv4Number(ip: string): number | null {
  const parts = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(ip);
  if (parts === null) return null;
  const bytes = parts.slice(1).map(Number);
  if (bytes.some((b) => b > 255)) return null;
  return bytes.reduce((n, b) => n * 256 + b, 0);
}

function inCidr(ip: string, cidr: string): boolean {
  const [base = "", bits = "32"] = cidr.split("/");
  const n = ipv4Number(ip);
  const net = ipv4Number(base);
  if (n === null || net === null) return false;
  const size = 2 ** (32 - Number(bits));
  return Math.floor(n / size) === Math.floor(net / size);
}

/** An address no other host could reach: loopback or link-local. */
function unreachable(ip: string): boolean {
  const lower = ip.toLowerCase();
  if (lower === "::1" || /^fe[89ab][0-9a-f]:/.test(lower)) return true;
  return inCidr(ip, "127.0.0.0/8") || inCidr(ip, "169.254.0.0/16");
}

function withoutPrefix(address: string): string {
  return address.split("/")[0] ?? "";
}

export function fromLxc(list: readonly LxcInterface[]): GuestInterface[] {
  return list.map((i) => ({
    name: i.name,
    ...(i.hwaddr === undefined ? {} : { mac: i.hwaddr }),
    addresses: [i.inet, i.inet6]
      .filter((a): a is string => typeof a === "string")
      .flatMap((a) => a.split(/\s+/))
      .filter((a) => a !== "")
      .map(withoutPrefix),
  }));
}

export function fromQemu(list: readonly QemuInterface[]): GuestInterface[] {
  return list.map((i) => ({
    name: i.name,
    ...(i["hardware-address"] === undefined ? {} : { mac: i["hardware-address"] }),
    addresses: (i["ip-addresses"] ?? []).map((a) => withoutPrefix(a["ip-address"])),
  }));
}

/** `net0`'s MAC and, on a container, its interface name, from the guest's config. */
export function net0Of(config: Readonly<Record<string, unknown>> | null): {
  mac?: string;
  name?: string;
} {
  const net0 = config?.net0;
  if (typeof net0 !== "string") return {};
  const fields = net0.split(",").map((f) => f.split("="));
  const mac = fields.find(
    ([, value]) => value !== undefined && /^(?:[0-9a-f]{2}:){5}[0-9a-f]{2}$/i.test(value),
  )?.[1];
  const name = fields.find(([key]) => key === "name")?.[1];
  return { ...(mac === undefined ? {} : { mac }), ...(name === undefined ? {} : { name }) };
}

/**
 * D7.2: the IPv4 address to reach the guest at, or `null` when it has
 * none yet: inside `ipFilter` when set, else `net0`'s, else the first.
 */
export function pickIp(
  interfaces: readonly GuestInterface[],
  ipFilter?: string,
  net0: { mac?: string; name?: string } = {},
): string | null {
  const usable = interfaces
    .filter((i) => !IGNORED_NAME.test(i.name))
    .map((i) => ({
      ...i,
      ipv4: i.addresses.filter((a) => ipv4Number(a) !== null && !unreachable(a)),
    }))
    .filter((i) => i.ipv4.length > 0);
  if (ipFilter !== undefined) {
    return usable.flatMap((i) => i.ipv4).find((ip) => inCidr(ip, ipFilter)) ?? null;
  }
  const isNet0 = (i: GuestInterface) =>
    (net0.mac !== undefined && i.mac?.toLowerCase() === net0.mac.toLowerCase()) ||
    (net0.name !== undefined && i.name === net0.name);
  const chosen = usable.find(isNet0) ?? usable[0];
  return chosen?.ipv4[0] ?? null;
}

async function interfacesOf(
  api: ProxmoxApi,
  state: ProxmoxState,
  signal: AbortSignal,
): Promise<GuestInterface[] | null> {
  if (state.guestType === "lxc") {
    return fromLxc(await api.lxcInterfaces(state.node, state.vmid, signal));
  }
  const found = await api.qemuAgentInterfaces(state.node, state.vmid, signal);
  return found === null ? null : fromQemu(found);
}

function boundedSignal(left: number, signal?: AbortSignal) {
  const cut = AbortSignal.timeout(Math.max(1, left));
  return { cut, combined: signal === undefined ? cut : AbortSignal.any([signal, cut]) };
}

/** Reads `net0` from guest config under `deadline` and `signal`; `null` when the deadline expired. */
async function readNet0Hint(
  api: ProxmoxApi,
  state: ProxmoxState,
  deadline: number,
  signal?: AbortSignal,
  config?: Readonly<Record<string, unknown>> | null,
): Promise<{ mac?: string; name?: string } | null> {
  if (config !== undefined) return net0Of(config);
  signal?.throwIfAborted();
  const left = deadline - Date.now();
  if (left <= 0) return null;
  const { cut, combined } = boundedSignal(left, signal);
  try {
    return net0Of(
      await api.inspectConfig(state.node, state.guestType, state.vmid, state.pool, combined),
    );
  } catch (error) {
    signal?.throwIfAborted();
    if (error instanceof ProxmoxError && error.status === 401) throw error;
    return cut.aborted ? null : {};
  }
}

/**
 * Polls the guest's interfaces until `pickIp` finds an address. One
 * deadline (`timing.ipMs`) owns expiry: both the initial config hint read
 * and every interface poll run under it. `config`: the guest's, when the caller read it.
 */
export async function discoverIp(
  api: ProxmoxApi,
  settings: Pick<ProxmoxSettings, "ipFilter">,
  state: ProxmoxState,
  timing: ProxmoxTiming,
  signal?: AbortSignal,
  config?: Readonly<Record<string, unknown>> | null,
): Promise<string> {
  const limit = timing.ipMs[state.guestType];
  const deadline = Date.now() + limit;
  const guest = `Proxmox ${state.guestType} ${state.vmid} on ${state.node}`;
  const expired = (why: string) => {
    const filter = settings.ipFilter === undefined ? "" : ` inside ipFilter ${settings.ipFilter}`;
    return new Error(`${guest} reported no IPv4 address${filter} within ${limit} ms (${why})`);
  };
  const hint = await readNet0Hint(api, state, deadline, signal, config);
  if (hint === null) throw expired("the API did not answer in time");
  let why = "no address yet";
  let first = true;
  for (let wait = timing.ipPoll.first; ; wait = Math.min(wait * 2, timing.ipPoll.max)) {
    signal?.throwIfAborted();
    const left = deadline - Date.now();
    if (left <= 0) throw expired(first ? "the API did not answer in time" : why);
    const { cut, combined } = boundedSignal(left, signal);
    try {
      const found = await interfacesOf(api, state, combined);
      const ip = found === null ? null : pickIp(found, settings.ipFilter, hint);
      if (ip !== null) return ip;
      why = found === null ? "its guest agent is not running yet" : "no usable IPv4 address yet";
    } catch (error) {
      signal?.throwIfAborted();
      // A refused token never comes right by waiting.
      if (error instanceof ProxmoxError && error.status === 401) throw error;
      // A read the deadline cut says less than the last one that ended.
      if (!cut.aborted) why = (error as Error).message;
      else if (first) why = "the API did not answer in time";
    }
    first = false;
    const remaining = deadline - Date.now();
    if (remaining <= 0) throw expired(why);
    const sleepMs = Math.min(wait, Math.floor(remaining / 2));
    if (sleepMs > 0) await pause(sleepMs, signal);
  }
}
