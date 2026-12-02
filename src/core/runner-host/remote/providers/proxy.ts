import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { request as httpRequest } from "node:http";
import { isIP, connect as netConnect, type Socket } from "node:net";
import {
  createSecureContext,
  rootCertificates,
  type SecureContext,
  connect as tlsConnect,
} from "node:tls";
import { plainString } from "./config.js";

/*
 * Spec 026 D7.3.1, D7.3.2 and spec 029 D5.6 (rows 026-15, 026-100): how a
 * remote provider reaches its API from a machine that may have to use a
 * proxy, shared by `agent37` and `proxmox`. The provider's `proxy` and
 * `proxyEnv` keys choose it: `false` goes direct, a URL is used as given,
 * a variable named by `proxyEnv` is read at each call and fails closed,
 * and with neither `HTTPS_PROXY` applies unless `NO_PROXY` names the host.
 * An `https:` target goes through HTTP `CONNECT` over an `http:` or
 * `https:` proxy. Certificates are Node's bundled roots plus
 * `NODE_EXTRA_CA_CERTS` and `SSL_CERT_FILE`, built once per pair of file contents. No proxy credential is ever
 * written to a log or an error, and no text a server or proxy sent either:
 * errors carry `safeReason` only and name the proxy as `host:port`.
 */

/** An error Squeal wrote itself: its message carries no remote text and no credential. */
export class LocalError extends Error {}

/**
 * A one-line reason for `error` that is safe to print: Squeal's own
 * message, else the system's error code, never the message itself. A
 * server or an injecting proxy can fill a message (a reason phrase, a
 * certificate name) with a credential this process does not know.
 */
export function safeReason(error: unknown): string {
  if (error instanceof LocalError) return error.message;
  const code = typeof error === "object" && error !== null ? Reflect.get(error, "code") : undefined;
  if (typeof code !== "string" || !/^[A-Z][A-Z0-9_]{1,63}$/.test(code)) return "connection failed";
  return /CERT|SIGNATURE|ISSUER/.test(code) ? `untrusted certificate (${code})` : code;
}

/**
 * A provider's proxy keys (`providerConfig.proxy`, `providerConfig.proxyEnv`):
 * `proxy` unset or `null` follows the environment, `false` goes direct,
 * a URL is that proxy; `proxyEnv` names the variable holding the proxy URL.
 */
export interface ProxyChoice {
  readonly proxy?: string | false | null;
  readonly proxyEnv?: string;
}

const ENV_NAME = /^[A-Za-z_][A-Za-z0-9_]*$/;

/** The proxy keys of a provider's config, `null` read as unset; validated by `proxyKeysProblem`. */
export function proxyChoiceOf(config: Readonly<Record<string, unknown>>): ProxyChoice {
  const { proxy, proxyEnv } = config;
  return {
    ...(proxy === false || typeof proxy === "string" ? { proxy } : {}),
    ...(typeof proxyEnv === "string" ? { proxyEnv } : {}),
  };
}

/** Whether `value` is an `http:` or `https:` proxy URL with no credential, path, query or fragment. */
export function cleanProxyUrl(value: unknown): value is string {
  if (!plainString(value)) return false;
  try {
    const url = new URL(value);
    return (
      (url.protocol === "http:" || url.protocol === "https:") &&
      url.hostname !== "" &&
      url.username === "" &&
      url.password === "" &&
      (url.pathname === "" || url.pathname === "/") &&
      url.search === "" &&
      url.hash === ""
    );
  } catch {
    return false;
  }
}

/** The first problem of a provider config's `proxy` and `proxyEnv`, or `null`. */
export function proxyKeysProblem(config: Readonly<Record<string, unknown>>): string | null {
  const proxy = config.proxy ?? undefined;
  const proxyEnv = config.proxyEnv ?? undefined;
  if (proxy !== undefined && proxy !== false && !cleanProxyUrl(proxy)) {
    // Never the value: it may carry the credential the rule keeps out of the file.
    return '"proxy" must be false, null or an http: or https: URL with no credential, such as "http://proxy.example:3128" (put a proxy credential in the variable "proxyEnv" names)';
  }
  if (proxyEnv !== undefined && !(plainString(proxyEnv) && ENV_NAME.test(proxyEnv))) {
    return '"proxyEnv" must name an environment variable, such as "SQUEAL_PROXY" (never the proxy URL itself)';
  }
  if (proxy !== undefined && proxyEnv !== undefined) {
    return '"proxy" and "proxyEnv" cannot both be set: use one';
  }
  return null;
}

/** The first non-empty value of `names` in `env`. */
function envValue(env: NodeJS.ProcessEnv, names: readonly string[]): string | undefined {
  for (const name of names) {
    const value = env[name];
    if (value !== undefined && value !== "") return value;
  }
  return undefined;
}

/** True when `NO_PROXY` names `host` (on `port`): `*`, the host, or a domain it is under. */
export function bypassesProxy(host: string, port: number, env: NodeJS.ProcessEnv): boolean {
  const list = envValue(env, ["no_proxy", "NO_PROXY"]);
  if (list === undefined) return false;
  const name = host.toLowerCase().replace(/^\[|\]$/g, "");
  for (const raw of list.split(/[\s,]+/)) {
    let entry = raw.trim().toLowerCase();
    if (entry === "") continue;
    if (entry === "*") return true;
    const at = /^(.*):(\d+)$/.exec(entry);
    if (at !== null && !entry.includes("]")) {
      if (Number(at[2]) !== port) continue;
      entry = at[1] ?? "";
    }
    entry = entry.replace(/^\*?\./, "");
    if (name === entry || name.endsWith(`.${entry}`)) return true;
  }
  return false;
}

/** `value` as a proxy URL; `label` names where it came from, since the value may carry a credential. */
function proxyUrl(value: string, label: string): URL {
  let proxy: URL;
  try {
    proxy = new URL(value.includes("://") ? value : `http://${value}`);
  } catch {
    throw new LocalError(`${label} is not a URL`);
  }
  if (proxy.protocol !== "http:" && proxy.protocol !== "https:") {
    // A scheme is letters, digits and `+-.`: it cannot hold the URL's credential.
    throw new LocalError(`${label} must be an http: or https: URL, not ${proxy.protocol}`);
  }
  return proxy;
}

/**
 * The proxy an `https:` connection to `host` goes through, or `null` for
 * a direct one, under `choice` (D7.3.1, 029 D5.6). An explicit `proxy` or
 * `proxyEnv` ignores `NO_PROXY`. Throws a `LocalError` naming the variable,
 * never its value, when `proxyEnv`'s variable is unset or empty or a URL
 * is unusable: a proxied setup never falls back to a direct connection.
 */
export function resolveProxy(
  host: string,
  port: number,
  choice: ProxyChoice,
  env: NodeJS.ProcessEnv,
): URL | null {
  if (choice.proxyEnv !== undefined) {
    const value = env[choice.proxyEnv];
    if (value === undefined || value === "") {
      throw new LocalError(
        `proxy: environment variable ${choice.proxyEnv} (named by "proxyEnv") is not set; Squeal does not connect directly in its place`,
      );
    }
    return proxyUrl(value, choice.proxyEnv);
  }
  if (choice.proxy === false) return null;
  if (typeof choice.proxy === "string") {
    if (!cleanProxyUrl(choice.proxy)) {
      throw new LocalError('"proxy" must be an http: or https: URL with no credential');
    }
    return proxyUrl(choice.proxy, '"proxy"');
  }
  const value = envValue(env, ["https_proxy", "HTTPS_PROXY"]);
  if (value === undefined || bypassesProxy(host, port, env)) return null;
  return proxyUrl(value, "HTTPS_PROXY");
}

/** The proxy as a log may show it: its host and port, never its credential. */
export function proxyName(proxy: URL): string {
  return `${proxy.hostname}:${proxyPort(proxy)}`;
}

function proxyPort(proxy: URL): number {
  return proxy.port === "" ? (proxy.protocol === "https:" ? 443 : 80) : Number(proxy.port);
}

const TRUST_FILES = ["NODE_EXTRA_CA_CERTS", "SSL_CERT_FILE"] as const;

/** The PEM text of each trust file in `env`, read once; an unset, empty or unreadable file is absent. */
function trustFiles(env: NodeJS.ProcessEnv): { readonly key: string; readonly pems: string[] } {
  const parts: string[] = [];
  const pems: string[] = [];
  for (const name of TRUST_FILES) {
    const file = env[name];
    let pem = "";
    if (file !== undefined && file !== "") {
      try {
        pem = readFileSync(file, "utf8");
      } catch {
        // As Node does for NODE_EXTRA_CA_CERTS: an unreadable file adds nothing.
      }
    }
    if (pem === "") {
      parts.push(`${name}=`);
      continue;
    }
    parts.push(`${name}=${createHash("sha256").update(pem).digest("hex")}`);
    pems.push(pem);
  }
  return { key: parts.join("\n"), pems };
}

/** Contexts kept, one per pair of trust file contents; a few pairs at most in one process. */
const CONTEXTS_KEPT = 8;
const contexts = new Map<string, SecureContext>();

/**
 * The `secureContext` a TLS connection trusts: Node's bundled roots plus
 * the files `NODE_EXTRA_CA_CERTS` and `SSL_CERT_FILE` name. Review 0.1.740,
 * decision 2: built once per pair of file contents, since parsing some 150
 * roots on each call cost 6 to 16 ms. Review 0.1.740-r2 B2 (the human: key
 * on file contents): the files are read at each call and the key is the
 * SHA-256 of what they hold, never a path, size or time, so a replaced CA
 * is trusted at the next connection and the removed one no longer is. The
 * context is built from the very bytes the key was made of.
 */
export function trustedContext(env: NodeJS.ProcessEnv): SecureContext {
  const { key, pems } = trustFiles(env);
  let context = contexts.get(key);
  if (context === undefined) {
    context = createSecureContext({ ca: [...rootCertificates, ...pems] });
    if (contexts.size >= CONTEXTS_KEPT) contexts.delete(contexts.keys().next().value as string);
    contexts.set(key, context);
  }
  return context;
}

/**
 * Review 0.1.659-r2 B1: `signal` ends a connection being opened. Its abort
 * runs `cancel`, which destroys the operation's own request and socket;
 * the operation's own error then settles it. The returned function stops
 * listening once the operation has settled.
 */
export function cancelling(signal: AbortSignal | undefined, cancel: () => void): () => void {
  if (signal === undefined) return () => {};
  signal.addEventListener("abort", cancel, { once: true });
  return () => signal.removeEventListener("abort", cancel);
}

/** The error of a connection `signal` ended. */
export function stopped(what: string): LocalError {
  return new LocalError(`${what}: stopped`);
}

/** Where a tunnel goes: a host (an address without brackets) and a port. */
export interface Target {
  readonly host: string;
  readonly port: number;
}

/**
 * A socket to `proxy` that has answered `CONNECT` to `target` with 200.
 * Basic `Proxy-Authorization` comes from the URL's user name and password
 * only. Rejects with a `LocalError` naming the proxy by `host:port` and the
 * status as a number on a refusal, at `timeoutMs`, or at `signal`.
 */
export function connectThrough(
  proxy: URL,
  target: Target,
  env: NodeJS.ProcessEnv,
  timeoutMs: number,
  signal: AbortSignal | undefined,
): Promise<Socket> {
  const authority = `${target.host.includes(":") ? `[${target.host}]` : target.host}:${target.port}`;
  const headers: Record<string, string> = { Host: authority };
  if (proxy.username !== "") {
    const user = `${decodeURIComponent(proxy.username)}:${decodeURIComponent(proxy.password)}`;
    headers["Proxy-Authorization"] = `Basic ${Buffer.from(user).toString("base64")}`;
  }
  const host = proxy.hostname.replace(/^\[|\]$/g, "");
  const port = proxyPort(proxy);
  let raw: Socket | undefined;
  const options = {
    host,
    port,
    method: "CONNECT",
    path: authority,
    headers,
    // Always our own socket, never an Agent: Node 26's Agent reads the process's own
    // proxy settings (NODE_USE_ENV_PROXY), which are not this call's `env`.
    createConnection: () => {
      raw =
        proxy.protocol === "https:"
          ? tlsConnect({
              host,
              port,
              secureContext: trustedContext(env),
              // Review 0.1.740: a proxy named by host gets its SNI, so one that picks its certificate by name answers.
              ...(isIP(host) === 0 ? { servername: host } : {}),
            })
          : netConnect({ host, port });
      return raw;
    },
  };
  return new Promise((resolve, reject) => {
    const asked = httpRequest(options);
    const timer = setTimeout(() => {
      asked.destroy(
        new LocalError(`proxy ${proxyName(proxy)} did not answer within ${timeoutMs} ms`),
      );
    }, timeoutMs);
    const detach = cancelling(signal, () => {
      asked.destroy(stopped(`proxy ${proxyName(proxy)}`));
      raw?.destroy();
    });
    const settle = () => {
      clearTimeout(timer);
      detach();
    };
    asked.on("error", (error) => {
      settle();
      raw?.destroy();
      reject(
        error instanceof LocalError
          ? error
          : new LocalError(`proxy ${proxyName(proxy)}: ${safeReason(error)}`),
      );
    });
    asked.on("connect", (response, socket) => {
      settle();
      if (response.statusCode !== 200) {
        socket.destroy();
        // The status as a number: the proxy's reason phrase and body stay unread.
        reject(
          new LocalError(
            `proxy ${proxyName(proxy)} refused CONNECT ${authority}: ${response.statusCode}`,
          ),
        );
        return;
      }
      resolve(socket);
    });
    if (signal?.aborted === true) asked.destroy(stopped(`proxy ${proxyName(proxy)}`));
    else asked.end();
  });
}
