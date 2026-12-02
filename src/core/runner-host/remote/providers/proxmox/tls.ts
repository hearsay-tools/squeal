import { timingSafeEqual } from "node:crypto";
import { readFileSync } from "node:fs";
import { request as httpRequest, type IncomingHttpHeaders } from "node:http";
import { isIP, type Socket } from "node:net";
import { connect, type TLSSocket } from "node:tls";
import { isRecord } from "../../../../fs/json.js";
import {
  connectThrough,
  LocalError,
  type ProxyChoice,
  proxyName,
  resolveProxy,
  safeReason,
  trustedContext,
} from "../proxy.js";
import { normalFingerprint, type ProxmoxTls } from "./config.js";
import { classOf, shownPath, WITHHELD } from "./peer-text.js";

/*
 * Spec 029 D5.1, D5.2 (row 029-06): the transport to the Proxmox VE API,
 * on `node:tls` and `node:http` alone (`research/proxmox-api-and-live.md`
 * Q2: `fetch` cannot name the TLS host, and works the same on Node 22.19
 * and 26.13). Every request opens its own TLS socket and is written only
 * after that socket is trusted, so a fingerprint mismatch ends the
 * connection before one byte of HTTP, and the token, leaves this process.
 * Row 026-100 (D5.6): a proxied call opens the shared transport's
 * `CONNECT` tunnel first (`../proxy.ts`), then the same handshake over it;
 * the pin is checked on that inner handshake, still before any HTTP byte.
 */

/** The trust of one client, read once: the CA file's PEM, not its path. */
export type Trust =
  | { readonly mode: "system" }
  | { readonly mode: "ca"; readonly ca: string; readonly serverName?: string }
  | { readonly mode: "fingerprint"; readonly fingerprint: string }
  | { readonly mode: "insecure" };

/** Reads the CA file of `tls` once; a missing file is an error naming it. */
export function loadTrust(tls: ProxmoxTls): Trust {
  if (tls.mode !== "ca") return tls;
  let ca: string;
  try {
    ca = readFileSync(tls.caFile, "utf8");
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code ?? "unreadable";
    throw new Error(`Proxmox "tls.caFile" ${tls.caFile} cannot be read (${code})`);
  }
  return {
    mode: "ca",
    ca,
    ...(tls.serverName === undefined ? {} : { serverName: tls.serverName }),
  };
}

/** The pin did not match: the connection ended before any request was written. */
export class FingerprintMismatch extends Error {
  constructor(
    readonly expected: string,
    readonly actual: string,
  ) {
    super(
      `Proxmox API certificate fingerprint ${actual} does not match "tls.fingerprint" ${expected}; nothing was sent`,
    );
  }
}

/** Whether two fingerprints name one certificate, in time that does not depend on where they differ. */
export function sameFingerprint(a: string, b: string): boolean {
  const left = Buffer.from(normalFingerprint(a).replace(/:/g, ""), "hex");
  const right = Buffer.from(normalFingerprint(b).replace(/:/g, ""), "hex");
  return left.length === 32 && right.length === 32 && timingSafeEqual(left, right);
}

export interface Endpoint {
  readonly host: string;
  readonly port: number;
}

/**
 * Row 026-100: how one call reaches the API: through `proxy` (from
 * `resolveProxy`), or directly when `null`. `env` gives `system` trust its
 * `NODE_EXTRA_CA_CERTS` and `SSL_CERT_FILE`, and a proxy's own TLS its CAs.
 */
export interface Route {
  readonly proxy: URL | null;
  readonly env: NodeJS.ProcessEnv;
}

/** The TLS options of `trust` for `endpoint`. */
function tlsOptions(endpoint: Endpoint, trust: Trust, env: NodeJS.ProcessEnv) {
  const base = { host: endpoint.host, port: endpoint.port };
  // Node sends no SNI for an address; a host name is its own SNI and identity.
  const sni = isIP(endpoint.host) === 0 ? { servername: endpoint.host } : {};
  switch (trust.mode) {
    case "system":
      // D5.6: the shared roots plus `NODE_EXTRA_CA_CERTS` and `SSL_CERT_FILE` of `env`.
      return { ...base, ...sni, secureContext: trustedContext(env) };
    case "ca":
      // `servername` is both the SNI and the name `checkServerIdentity` matches,
      // for a leaf that names the node, not the address dialled (Q2).
      return {
        ...base,
        ...sni,
        ca: trust.ca,
        ...(trust.serverName === undefined ? {} : { servername: trust.serverName }),
      };
    case "fingerprint":
    case "insecure":
      return { ...base, ...sni, rejectUnauthorized: false };
  }
}

/** The error an abort of `signal` rejects with: its reason, as before row 026-100. */
function abortError(signal: AbortSignal | undefined): Error {
  return signal?.reason instanceof Error ? signal.reason : new Error("aborted");
}

/**
 * A TLS socket to `endpoint`, trusted under `trust`: verified by the CA
 * store or file, or its leaf's SHA-256 matched to the pin. Through
 * `route.proxy` when one is given: `CONNECT` first, then the handshake
 * over the tunnel. Rejects, with the sockets destroyed, on any failure,
 * `timeoutMs` (each of the `CONNECT` and the handshake) or `signal`. A
 * proxied failure is named by `safeReason` only: a TLS-inspecting proxy
 * writes the certificate a message would quote.
 */
export async function openTrusted(
  endpoint: Endpoint,
  trust: Trust,
  timeoutMs: number,
  signal?: AbortSignal,
  route: Route = { proxy: null, env: process.env },
): Promise<TLSSocket> {
  signal?.throwIfAborted();
  let tunnel: Socket | undefined;
  if (route.proxy !== null) {
    try {
      tunnel = await connectThrough(route.proxy, endpoint, route.env, timeoutMs, signal);
    } catch (error) {
      throw signal?.aborted === true ? abortError(signal) : error;
    }
  }
  return new Promise((resolve, reject) => {
    const socket = connect({
      ...tlsOptions(endpoint, trust, route.env),
      ...(tunnel === undefined ? {} : { socket: tunnel }),
    });
    if (tunnel !== undefined) socket.once("close", () => tunnel.destroy());
    const fail = (error: Error) => {
      cleanup();
      socket.destroy();
      tunnel?.destroy();
      reject(error);
    };
    const failed = (error: Error) =>
      fail(
        tunnel === undefined || error instanceof LocalError
          ? error
          : new LocalError(`${endpoint.host}:${endpoint.port}: ${safeReason(error)}`),
      );
    const timer = setTimeout(
      () => fail(new LocalError(`no TLS connection within ${timeoutMs} ms`)),
      timeoutMs,
    );
    const onAbort = () => fail(abortError(signal));
    const cleanup = () => {
      clearTimeout(timer);
      signal?.removeEventListener("abort", onAbort);
      socket.off("error", failed);
    };
    signal?.addEventListener("abort", onAbort, { once: true });
    socket.once("error", failed);
    socket.once("secureConnect", () => {
      if (trust.mode === "fingerprint") {
        const actual = socket.getPeerX509Certificate()?.fingerprint256 ?? "";
        if (!sameFingerprint(actual, trust.fingerprint)) {
          fail(new FingerprintMismatch(trust.fingerprint, actual));
          return;
        }
      }
      cleanup();
      resolve(socket);
    });
    if (signal?.aborted === true) onAbort();
  });
}

export interface RawRequest {
  readonly method: string;
  readonly path: string;
  readonly headers: Readonly<Record<string, string>>;
  readonly body?: Buffer;
}

export interface RawAnswer {
  readonly status: number;
  /** The status line's reason: where Proxmox VE writes its error text. */
  readonly reason: string;
  readonly headers: IncomingHttpHeaders;
  readonly body: string;
}

/**
 * One HTTP exchange over a fresh trusted socket. The request is written
 * only once `openTrusted` resolved; `timeoutMs` bounds the connect and the exchange each.
 */
export async function exchange(
  endpoint: Endpoint,
  trust: Trust,
  asked: RawRequest,
  timeoutMs: number,
  signal?: AbortSignal,
  route?: Route,
): Promise<RawAnswer> {
  const socket = await openTrusted(endpoint, trust, timeoutMs, signal, route);
  return new Promise((resolve, reject) => {
    const sent = httpRequest({
      method: asked.method,
      host: endpoint.host,
      port: endpoint.port,
      path: asked.path,
      // The trusted socket, never an Agent: an Agent would open its own.
      createConnection: () => socket,
      headers: {
        Host:
          isIP(endpoint.host) === 6
            ? `[${endpoint.host}]:${endpoint.port}`
            : `${endpoint.host}:${endpoint.port}`,
        ...asked.headers,
        ...(asked.body === undefined ? {} : { "Content-Length": String(asked.body.length) }),
      },
    });
    let settled = false;
    const finish = (error: Error | null, answer?: RawAnswer) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      signal?.removeEventListener("abort", onAbort);
      socket.destroy();
      if (error === null) resolve(answer as RawAnswer);
      else reject(error);
    };
    const timer = setTimeout(() => {
      sent.destroy();
      finish(new LocalError(`no answer within ${timeoutMs} ms`));
    }, timeoutMs);
    const onAbort = () => {
      sent.destroy();
      finish(signal?.reason instanceof Error ? signal.reason : new Error("aborted"));
    };
    signal?.addEventListener("abort", onAbort, { once: true });
    sent.on("error", (error) => finish(error));
    sent.on("response", (response) => {
      const chunks: Buffer[] = [];
      response.on("data", (chunk: Buffer) => chunks.push(chunk));
      response.on("error", (error) => finish(error));
      response.on("end", () =>
        finish(null, {
          status: response.statusCode ?? 0,
          reason: response.statusMessage ?? "",
          headers: response.headers,
          body: Buffer.concat(chunks).toString("utf8"),
        }),
      );
    });
    sent.end(asked.body);
  });
}

/**
 * A call the API refused. Direct: `reason` is Proxmox's own text, with the
 * secret removed. Proxied (`via`, the proxy as `host:port`): `reason` holds
 * only `classOf`'s local words, since the answer may be the proxy's own
 * (review 0.1.740 B1), and the message says the text was withheld.
 */
export class ProxmoxError extends Error {
  constructor(
    readonly method: string,
    readonly path: string,
    readonly status: number,
    readonly reason: string,
    readonly via?: string,
  ) {
    super(
      via === undefined
        ? `Proxmox ${method} ${path} answered ${status}${reason === "" ? "" : `: ${reason}`}`
        : `Proxmox ${method} ${path} answered ${status} through proxy ${via}; ${WITHHELD}${reason === "" ? "" : ` (${reason})`}`,
    );
  }
}

export type FormValue = string | number | boolean | undefined;
export type Form = Readonly<Record<string, FormValue>>;

/** `application/x-www-form-urlencoded`; booleans as `1` and `0`, unset values left out. */
export function formOf(form: Form): string {
  return Object.entries(form)
    .filter((entry): entry is [string, string | number | boolean] => entry[1] !== undefined)
    .map(([key, value]) => {
      const text = typeof value === "boolean" ? (value ? "1" : "0") : String(value);
      return `${encodeURIComponent(key)}=${encodeURIComponent(text)}`;
    })
    .join("&");
}

export interface CallerOptions {
  readonly endpoint: Endpoint;
  readonly trust: Trust;
  /** The path prefix, such as `/api2/json`. */
  readonly base: string;
  /**
   * The token id and secret, read at each call so the secret is never
   * kept; `proxied` says a proxy carries the call (row 026-100: it may
   * send placeholders). Throws, before any connection, when it has none.
   */
  readonly credentials: (proxied: boolean) => { readonly tokenId: string; readonly secret: string };
  readonly callMs: number;
  /** Row 026-100: the environment the proxy and `system` trust read. */
  readonly env: NodeJS.ProcessEnv;
  /** Row 026-100 (D5.6): `proxy` and `proxyEnv`; unset, `HTTPS_PROXY` and `NO_PROXY` apply. */
  readonly proxy?: ProxyChoice;
}

export type Call = (
  method: string,
  path: string,
  form?: Form,
  signal?: AbortSignal,
) => Promise<unknown>;

export type EnvelopeCall = (
  method: string,
  path: string,
  form?: Form,
  signal?: AbortSignal,
) => Promise<Record<string, unknown> | null>;

function redact(text: string, secret: string): string {
  return secret === "" ? text : text.split(secret).join("[redacted]");
}

function parsed(body: string): unknown {
  try {
    return body === "" ? null : JSON.parse(body);
  } catch {
    return null;
  }
}

/** Proxmox's error text: the status line's reason, a `message`, and per-parameter `errors`. */
function reasonOf(answer: RawAnswer, body: unknown): string {
  const message = isRecord(body) && typeof body.message === "string" ? body.message.trim() : "";
  const parts = [answer.reason, message].filter(
    (part, i, all) => part !== "" && all.indexOf(part) === i,
  );
  const errors = isRecord(body) && isRecord(body.errors) ? ` ${JSON.stringify(body.errors)}` : "";
  return `${parts.join("; ")}${errors}`;
}

/**
 * D5.3: a call with `Authorization: PVEAPIToken=<id>=<secret>`, a form
 * body on `POST` and `PUT` and a query otherwise; the parsed JSON
 * envelope (`{ data, total?, ... }`), or `ProxmoxError` with the status
 * and reason. The secret is removed from every error text. On a proxied
 * call no text the peer sent enters an error (review 0.1.740 B1): a
 * refusal keeps its status and `classOf`'s words, a transport failure its
 * `safeReason`, and the path loses any task id the peer chose.
 */
export function createEnvelopeCaller(options: CallerOptions): EnvelopeCall {
  return async (method, path, form, signal) => {
    const { endpoint, env } = options;
    // Before any connection: an unset `proxyEnv` variable or a missing token fails here.
    const proxy = resolveProxy(endpoint.host, endpoint.port, options.proxy ?? {}, env);
    const { tokenId, secret } = options.credentials(proxy !== null);
    const write = method === "POST" || method === "PUT";
    const encoded = form === undefined ? "" : formOf(form);
    const body = write ? Buffer.from(encoded) : undefined;
    const query = !write && encoded !== "" ? `?${encoded}` : "";
    const headers: Record<string, string> = {
      Authorization: `PVEAPIToken=${tokenId}=${secret}`,
      Accept: "application/json",
    };
    if (write) headers["Content-Type"] = "application/x-www-form-urlencoded";
    let answer: RawAnswer;
    try {
      answer = await exchange(
        options.endpoint,
        options.trust,
        {
          method,
          path: `${options.base}${path}${query}`,
          headers,
          ...(body === undefined ? {} : { body }),
        },
        options.callMs,
        signal,
        { proxy, env },
      );
    } catch (error) {
      if (signal?.aborted === true || error instanceof FingerprintMismatch) throw error;
      if (proxy !== null)
        throw new Error(`Proxmox ${method} ${shownPath(path)}: ${safeReason(error)}`);
      const reason = redact(error instanceof Error ? error.message : String(error), secret);
      throw new Error(`Proxmox ${method} ${path}: ${reason}`);
    }
    const data = parsed(answer.body);
    if (answer.status < 200 || answer.status >= 300) {
      if (proxy !== null) {
        const words = classOf(reasonOf(answer, data));
        throw new ProxmoxError(method, shownPath(path), answer.status, words, proxyName(proxy));
      }
      throw new ProxmoxError(method, path, answer.status, redact(reasonOf(answer, data), secret));
    }
    return isRecord(data) ? data : null;
  };
}

/** Like `createEnvelopeCaller`, returning the envelope's `data` field. */
export function createCaller(options: CallerOptions): Call {
  const envelope = createEnvelopeCaller(options);
  return async (method, path, form, signal) => {
    const body = await envelope(method, path, form, signal);
    return body === null ? null : body.data;
  };
}
